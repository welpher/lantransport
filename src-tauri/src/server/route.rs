//! Request routing: listing, file download, auth and error pages.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local};
use percent_encoding::percent_decode_str;

use super::http::{
    Method, RangeOutcome, Request, Response, content_disposition, escape_html, http_date,
    parse_range, split_target,
};
use super::listing::{self, Entry};
use super::{ServerContext, i18n, paths, zip};

pub fn handle(request: &Request, ctx: &ServerContext, peer: IpAddr) -> Response {
    if let Method::Other(_) = &request.method {
        return Response::empty(405)
            .header("Allow", "GET, HEAD, PUT")
            .header("Content-Type", "text/plain; charset=utf-8");
    }

    if request.method == Method::Post {
        return Response::empty(405)
            .header("Allow", "GET, HEAD, PUT")
            .header("Content-Type", "text/plain; charset=utf-8");
    }

    let locale = i18n::from_request(request);
    let (raw_path, raw_query) = split_target(&request.target);
    let decoded = percent_decode_str(raw_path)
        .decode_utf8_lossy()
        .into_owned();
    if decoded.contains('\0') {
        return simple(400, locale);
    }

    if decoded == "/upload" && request.method == Method::Head {
        return super::upload::probe(request, ctx);
    }
    if decoded == "/manifest.webmanifest" {
        return Response::bytes(
            200,
            "application/manifest+json",
            MANIFEST.as_bytes().to_vec(),
        )
        .header("Cache-Control", "public, max-age=86400");
    }
    if decoded == "/icon-192.png"
        || decoded == "/icon-512.png"
        || decoded == "/apple-touch-icon.png"
    {
        let bytes = if decoded == "/icon-192.png" {
            APPLE_ICON
        } else if decoded == "/icon-512.png" {
            LARGE_ICON
        } else {
            APPLE_ICON
        };
        return Response::bytes(200, "image/png", bytes.to_vec())
            .header("Cache-Control", "public, max-age=86400");
    }
    if decoded == "/icon.png" || decoded == "/favicon.ico" {
        return Response::bytes(200, "image/png", app_icon().to_vec())
            .header("Cache-Control", "public, max-age=86400");
    }

    if let Some(denied) = password_gate(request, ctx, peer) {
        return denied;
    }

    if decoded == "/clipboard/items" {
        return super::clipboard::items(request, ctx);
    }

    let Some(segments) = paths::segments(&decoded) else {
        return simple(404, locale);
    };

    let found: Vec<(usize, PathBuf)> = ctx
        .mounts
        .iter()
        .enumerate()
        .filter_map(|(index, mount)| {
            paths::resolve_in(&mount.dir, &segments).map(|target| (index, target))
        })
        .collect();
    if found.is_empty() {
        return simple(404, locale);
    }

    let dirs: Vec<(usize, PathBuf)> = found
        .iter()
        .filter(|(_, target)| target.is_dir())
        .cloned()
        .collect();

    if !dirs.is_empty() {
        if !decoded.ends_with('/') {
            let mut location = format!("{}/", raw_path.trim_end_matches('/'));
            if !raw_query.is_empty() {
                location.push('?');
                location.push_str(raw_query);
            }
            return Response::empty(301).header("Location", location);
        }
        if super::http::query_param(&request.target, "zip").is_some() {
            return serve_zip(&dirs, &decoded, locale, &request.target);
        }
        if let Some(term) = super::http::query_param(&request.target, "find") {
            let term = term.trim();
            if !term.is_empty() {
                return serve_find(ctx, &dirs, term, locale);
            }
        }
        let uploads = ctx
            .upload
            .read()
            .map(|config| config.enabled)
            .unwrap_or(false);
        let clipboard = ctx
            .clipboard
            .read()
            .map(|config| config.enabled)
            .unwrap_or(false);
        return serve_listing(ctx, &dirs, &decoded, locale, uploads, clipboard);
    }

    let requested_mount = super::http::query_param(&request.target, "src")
        .and_then(|value| value.parse::<usize>().ok());
    let Some((_, target)) = requested_mount
        .and_then(|index| found.iter().find(|(mount, _)| *mount == index))
        .or_else(|| found.first())
    else {
        return simple(404, locale);
    };
    let Ok(metadata) = fs::metadata(target) else {
        return simple(404, locale);
    };
    if !metadata.is_file() {
        return simple(404, locale);
    }
    let download = raw_query.contains("download");
    let response = serve_file(target, &metadata, download, request, locale);
    // One row per download, not per range request: a resumable client asks for
    // the tail first when the browser restarts a transfer, and HEAD/304 are
    // not downloads at all.
    let starts_at_zero = request
        .header("range")
        .is_none_or(|value| value.trim().starts_with("bytes=0-"));
    if download
        && matches!(request.method, Method::Get)
        && matches!(response.status, 200 | 206)
        && starts_at_zero
        && let Some(hook) = &ctx.on_download
    {
        hook(super::DownloadNotice {
            name: target
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            bytes: metadata.len(),
            peer,
            dir: target.parent().map(Path::to_path_buf).unwrap_or_default(),
        });
    }
    response
}

/// `GET /<dir>/?find=term` searches this folder and everything below it.
fn serve_find(
    ctx: &ServerContext,
    dirs: &[(usize, PathBuf)],
    term: &str,
    locale: &str,
) -> Response {
    let roots: Vec<PathBuf> = dirs.iter().map(|(_, dir)| dir.clone()).collect();
    let found = listing::collect_matches(&roots, term);
    let nonce = nonce();
    let page_title = ctx.title(locale);
    Response::html(
        200,
        listing::render_find(term, &found, locale, &nonce, &page_title),
    )
        .header("Cache-Control", "no-store")
        .header("Content-Security-Policy", format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"))
}

/// `GET /<dir>/?zip=1` streams everything under that directory as one archive.
fn serve_zip(
    dirs: &[(usize, PathBuf)],
    url_path: &str,
    locale: &str,
    request_target: &str,
) -> Response {
    let roots: Vec<&Path> = dirs.iter().map(|(_, dir)| dir.as_path()).collect();
    let selected: Vec<String> =
        super::http::query_param(request_target, "files").map_or_else(Vec::new, |value| {
            value
                .split(',')
                .filter(|name| !name.is_empty())
                .map(|name| name.to_string())
                .collect()
        });
    let plan = match if selected.is_empty() {
        zip::Plan::build(&roots)
    } else {
        zip::Plan::files(&roots, &selected)
    } {
        Ok(plan) => plan,
        Err(error) => {
            let message = escape_html(error.message());
            return Response::html(
                error.status(),
                format!("<meta charset=\"utf-8\"><p>{message}</p>"),
            );
        }
    };
    if plan.is_empty() {
        return simple(404, locale);
    }
    let name = archive_name(url_path, locale);
    Response::zip(200, plan).header("Content-Disposition", content_disposition(&name))
}

fn archive_name(url_path: &str, locale: &str) -> String {
    let last = url_path.split('/').rfind(|part| !part.is_empty());
    match last {
        Some(name) => format!("{name}.zip"),
        None => {
            let _ = locale;
            "LanTransport.zip".to_string()
        }
    }
}

fn serve_listing(
    ctx: &ServerContext,
    dirs: &[(usize, PathBuf)],
    url_path: &str,
    locale: &str,
    uploads: bool,
    clipboard: bool,
) -> Response {
    let mounts = &ctx.mounts;
    let mut merged: BTreeMap<String, Entry> = BTreeMap::new();
    let mut readable = false;
    let mut total_size = 0u64;

    for (mount_index, dir) in dirs {
        let Ok(read) = fs::read_dir(dir) else {
            continue;
        };
        readable = true;
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let slot = merged.entry(name.clone()).or_insert_with(|| Entry {
                name,
                dir_mounts: Vec::new(),
                files: Vec::new(),
            });
            if file_type.is_dir() {
                if !slot.dir_mounts.contains(mount_index) {
                    slot.dir_mounts.push(*mount_index);
                }
            } else {
                let metadata = entry.metadata().ok();
                let size = metadata.as_ref().map_or(0, |meta| meta.len());
                total_size += size;
                slot.files.push(listing::FileEntry {
                    mount: *mount_index,
                    size,
                    modified: metadata
                        .and_then(|meta| meta.modified().ok())
                        .map(DateTime::<Local>::from),
                    label: mounts[*mount_index].label.clone(),
                });
            }
        }
    }

    if !readable {
        return simple(403, locale);
    }

    let entries: Vec<Entry> = merged.into_values().collect();
    let dir_name = if url_path == "/" {
        i18n::t(locale, "page.all_files")
    } else {
        url_path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(url_path)
            .to_string()
    };
    let nonce = nonce();
    let page_title = ctx.title(locale);
    let page = listing::render(
        listing::Page {
            dir_name: &dir_name,
            url_path,
            total_size,
            locale,
            nonce: &nonce,
            page_title: &page_title,
            features: listing::Features { uploads, clipboard },
        },
        &entries,
    );
    Response::html(200, page)
        .header("Cache-Control", "no-store")
        .header(
            "Content-Security-Policy",
            format!(
                "default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
            ),
        )
        .header("Referrer-Policy", "no-referrer")
        .header("X-Content-Type-Options", "nosniff")
}

fn serve_file(
    path: &Path,
    metadata: &fs::Metadata,
    as_attachment: bool,
    request: &Request,
    locale: &str,
) -> Response {
    let size = metadata.len();
    let modified = metadata.modified().ok();
    let etag = format!(
        "\"{:x}-{:x}\"",
        size,
        modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_secs())
    );

    if request
        .header("if-none-match")
        .is_some_and(|value| value.split(',').any(|tag| tag.trim() == etag))
    {
        return Response::empty(304).header("ETag", &etag);
    }

    let content_type = content_type_for(path);
    // Browsers can execute script in HTML/SVG (and legacy XML) documents; a
    // key holder could upload one to run code on this origin against other
    // visitors, so those are only ever offered as downloads.
    let inline_safe = !active_content(path, &content_type);
    let as_attachment = as_attachment || !inline_safe;
    let mut response = match parse_range(request.header("range"), size) {
        RangeOutcome::Unsatisfiable => {
            return Response::empty(416).header("Content-Range", format!("bytes */{size}"));
        }
        RangeOutcome::Partial { start, end } => {
            let Ok(file) = File::open(path) else {
                return simple(404, locale);
            };
            let length = end - start + 1;
            Response::file(206, file, start, length)
                .header("Content-Range", format!("bytes {start}-{end}/{size}"))
        }
        RangeOutcome::Full => {
            let Ok(file) = File::open(path) else {
                return simple(404, locale);
            };
            Response::file(200, file, 0, size)
        }
    };

    response = response
        .header("Content-Type", content_type)
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-cache")
        .header("ETag", etag)
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer");
    if let Some(modified) = modified {
        response = response.header(
            "Last-Modified",
            http_date(DateTime::<Local>::from(modified)),
        );
    }
    if as_attachment {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "download".into());
        response = response.header("Content-Disposition", content_disposition(&name));
    }
    if !inline_safe {
        response = response
            .header("Content-Security-Policy", "sandbox; default-src 'none'")
            .header("X-Content-Type-Options", "nosniff");
    }
    response
}

/// Types a browser would treat as a document that can run script.
fn active_content(path: &Path, content_type: &str) -> bool {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "html" | "htm" | "xhtml" | "shtml" | "svg" | "xml" | "xsl" | "xslt" | "mht" | "mhtml"
    ) || content_type.starts_with("text/html")
        || content_type.starts_with("application/xhtml")
        || content_type.starts_with("image/svg")
        || content_type.starts_with("application/xml")
        || content_type.starts_with("text/xml")
}

fn content_type_for(path: &Path) -> String {
    let guessed = mime_guess::from_path(path).first_or_octet_stream();
    let essence = guessed.essence_str();
    if essence.starts_with("text/")
        || matches!(
            essence,
            "application/json" | "application/javascript" | "application/xml" | "image/svg+xml"
        )
    {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_string()
    }
}

fn simple(status: u16, locale: &str) -> Response {
    let key = match status {
        400 | 403 | 404 | 429 | 500 => format!("error.{status}"),
        _ => "error.500".to_string(),
    };
    let message = i18n::t(locale, &key);
    let page = format!(
        "<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><meta name=\"color-scheme\" content=\"dark light\"><title>{status}</title><body style=\"font:15px system-ui;padding:40px\"><h2>{status}</h2><p>{message}</p></body></html>",
        escape_html(locale),
        message = escape_html(&message)
    );
    Response::html(status, page)
}

/// The browsing-password gate, shared by `handle` and the clipboard POSTs
/// (which are answered before `route::handle`). `None` means the request may
/// proceed; `Some(response)` is the rejection and must be sent as-is.
pub fn password_gate(request: &Request, ctx: &ServerContext, peer: IpAddr) -> Option<Response> {
    let locale = i18n::from_request(request);
    let auth = ctx.auth.read().unwrap_or_else(|error| error.into_inner());
    if !auth.required() {
        return None;
    }
    if let Some(seconds) = ctx.limiter.blocked_for(peer) {
        return Some(simple(429, locale).header("Retry-After", seconds.to_string()));
    }
    if !auth.check(request.header("authorization")) {
        ctx.limiter.note_failure(peer);
        return Some(Response::html(401, login_page(locale)).header(
            "WWW-Authenticate",
            "Basic realm=\"LanTransport\", charset=\"UTF-8\"",
        ));
    }
    ctx.limiter.note_success(peer);
    None
}

fn login_page(locale: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><title>401</title><body style=\"font:15px system-ui;padding:40px\"><h2>401</h2><p>{}</p></body></html>",
        escape_html(locale),
        escape_html(&i18n::t(locale, "auth.hint"))
    )
}

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut first = std::collections::hash_map::RandomState::new().build_hasher();
    first.write_u64(NONCE_COUNTER.fetch_add(1, Ordering::Relaxed));
    first.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos()),
    );
    let mut second = std::collections::hash_map::RandomState::new().build_hasher();
    second.write_u64(first.finish());
    second.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos()),
    );
    format!("{:x}{:x}", first.finish(), second.finish())
}

/// The desktop icon, so the share page and the app show the same mark.
fn app_icon() -> &'static [u8] {
    include_bytes!("../../../public/icon.png")
}

/// Installable metadata for phones: iOS honours the apple-* tags and opens the
/// page without browser chrome; Android shows a home-screen shortcut (a full
/// install prompt needs HTTPS, which a plain LAN address cannot provide).
const MANIFEST: &str = r##"{
  "name": "LanTransport",
  "short_name": "LanTransport",
  "description": "Browse and download files shared on this network",
  "start_url": "/",
  "scope": "/",
  "display": "standalone",
  "background_color": "#f6f7f9",
  "theme_color": "#2563eb",
  "icons": [
    { "src": "/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" }
  ]
}
"##;

const APPLE_ICON: &[u8] = include_bytes!("../../../public/icon-192.png");
const LARGE_ICON: &[u8] = include_bytes!("../../../public/icon-512.png");
