//! One shared text slot between the desktop window and the share page: paste on
//! one side, copy on the other, and copying empties the slot again. Nothing is
//! written to disk.

use std::time::{SystemTime, UNIX_EPOCH};

/// Anything longer is refused; a slot is for links and codes, not essays.
pub const MAX_TEXT: usize = 8 * 1024;
/// Seconds an untouched slot survives.
pub const TTL: u64 = 3600;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub text: String,
    pub peer: String,
    pub at: u64,
}

#[derive(serde::Serialize, Clone, Default, Debug)]
pub struct SlotView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

#[derive(Default)]
pub struct Store {
    slot: Option<Slot>,
}

impl Store {
    /// Paste: put a text in the slot, replacing whatever was there.
    pub fn set(&mut self, text: &str, peer: &str) {
        self.slot = Some(Slot {
            text: text.to_string(),
            peer: peer.to_string(),
            at: now(),
        });
    }

    /// Copy: read the slot, then empty it, so both sides go blank together.
    pub fn take(&mut self) -> Option<Slot> {
        self.prune();
        self.slot.take()
    }

    pub fn peek(&mut self) -> Option<Slot> {
        self.prune();
        self.slot.clone()
    }

    pub fn view(&mut self) -> SlotView {
        match self.peek() {
            Some(slot) => SlotView {
                text: Some(slot.text),
                peer: Some(slot.peer),
                at: Some(slot.at),
            },
            None => SlotView::default(),
        }
    }

    pub fn clear(&mut self) {
        self.slot = None;
    }

    fn prune(&mut self) {
        if self
            .slot
            .as_ref()
            .is_some_and(|slot| now().saturating_sub(slot.at) > TTL)
        {
            self.slot = None;
        }
    }
}

// ---------------------------------------------------------------- HTTP side

use std::io::BufRead;

use super::http::{Request, Response, query_param};
use super::i18n;
use super::{ServerContext, log_event};

fn key_ok(request: &Request, ctx: &ServerContext) -> Result<(), &'static str> {
    let config = ctx
        .clipboard
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    if !config.enabled || config.key.is_empty() {
        return Err("clipboard.err.disabled");
    }
    let supplied = request
        .header("x-clipboard-key")
        .map(str::to_string)
        .or_else(|| query_param(&request.target, "key"));
    match supplied {
        Some(key) if super::auth::constant_time_eq(key.as_bytes(), config.key.as_bytes()) => Ok(()),
        _ => Err("clipboard.err.wrong_key"),
    }
}

fn fail(status: u16, locale: &str, key: &str) -> Response {
    let body = serde_json::json!({
        "error": key,
        "message": i18n::t(locale, key),
    })
    .to_string();
    Response::bytes(status, "application/json; charset=utf-8", body.into_bytes())
        .header("Cache-Control", "no-store")
}

/// `GET /clipboard/items` — what is in the slot right now.
pub fn items(request: &Request, ctx: &ServerContext) -> Response {
    let locale = i18n::from_request(request);
    if let Err(key) = key_ok(request, ctx) {
        return fail(403, locale, key);
    }
    let view = ctx
        .clipboard_store
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .view();
    let body = serde_json::to_string(&view).unwrap_or_else(|_| "{}".into());
    Response::bytes(200, "application/json; charset=utf-8", body.into_bytes())
        .header("Cache-Control", "no-store")
}

/// `POST /clipboard` — paste: put the body into the slot.
pub fn post<R: BufRead>(
    reader: &mut R,
    request: &Request,
    ctx: &ServerContext,
    peer: std::net::IpAddr,
) -> (Response, bool) {
    let locale = i18n::from_request(request);
    if let Err(key) = key_ok(request, ctx) {
        return (fail(403, locale, key), false);
    }
    if let Some(seconds) = ctx.clipboard_limiter.blocked_for(peer) {
        return (
            fail(429, locale, "clipboard.err.too_many").header("Retry-After", seconds.to_string()),
            false,
        );
    }
    let Some(length) = request
        .header("content-length")
        .and_then(|value| value.trim().parse::<usize>().ok())
    else {
        return (fail(411, locale, "upload.err.length"), true);
    };
    if length > MAX_TEXT {
        ctx.clipboard_limiter.note_failure(peer);
        return (fail(413, locale, "clipboard.err.too_long"), false);
    }
    let mut body = vec![0u8; length];
    if reader.read_exact(&mut body).is_err() {
        return (fail(400, locale, "upload.err.interrupted"), false);
    }
    let text = String::from_utf8_lossy(&body).trim_end().to_string();
    if text.trim().is_empty() {
        return (fail(400, locale, "clipboard.err.empty"), true);
    }
    ctx.clipboard_limiter.note_success(peer);
    ctx.clipboard_store
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .set(&text, &peer.to_string());
    log_event(
        ctx,
        &format!(
            "clipboard pasted from {peer} chars={}",
            text.chars().count()
        ),
    );
    if let Some(hook) = &ctx.on_clipboard {
        hook(super::ClipboardNotice { peer });
    }
    (
        Response::empty(201).header("Cache-Control", "no-store"),
        true,
    )
}

/// `POST /clipboard/clear` — copy happened on the other side, or the user asked.
pub fn clear(request: &Request, ctx: &ServerContext) -> Response {
    let locale = i18n::from_request(request);
    if let Err(key) = key_ok(request, ctx) {
        return fail(403, locale, key);
    }
    ctx.clipboard_store
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clear();
    if let Some(hook) = &ctx.on_clipboard {
        hook(super::ClipboardNotice {
            peer: std::net::IpAddr::from(std::net::Ipv4Addr::UNSPECIFIED),
        });
    }
    Response::empty(204).header("Cache-Control", "no-store")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasting_replaces_the_previous_text() {
        let mut store = Store::default();
        store.set("first", "192.168.1.7");
        store.set("second", "192.168.1.7");
        assert_eq!(store.peek().unwrap().text, "second");
    }

    #[test]
    fn taking_empties_the_slot() {
        let mut store = Store::default();
        store.set("link", "192.168.1.7");
        assert_eq!(store.take().unwrap().text, "link");
        assert!(store.peek().is_none(), "copying must leave nothing behind");
        assert!(store.view().text.is_none());
    }

    #[test]
    fn the_view_is_empty_when_nothing_was_pasted() {
        let mut store = Store::default();
        let view = store.view();
        assert!(view.text.is_none());
        assert!(view.peer.is_none());
    }

    #[test]
    fn a_stale_slot_disappears() {
        let mut store = Store::default();
        store.set("old", "192.168.1.7");
        if let Some(slot) = store.slot.as_mut() {
            slot.at -= TTL + 1;
        }
        assert!(store.peek().is_none());
    }
}
