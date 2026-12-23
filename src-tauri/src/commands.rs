use std::path::Path;
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::server::i18n;
use crate::server::upload::UploadConfig;
use crate::server::{ServerHandle, StartError};
use crate::state::{self, AppState, Snapshot};
use crate::tray;

/// Shortest browsing password the server will accept.
pub const MIN_PASSWORD_CHARS: usize = 4;

pub fn notify(app: &AppHandle) {
    let snapshot = state::snapshot(app);
    let _ = app.emit("snapshot", snapshot);
    let _ = tray::refresh(app);
}

/// While files are arriving only the window has something new to show. Rebuilding
/// the tray menu a few times a second put that work on the main thread, which is
/// also where the window's commands run — a long upload could make Stop sharing
/// look dead.
pub fn notify_uploads(app: &AppHandle) {
    let snapshot = state::snapshot(app);
    let _ = app.emit("snapshot", snapshot);
}

/// Adds dropped folders to the share list. Files are ignored: dropping a file on
/// the window means "share this folder", not "upload it".
fn normalize_shares(shares: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for share in shares {
        let trimmed = share.trim();
        if trimmed.is_empty() || out.iter().any(|kept| kept == trimmed) {
            continue;
        }
        out.push(trimmed.to_string());
    }
    out
}

pub fn add_shared_folders(
    app: &AppHandle,
    paths: &[std::path::PathBuf],
) -> (Vec<String>, usize, usize) {
    let state = app.state::<AppState>();
    let added = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let mut added: Vec<String> = Vec::new();
        let mut known = 0;
        let mut rejected = 0;
        for path in paths {
            if !path.is_dir() {
                rejected += 1;
                continue;
            }
            let text = path.to_string_lossy().into_owned();
            if settings.shares.iter().any(|share| share == &text) {
                known += 1;
                continue;
            }
            settings.shares.push(text.clone());
            added.push(text);
        }
        if !added.is_empty() {
            let _ = settings.save(app);
        }
        (added, known, rejected)
    };
    notify(app);
    added
}

/// Counts folders and non-folders in a pending drag, so the window can say
/// "folders only" while the item still hovers instead of after it is dropped.
#[tauri::command]
pub fn inspect_drop(paths: Vec<std::path::PathBuf>) -> (usize, usize) {
    let folders = paths.iter().filter(|path| path.is_dir()).count();
    (folders, paths.len() - folders)
}

pub fn error_code(error: &StartError) -> String {
    match error {
        StartError::InvalidRoot => "invalid_root",
        StartError::PortInUse => "port_in_use",
        StartError::PermissionDenied => "permission_denied",
        StartError::Io(_) => "io",
    }
    .to_string()
}

/// No key: the toggle is the gate, and the browsing password covers the rest —
/// the clipboard is as reachable as the file list next to it.
pub fn clipboard_config(settings: &crate::settings::Settings) -> crate::server::ClipboardConfig {
    crate::server::ClipboardConfig {
        enabled: settings.allow_clipboard,
    }
}

pub fn upload_config(settings: &crate::settings::Settings) -> UploadConfig {
    UploadConfig {
        enabled: settings.allow_uploads && !settings.upload_key.is_empty(),
        key: settings.upload_key.clone(),
        max_bytes: u64::from(settings.max_upload_mb.max(1)) * 1024 * 1024,
    }
}

pub fn start_from_settings(app: &AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let (shares, port, password, upload) = {
        let settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        // Enforce the same floor the start dialog uses, so a short password
        // saved via update_password cannot slip through auto-start.
        let password = settings
            .password
            .clone()
            .filter(|value| value.chars().count() >= MIN_PASSWORD_CHARS);
        (
            settings.shares.clone(),
            settings.port,
            password,
            upload_config(&settings),
        )
    };
    if shares.is_empty() {
        return Err("no_folder".into());
    }
    match start_server(app, &shares, port, true, password, upload) {
        Ok(snapshot) => Ok(snapshot),
        Err(code) => {
            record_start_error(app, &code, true);
            Err(code)
        }
    }
}

/// Opens a URL in the user's browser. The menu items use it because they have to
/// work while the window is closed to the tray too.
pub fn open_external(app: &AppHandle, url: &str) {
    use tauri_plugin_opener::OpenerExt;
    if let Err(error) = app.opener().open_url(url, None::<&str>) {
        append_log(app, &format!("could not open {url}: {error}"));
    }
}

/// Opens a folder in the system file manager and brings it to the front.
/// `/usr/bin/open` alone can leave Finder behind while the app runs as an
/// accessory (tray) app, so macOS names Finder explicitly.
pub fn open_folder(path: &std::path::Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("/usr/bin/open")
        .arg("-a")
        .arg("Finder")
        .arg(path)
        .spawn()
        .is_ok();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .is_ok();
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .is_ok();
    spawned
}

/// The Activity list is small; write it whenever it changes so a restart keeps it.
fn persist_recent(
    app: &AppHandle,
    recent: &std::collections::VecDeque<crate::state::RecentUpload>,
) {
    crate::state::save_recent(app, recent);
}

/// Folds one uploaded file into the batch it belongs to.
fn accumulate(batch: &mut crate::state::PendingBatch, notice: &crate::server::UploadNotice) {
    let dir = notice.dir.to_string_lossy().into_owned();
    batch.files += 1;
    batch.bytes += notice.bytes;
    batch.peer = notice.peer.to_string();
    batch.dir = Some(match batch.dir.take() {
        None => dir,
        Some(previous) => common_ancestor(&previous, &dir),
    });
}

/// The name of the row a batch writes: the folder the page named, or the file
/// itself when the drop was a multi-file pick.
fn batch_name(batch: &crate::state::PendingBatch, file: &str) -> String {
    if let Some(label) = batch.label.as_deref().filter(|value| !value.is_empty()) {
        return label.to_string();
    }
    if batch.folder {
        return batch
            .dir
            .as_deref()
            .and_then(|dir| Path::new(dir).file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    file.to_string()
}

/// The share root that contains `dir` and the first path component under it.
/// A folder batch is recorded against that first level, not its deepest
/// common ancestor.
fn share_top(dir: &Path, roots: &[std::path::PathBuf]) -> Option<(std::path::PathBuf, String)> {
    roots
        .iter()
        .filter_map(|root| {
            let rel = dir.strip_prefix(root).ok()?;
            let first = rel.components().next()?;
            Some((
                root.join(first),
                first.as_os_str().to_string_lossy().into_owned(),
            ))
        })
        .max_by_key(|(path, _)| path.components().count())
}

fn is_share_root(dir: &Path, roots: &[std::path::PathBuf]) -> bool {
    roots.iter().any(|root| root == dir)
}

fn show_notification(app: &AppHandle, body: String) {
    if let Err(error) = app
        .notification()
        .builder()
        .title("LanTransport")
        .body(body)
        .show()
    {
        append_log(app, &format!("upload notification failed: {error}"));
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

/// The deepest folder two paths share, so a drop that spread over subfolders
/// still opens at the folder it came from.
fn common_ancestor(a: &str, b: &str) -> String {
    let mut shared = std::path::PathBuf::new();
    for (left, right) in Path::new(a).components().zip(Path::new(b).components()) {
        if left != right {
            break;
        }
        shared.push(left);
    }
    if shared.as_os_str().is_empty() {
        a.to_string()
    } else {
        shared.to_string_lossy().into_owned()
    }
}

/// The nearest folder at or above `path`. The folder remembered for an upload
/// can be gone later — the visitor's subfolder was deleted, or the share was
/// removed — and walking up beats failing with an error the page cannot explain.
fn nearest_folder(path: &Path) -> Option<std::path::PathBuf> {
    let mut candidate = path.to_path_buf();
    for _ in 0..64 {
        if candidate.is_dir() {
            return Some(candidate);
        }
        if !candidate.pop() {
            break;
        }
    }
    None
}

#[tauri::command]
pub fn open_folder_command(path: String) -> Result<(), String> {
    let Some(folder) = nearest_folder(Path::new(&path)) else {
        return Err("folder_gone".into());
    };
    if open_folder(&folder) {
        Ok(())
    } else {
        Err("open_failed".into())
    }
}

/// Reveal a single file in the system file manager; fall back to its folder
/// when the file is gone.
#[tauri::command]
pub fn reveal_path_command(dir: String, name: String) -> Result<(), String> {
    let path = Path::new(&dir).join(&name);
    if path.is_file() {
        return reveal_path(&path);
    }
    if path.is_dir() {
        return if open_folder(&path) {
            Ok(())
        } else {
            Err("open_failed".into())
        };
    }
    let Some(folder) = nearest_folder(Path::new(&dir)) else {
        return Err("folder_gone".into());
    };
    if open_folder(&folder) {
        Ok(())
    } else {
        Err("open_failed".into())
    }
}

fn reveal_path(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .spawn()
        .is_ok();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .is_ok();
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = {
        let parent = path.parent().unwrap_or(path);
        std::process::Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .is_ok()
    };
    if spawned {
        Ok(())
    } else {
        Err("open_failed".into())
    }
}

pub(crate) fn append_log(app: &AppHandle, message: &str) {
    if let Ok(dir) = app.path().app_log_dir() {
        let line = format!(
            "{} {message}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        crate::server::append_line(
            &dir.join("lantransport.log"),
            &line,
            crate::server::LOG_LIMIT,
        );
    }
}

fn record_start_error(app: &AppHandle, code: &str, notify_user: bool) {
    let state = app.state::<AppState>();
    *state
        .last_error
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(code.to_string());
    append_log(app, &format!("start failed code={code}"));
    if notify_user {
        let locale = state.ui_locale();
        let reason = i18n::t(&locale, &format!("error.{code}"));
        let body = i18n::t_args(&locale, "notify.start_failed", &[("reason", reason)]);
        if let Err(error) = app
            .notification()
            .builder()
            .title("LanTransport")
            .body(body)
            .show()
        {
            append_log(app, &format!("notification failed: {error}"));
        }
    }
    notify(app);
}

fn start_server(
    app: &AppHandle,
    shares: &[String],
    port: u16,
    allow_lan: bool,
    password: Option<String>,
    upload: UploadConfig,
) -> Result<Snapshot, String> {
    if !(1..=65535).contains(&port) {
        return Err("invalid_port".into());
    }
    let state = app.state::<AppState>();
    {
        let mut current = state
            .server
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(mut server) = current.take() {
            server.stop();
        }
    }

    let paths: Vec<std::path::PathBuf> = shares.iter().map(std::path::PathBuf::from).collect();
    let share_roots: Vec<std::path::PathBuf> = paths
        .iter()
        .filter_map(|path| std::fs::canonicalize(path).ok())
        .collect();
    let log = app
        .path()
        .app_log_dir()
        .ok()
        .map(|dir| dir.join("lantransport.log"));
    let notify_app = app.clone();
    let on_urls_changed: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let snapshot = state::snapshot(&notify_app);
        let _ = notify_app.emit("snapshot", snapshot);
        let _ = crate::tray::refresh(&notify_app);
    });
    let upload_roots = share_roots.clone();
    let upload_app = app.clone();
    let on_upload: crate::server::UploadHook = Arc::new(move |notice| {
        let state = upload_app.state::<AppState>();
        let now = unix_now();
        let Some(id) = notice.batch.clone() else {
            // A single file at the share root gets a row; a file uploaded into
            // a subfolder stays out of the top-level activity list.
            if is_share_root(&notice.dir, &upload_roots) {
                let mut recent = state
                    .recent
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                recent.push_front(crate::state::RecentUpload {
                    name: notice.name.clone(),
                    bytes: notice.bytes,
                    peer: notice.peer.to_string(),
                    dir: notice.dir.to_string_lossy().into_owned(),
                    at: now,
                    kind: crate::state::ActivityKind::Upload,
                    files: 1,
                    batch: None,
                    partial: false,
                });
                while recent.len() > crate::state::RECENT_LIMIT {
                    recent.pop_back();
                }
                persist_recent(&upload_app, &recent);
            } else {
                append_log(
                    &upload_app,
                    &format!(
                        "ignored deep single upload {} in {}",
                        notice.name,
                        notice.dir.display()
                    ),
                );
            }
            notify_uploads(&upload_app);
            let locale = state.ui_locale();
            let body = i18n::t_args(
                &locale,
                "notify.uploaded",
                &[
                    ("name", notice.name.clone()),
                    ("size", crate::server::listing::human_size(notice.bytes)),
                    ("peer", notice.peer.to_string()),
                ],
            );
            show_notification(&upload_app, body);
            append_log(
                &upload_app,
                &format!("uploaded {} from {}", notice.name, notice.peer),
            );
            return;
        };

        // Part of a drop. A folder becomes one row and one notification, so a
        // 1900-file folder does not become 1900 rows; a multi-file pick keeps one
        // row per file, because those files are unrelated to each other.
        let (first, folder, name, dir, files, bytes, complete, emit) = {
            let mut batches = state
                .batches
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            // A page that vanished mid-upload leaves its batch behind; an hour
            // of silence is enough to forget it, and long enough for a paused
            // upload. A late file must never become a single-file row.
            batches.retain(|_, batch| now.saturating_sub(batch.last_activity) < 3600);
            let Some(batch) = batches.get_mut(&id) else {
                append_log(
                    &upload_app,
                    &format!("ignored late file {} for batch {id}", notice.name),
                );
                return;
            };
            batch.last_activity = now;
            let first = !batch.row;
            batch.row = true;
            accumulate(batch, &notice);
            let complete = batch.expected_files > 0
                && batch.files >= batch.expected_files
                && batch.bytes >= batch.expected_bytes;
            let folder = batch.folder;
            let fallback = batch_name(batch, &notice.name);
            let (dir, name) = if folder {
                share_top(&notice.dir, &upload_roots)
                    .map(|(path, name)| (path.to_string_lossy().into_owned(), name))
                    .unwrap_or_else(|| (notice.dir.to_string_lossy().into_owned(), fallback))
            } else {
                (
                    notice.dir.to_string_lossy().into_owned(),
                    notice.name.clone(),
                )
            };
            // A folder is one row that grows, so its updates are throttled; a
            // multi-file pick is one row per file, so every file has to show.
            let emit = first || !folder || now_ms().saturating_sub(batch.last_emit) >= 300;
            if emit {
                batch.last_emit = now_ms();
            }
            (
                first,
                folder,
                name,
                dir,
                batch.files,
                batch.bytes,
                complete,
                emit,
            )
        };
        if emit {
            let mut recent = state
                .recent
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let existing = folder
                .then(|| {
                    recent
                        .iter_mut()
                        .find(|row| row.batch.as_deref() == Some(id.as_str()))
                })
                .flatten();
            match existing {
                // The folder row grows in place.
                Some(row) => {
                    row.files = files;
                    row.bytes = bytes;
                    row.dir = dir.clone();
                    row.name = name.clone();
                    row.partial = !complete;
                }
                None => {
                    if folder || is_share_root(Path::new(&dir), &upload_roots) {
                        recent.push_front(crate::state::RecentUpload {
                            name: name.clone(),
                            bytes: if folder { bytes } else { notice.bytes },
                            peer: notice.peer.to_string(),
                            dir: dir.clone(),
                            at: now,
                            kind: crate::state::ActivityKind::Upload,
                            files: if folder { files } else { 1 },
                            batch: folder.then(|| id.clone()),
                            partial: folder && !complete,
                        });
                        while recent.len() > crate::state::RECENT_LIMIT {
                            recent.pop_back();
                        }
                    } else {
                        append_log(
                            &upload_app,
                            &format!(
                                "ignored deep multi-file item {} in {}",
                                notice.name,
                                notice.dir.display()
                            ),
                        );
                    }
                }
            }
            persist_recent(&upload_app, &recent);
            drop(recent);
            notify_uploads(&upload_app);
        }
        if first {
            let (expected_files, expected_bytes) = {
                let batches = state
                    .batches
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                batches
                    .get(&id)
                    .map(|batch| (batch.expected_files, batch.expected_bytes))
                    .unwrap_or((0, 0))
            };
            let shown_files = if expected_files > 0 {
                expected_files
            } else {
                files
            };
            let shown_bytes = if expected_bytes > 0 {
                expected_bytes
            } else {
                bytes
            };
            let locale = state.ui_locale();
            let size = crate::server::listing::human_size(shown_bytes);
            let count = shown_files.to_string();
            let body = if folder {
                i18n::t_args(
                    &locale,
                    "notify.receiving_folder",
                    &[
                        ("name", name.clone()),
                        ("files", count),
                        ("size", size),
                        ("peer", notice.peer.to_string()),
                    ],
                )
            } else {
                i18n::t_args(
                    &locale,
                    "notify.receiving_many",
                    &[
                        ("files", count),
                        ("size", size),
                        ("peer", notice.peer.to_string()),
                    ],
                )
            };
            show_notification(&upload_app, body);
        }
    });

    let download_roots = share_roots.clone();
    let download_app = app.clone();
    let on_download: crate::server::DownloadHook = Arc::new(move |notice| {
        let state = download_app.state::<AppState>();
        if !is_share_root(&notice.dir, &download_roots) {
            append_log(
                &download_app,
                &format!(
                    "ignored deep download {} in {}",
                    notice.name,
                    notice.dir.display()
                ),
            );
            return;
        }
        {
            let mut recent = state
                .recent
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            recent.push_front(crate::state::RecentUpload {
                name: notice.name.clone(),
                bytes: notice.bytes,
                peer: notice.peer.to_string(),
                dir: notice.dir.to_string_lossy().into_owned(),
                at: unix_now(),
                kind: crate::state::ActivityKind::Download,
                files: 1,
                batch: None,
                partial: false,
            });
            while recent.len() > crate::state::RECENT_LIMIT {
                recent.pop_back();
            }
            persist_recent(&download_app, &recent);
        }
        // Downloads are quiet: the list gets the row, the system does not pop
        // a notification for every file someone saves.
        notify_uploads(&download_app);
        append_log(
            &download_app,
            &format!("downloaded {} by {}", notice.name, notice.peer),
        );
    });

    let clipboard_app = app.clone();
    let on_clipboard: crate::server::ClipboardHook = Arc::new(move |notice| {
        append_log(
            &clipboard_app,
            &format!("clipboard changed by {}", notice.peer),
        );
        notify_uploads(&clipboard_app);
    });

    let batch_app = app.clone();
    let batch_roots = share_roots.clone();
    let on_batch_end: crate::server::BatchHook = Arc::new(move |event| {
        let state = batch_app.state::<AppState>();
        if !event.done {
            // The page said how much it is about to send; keep that for the
            // first notification.
            let mut batches = state
                .batches
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let now = unix_now();
            batches.retain(|_, batch| now.saturating_sub(batch.last_activity) < 3600);
            let batch =
                batches
                    .entry(event.id.clone())
                    .or_insert_with(|| crate::state::PendingBatch {
                        last_activity: now,
                        ..Default::default()
                    });
            batch.folder = event.label.is_some();
            batch.label = event.label.clone().or(batch.label.take());
            batch.expected_files = event.count;
            batch.expected_bytes = event.total;
            batch.last_activity = now;
            return;
        }
        let pending = state
            .batches
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&event.id);
        // Nothing arrived for this batch, so there is nothing to report.
        let Some(pending) = pending else {
            return;
        };
        if pending.files == 0 {
            return;
        }
        let mut recent = state
            .recent
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if pending.folder
            && let Some(row) = recent
                .iter_mut()
                .find(|row| row.batch.as_deref() == Some(event.id.as_str()))
        {
            row.files = pending.files;
            row.bytes = pending.bytes;
            // Record the first level under the share root, not the deepest
            // common ancestor the files happened to share.
            if let Some((path, name)) = pending
                .dir
                .as_deref()
                .and_then(|dir| share_top(Path::new(dir), &batch_roots))
            {
                row.dir = path.to_string_lossy().into_owned();
                row.name = name;
            }
            let complete = pending.expected_files == 0
                || (pending.files >= pending.expected_files
                    && pending.bytes >= pending.expected_bytes);
            row.partial = !complete;
        }
        drop(recent);
        notify_uploads(&batch_app);
        append_log(
            &batch_app,
            &format!(
                "uploaded folder={:?} files={} bytes={} dir={} from {}",
                pending.label,
                pending.files,
                pending.bytes,
                pending.dir.unwrap_or_default(),
                pending.peer
            ),
        );
    });

    let (clipboard, page_title) = {
        let settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        (clipboard_config(&settings), settings.share_title)
    };
    let handle = ServerHandle::start(
        &paths,
        port,
        allow_lan,
        password,
        upload,
        crate::server::StartOptions {
            log,
            hooks: Some(crate::server::Hooks {
                on_urls_changed: Some(on_urls_changed),
                on_upload: Some(on_upload),
                on_download: Some(on_download),
                on_batch_end: Some(on_batch_end),
                on_clipboard: Some(on_clipboard),
            }),
            page_title,
            device_name: crate::device::name().to_string(),
        },
    )
    .map_err(|error| error_code(&error))?;
    handle.set_clipboard(clipboard);

    append_log(
        app,
        &format!(
            "server started port={port} lan={allow_lan} folders={}",
            paths.len()
        ),
    );
    *state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = Some(handle);
    *state
        .last_error
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
    notify(app);
    Ok(state::snapshot(app))
}

fn stop_server(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    append_log(app, "server stopped");
    {
        let mut current = state
            .server
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(mut server) = current.take() {
            server.stop();
        }
    }
    *state
        .last_error
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
    notify(app);
    state::snapshot(app)
}

pub fn shutdown(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut shutting_down = state
        .shutting_down
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if *shutting_down {
        return;
    }
    *shutting_down = true;
    drop(shutting_down);
    let mut current = state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(mut server) = current.take() {
        server.stop();
    }
}

#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> Snapshot {
    state::snapshot(&app)
}

#[tauri::command(async)]
pub fn start_sharing(
    app: AppHandle,
    state: State<'_, AppState>,
    shares: Vec<String>,
    port: u16,
    password: Option<String>,
) -> Result<Snapshot, String> {
    let password = password.filter(|value| !value.is_empty());
    if shares.is_empty() {
        return Err("no_folder".into());
    }
    if let Some(value) = password.as_ref()
        && value.chars().count() < MIN_PASSWORD_CHARS
    {
        return Err("short_password".into());
    }

    {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.shares = shares.clone();
        settings.port = port;
        settings.password = password.clone();
    }
    let settings = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    match start_server(
        &app,
        &shares,
        port,
        true,
        password,
        upload_config(&settings),
    ) {
        Ok(snapshot) => {
            let _ = settings.save(&app);
            Ok(snapshot)
        }
        Err(code) => {
            record_start_error(&app, &code, false);
            Err(code)
        }
    }
}

#[tauri::command(async)]
pub fn stop_sharing(app: AppHandle) -> Snapshot {
    stop_server(&app)
}

#[tauri::command]
pub fn update_prefs(
    app: AppHandle,
    state: State<'_, AppState>,
    locale: Option<String>,
    auto_start: Option<bool>,
    minimize_to_tray: Option<bool>,
    theme: Option<String>,
    shares: Option<Vec<String>>,
) -> Result<Snapshot, String> {
    let settings = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(theme) = theme {
            settings.theme = crate::settings::normalize_theme(&theme);
        }
        if let Some(shares) = shares {
            settings.shares = normalize_shares(shares);
        }
        if let Some(locale) = locale {
            settings.locale = if locale == "auto" {
                "auto".into()
            } else {
                i18n::normalize(&locale).unwrap_or("en").to_string()
            };
        }
        if let Some(auto_start) = auto_start {
            settings.auto_start = auto_start;
        }
        if let Some(minimize) = minimize_to_tray {
            settings.minimize_to_tray = minimize;
        }
        settings.clone()
    };
    let _ = settings.save(&app);
    notify(&app);
    Ok(state::snapshot(&app))
}

#[tauri::command]
pub fn update_upload(
    app: AppHandle,
    state: State<'_, AppState>,
    allow_uploads: bool,
    max_upload_mb: u32,
    regenerate: Option<bool>,
) -> Snapshot {
    let settings = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.allow_uploads = allow_uploads;
        settings.max_upload_mb = max_upload_mb.clamp(1, 1024 * 1024);
        if allow_uploads && (settings.upload_key.is_empty() || regenerate == Some(true)) {
            settings.upload_key = crate::settings::generate_key();
        }
        settings.clone()
    };
    if let Some(server) = state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
    {
        server.set_upload(upload_config(&settings));
    }
    let _ = settings.save(&app);
    notify(&app);
    state::snapshot(&app)
}

#[tauri::command(async)]
pub fn update_clipboard(app: AppHandle, state: State<'_, AppState>, allow: bool) -> Snapshot {
    let settings = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.allow_clipboard = allow;
        // The page needs a key to reach the slot; the upload key doubles as it.
        if allow && settings.upload_key.is_empty() {
            settings.upload_key = crate::settings::generate_key();
        }
        settings.clone()
    };
    if let Some(server) = state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
    {
        server.set_clipboard(clipboard_config(&settings));
    }
    let _ = settings.save(&app);
    notify(&app);
    state::snapshot(&app)
}

/// Paste: put what is on the Mac clipboard into the shared slot.
#[tauri::command]
pub fn clipboard_paste(app: AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let Some(text) = app
        .clipboard()
        .read_text()
        .ok()
        .filter(|text| !text.trim().is_empty())
    else {
        return Err("empty_clipboard".into());
    };
    if text.len() > crate::server::clipboard::MAX_TEXT {
        return Err("too_long".into());
    }
    {
        let server = state
            .server
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(server) = server.as_ref() else {
            return Err("clipboard_off".into());
        };
        server.clipboard_paste(&text);
    }
    notify(&app);
    Ok(state::snapshot(&app))
}

/// Copy: take the slot into the Mac clipboard and leave the slot empty.
#[tauri::command]
pub fn clipboard_copy(app: AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let taken = {
        let server = state
            .server
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let Some(server) = server.as_ref() else {
            return Err("clipboard_off".into());
        };
        server.clipboard_take()
    };
    let Some(slot) = taken else {
        return Err("empty_slot".into());
    };
    app.clipboard()
        .write_text(slot.text.clone())
        .map_err(|error| format!("clipboard write failed: {error}"))?;
    append_log(
        &app,
        &format!("clipboard copied chars={}", slot.text.chars().count()),
    );
    notify(&app);
    Ok(state::snapshot(&app))
}

#[tauri::command]
pub fn clipboard_clear(app: AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    if let Some(server) = state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
    {
        server.clipboard_clear();
    }
    notify(&app);
    state::snapshot(&app)
}

#[tauri::command]
pub fn check_port(port: u16) -> bool {
    crate::server::lan::port_available(port)
}

#[tauri::command]
pub fn update_share_title(app: AppHandle, state: State<'_, AppState>, title: String) -> Snapshot {
    let settings = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.share_title = crate::settings::normalize_share_title(&title);
        settings.clone()
    };
    // A running share reads the title on every request; push it so a refresh
    // shows the new name without stopping.
    if let Some(server) = state
        .server
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
    {
        server.set_page_title(settings.share_title.clone());
    }
    let _ = settings.save(&app);
    state::snapshot(&app)
}

#[tauri::command]
pub fn update_password(
    app: AppHandle,
    state: State<'_, AppState>,
    password: Option<String>,
) -> Snapshot {
    let settings = {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.password = password.filter(|value| !value.is_empty());
        settings.clone()
    };
    // Push it to the live server too, so a password typed while sharing
    // takes effect immediately instead of after a restart.
    {
        let password = settings
            .password
            .clone()
            .filter(|value| value.chars().count() >= MIN_PASSWORD_CHARS);
        if let Some(server) = state
            .server
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            server.set_password(password);
        }
    }
    let _ = settings.save(&app);
    state::snapshot(&app)
}

#[cfg(test)]
mod share_tests {
    use super::{accumulate, batch_name, common_ancestor, nearest_folder, normalize_shares};

    /// Paths come out with the platform separator, so compare folders the way
    /// std does instead of comparing strings.
    fn same_folder(actual: &str, expected: &str) -> bool {
        std::path::Path::new(actual) == std::path::Path::new(expected)
    }

    #[test]
    fn shares_are_trimmed_and_deduplicated() {
        let out = normalize_shares(vec![" /a ".into(), String::new(), "/a".into(), "/b".into()]);
        assert_eq!(out, vec!["/a".to_string(), "/b".to_string()]);
    }

    #[test]
    fn a_batch_is_named_after_its_folder_or_its_file() {
        let mut batch = crate::state::PendingBatch {
            dir: Some("/s/trip".to_string()),
            folder: true,
            ..Default::default()
        };
        assert_eq!(
            batch_name(&batch, "a.jpg"),
            "trip",
            "a folder drop is named after the folder it landed in"
        );
        batch.label = Some("holiday".to_string());
        assert_eq!(
            batch_name(&batch, "a.jpg"),
            "holiday",
            "the page's name wins"
        );
        let pick = crate::state::PendingBatch::default();
        assert_eq!(
            batch_name(&pick, "a.jpg"),
            "a.jpg",
            "a multi-file pick keeps the file's own name"
        );
    }

    #[test]
    fn a_batch_counts_files_bytes_and_the_shared_folder() {
        let mut batch = crate::state::PendingBatch::default();
        let notice = |name: &str, dir: &str, bytes: u64| crate::server::UploadNotice {
            name: name.to_string(),
            bytes,
            peer: "192.168.1.7".parse().unwrap(),
            dir: std::path::PathBuf::from(dir),
            batch: Some("b1".to_string()),
        };
        accumulate(&mut batch, &notice("a.txt", "/s/trip/day1", 10));
        accumulate(&mut batch, &notice("b.txt", "/s/trip/day2", 5));
        assert_eq!(batch.files, 2);
        assert_eq!(batch.bytes, 15);
        assert_eq!(batch.peer, "192.168.1.7");
        assert!(
            same_folder(batch.dir.as_deref().unwrap_or_default(), "/s/trip"),
            "got {:?}",
            batch.dir
        );
    }

    #[test]
    fn a_batch_opens_at_the_folder_its_files_share() {
        assert!(same_folder(
            &common_ancestor("/s/trip/day1", "/s/trip/day2"),
            "/s/trip"
        ));
        assert!(same_folder(
            &common_ancestor("/s/trip/day1", "/s/trip/day1"),
            "/s/trip/day1"
        ));
        assert!(
            same_folder(&common_ancestor("/s/trip", "/s/other"), "/s"),
            "a drop spread over two folders opens at their parent"
        );
    }

    #[test]
    fn a_deleted_upload_folder_falls_back_to_the_nearest_parent() {
        let root =
            std::env::temp_dir().join(format!("lantransport-nearest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("shared/gone")).unwrap();
        let folder = root.join("shared/gone");
        assert_eq!(
            nearest_folder(&folder.join("file.txt")),
            Some(folder.clone())
        );
        std::fs::remove_dir(&folder).unwrap();
        assert_eq!(
            nearest_folder(&folder.join("file.txt")),
            Some(root.join("shared")),
            "the parent is opened when the upload folder was deleted"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
