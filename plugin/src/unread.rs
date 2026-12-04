//! Follow-ups channel (unread 1.0.0): the pure half.
//!
//! The chat page posts `support.chat.v1.unread {n, t, at}` and
//! `support.chat.v1.identity {v}` to `window.BusymateEvents`; the app sends back
//! `support.chat.v1.open`. This module checks every message against the shared
//! schema (JSON string at most 16 KB, `n` 0..9999, `t` cut to 80, `v` 16..2048
//! characters of `A-Za-z0-9._~+/=:-`), builds the `POST /api/chat/unread`
//! request and reads its answer. No I/O, so it is unit-tested on the host.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;
pub const MAX_COUNT: u64 = 9999;
pub const MAX_PREVIEW_CHARS: usize = 80;
pub const TYPE_UNREAD: &str = "support.chat.v1.unread";
pub const TYPE_IDENTITY: &str = "support.chat.v1.identity";
pub const TYPE_OPEN: &str = "support.chat.v1.open";
/// OS secret store service name (account = assistant slug).
pub const TOKEN_SERVICE: &str = "ai.busymate.sdk.visitor";

/// What is waiting for the visitor in the chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unread {
    pub count: u32,
    /// First sentence of the newest mate message, at most 80 characters.
    pub preview: String,
    /// ISO-8601 time of that message, when known.
    pub at: Option<String>,
}

impl Unread {
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// A message from the chat page that passed the schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelEvent {
    Unread(Unread),
    Identity(String),
}

/// `^[A-Za-z0-9._~+/=:-]{16,2048}$`
pub fn valid_token(token: &str) -> bool {
    (16..=2048).contains(&token.len())
        && token.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~+/=:-".contains(&b))
}

fn clean_text(raw: &str, limit: usize) -> String {
    let flat: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let trimmed = flat.trim();
    trimmed.chars().take(limit).collect::<String>().trim().to_string()
}

fn valid_at(value: &str) -> bool {
    // ISO-8601 date-time: cheap shape check, the host only displays/forwards it.
    let b = value.as_bytes();
    value.len() <= 40
        && value.len() >= 10
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && value.bytes().all(|c| c.is_ascii_alphanumeric() || b"-:.+TZ ".contains(&c))
}

fn integer(value: &Value) -> Option<u64> {
    if let Some(n) = value.as_u64() {
        return Some(n);
    }
    let f = value.as_f64()?;
    (f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f <= u64::MAX as f64).then_some(f as u64)
}

/// Parse one message string; `None` for anything off-schema or of an unknown type.
pub fn parse_event(raw: &str) -> Option<ChannelEvent> {
    if raw.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    let value: Value = serde_json::from_str(raw).ok()?;
    let object = value.as_object()?;
    match object.get("type")?.as_str()? {
        TYPE_IDENTITY => {
            // The same type is also the host -> frame sign-in offer ({token, nonce}); ours carries `v`.
            let v = object.get("v")?.as_str()?;
            valid_token(v).then(|| ChannelEvent::Identity(v.to_string()))
        }
        TYPE_UNREAD => {
            let n = integer(object.get("n")?)?;
            if n > MAX_COUNT {
                return None;
            }
            let preview = match object.get("t") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(t)) => clean_text(t, MAX_PREVIEW_CHARS),
                Some(_) => return None,
            };
            let at = match object.get("at") {
                None | Some(Value::Null) => None,
                Some(Value::String(at)) if valid_at(at) => Some(at.clone()),
                Some(Value::String(_)) => None,
                Some(_) => return None,
            };
            if n == 0 {
                return Some(ChannelEvent::Unread(Unread::default()));
            }
            Some(ChannelEvent::Unread(Unread { count: n as u32, preview, at }))
        }
        _ => None,
    }
}

/// The count as a badge shows it: "99+" above 99.
pub fn badge_text(count: u32) -> String {
    if count > 99 { "99+".into() } else { count.to_string() }
}

/// A request the transport sends. Always `text/plain`, no cookies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub body: Option<String>,
    pub headers: Vec<(String, String)>,
}

/// The transport's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub headers: Vec<(String, String)>,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

pub fn sdk_header(version: &str) -> (String, String) {
    ("X-Busymate-SDK".into(), format!("tauri/{version}"))
}

/// `POST <origin>/api/chat/unread`, body `{"a","v"}`.
pub fn unread_request(origin: &str, assistant: &str, token: &str, version: &str) -> Option<HttpRequest> {
    if !crate::origin::valid_assistant(assistant) || !valid_token(token) {
        return None;
    }
    let origin = crate::origin::normalized_origin(origin)?;
    let body = serde_json::json!({ "a": assistant, "v": token }).to_string();
    Some(HttpRequest {
        method: "POST",
        url: format!("{origin}/api/chat/unread"),
        body: Some(body),
        headers: vec![("Content-Type".into(), "text/plain".into()), sdk_header(version)],
    })
}

/// 204 = nothing unread; 200 `{n,t,at}`; anything else (or a network error) is `None`:
/// the caller keeps the last known count.
pub fn parse_unread_answer(response: &HttpResponse) -> Option<Unread> {
    match response.status {
        204 => Some(Unread::default()),
        200 => {
            if response.body.len() > MAX_MESSAGE_BYTES {
                return None;
            }
            let value: Value = serde_json::from_str(&response.body).ok()?;
            let object = value.as_object()?;
            let n = integer(object.get("n")?)?;
            if n > MAX_COUNT {
                return None;
            }
            if n == 0 {
                return Some(Unread::default());
            }
            let preview = object.get("t").and_then(Value::as_str).map(|t| clean_text(t, MAX_PREVIEW_CHARS)).unwrap_or_default();
            let at = object.get("at").and_then(Value::as_str).filter(|a| valid_at(a)).map(str::to_string);
            Some(Unread { count: n as u32, preview, at })
        }
        _ => None,
    }
}

/// Where the visitor token lives. The default is the OS secret store; tests and
/// hosts with their own vault can supply another one.
pub trait TokenStore: Send + Sync {
    fn load(&self, assistant: &str) -> Option<String>;
    fn save(&self, assistant: &str, token: &str);
    fn delete(&self, assistant: &str);
}

/// OS secret store: Keychain (macOS), Credential Manager (Windows, DPAPI). On Linux the kernel
/// keyring (it lasts until reboot) plus an owner-only file under the user's data directory, so the
/// token survives a restart and still works without libsecret. The token is never logged.
pub struct KeyringStore;

impl KeyringStore {
    fn entry(assistant: &str) -> Option<keyring::Entry> {
        keyring::Entry::new(TOKEN_SERVICE, assistant).ok()
    }
}

/// Linux only: `$XDG_DATA_HOME` or `~/.local/share`, then `ai.busymate.sdk/<slug>.token`, mode 0600.
/// A slug that is not plain `[A-Za-z0-9._-]` is never turned into a path.
#[cfg(target_os = "linux")]
mod file_store {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;

    pub(super) fn path(assistant: &str) -> Option<PathBuf> {
        let ok = !assistant.is_empty()
            && assistant.len() <= 128
            && !assistant.starts_with('.')
            && assistant.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        if !ok {
            return None;
        }
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(base.join(super::TOKEN_SERVICE).join(format!("{assistant}.token")))
    }

    pub(super) fn load(assistant: &str) -> Option<String> {
        std::fs::read_to_string(path(assistant)?).ok().map(|s| s.trim().to_string())
    }

    pub(super) fn save(assistant: &str, token: &str) {
        let Some(path) = path(assistant) else { return };
        let Some(dir) = path.parent() else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path) {
            let _ = f.write_all(token.as_bytes());
        }
    }

    pub(super) fn delete(assistant: &str) {
        if let Some(path) = path(assistant) {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl TokenStore for KeyringStore {
    fn load(&self, assistant: &str) -> Option<String> {
        let found = Self::entry(assistant).and_then(|e| e.get_password().ok());
        #[cfg(target_os = "linux")]
        let found = found.or_else(|| file_store::load(assistant));
        let token = found?;
        valid_token(&token).then_some(token)
    }
    fn save(&self, assistant: &str, token: &str) {
        if let Some(entry) = Self::entry(assistant) {
            let _ = entry.set_password(token);
        }
        #[cfg(target_os = "linux")]
        file_store::save(assistant, token);
    }
    fn delete(&self, assistant: &str) {
        if let Some(entry) = Self::entry(assistant) {
            let _ = entry.delete_credential();
        }
        #[cfg(target_os = "linux")]
        file_store::delete(assistant);
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct MemoryStore(pub Mutex<HashMap<String, String>>);

    impl TokenStore for MemoryStore {
        fn load(&self, assistant: &str) -> Option<String> {
            self.0.lock().unwrap().get(assistant).cloned()
        }
        fn save(&self, assistant: &str, token: &str) {
            self.0.lock().unwrap().insert(assistant.into(), token.into());
        }
        fn delete(&self, assistant: &str) {
            self.0.lock().unwrap().remove(assistant);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "bv1.abcdefghijklmnop.QRSTUVWXYZ012345";

    #[test]
    fn accepts_unread_with_count_preview_and_time() {
        let raw = r#"{"type":"support.chat.v1.unread","n":2,"t":"Hi there. We saw your question.","at":"2026-12-02T10:00:00.000Z"}"#;
        assert_eq!(
            parse_event(raw),
            Some(ChannelEvent::Unread(Unread { count: 2, preview: "Hi there. We saw your question.".into(), at: Some("2026-12-02T10:00:00.000Z".into()) }))
        );
    }

    #[test]
    fn seen_message_clears_everything() {
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.unread","n":0}"#), Some(ChannelEvent::Unread(Unread::default())));
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.unread","n":0,"t":"old"}"#), Some(ChannelEvent::Unread(Unread::default())));
    }

    #[test]
    fn integer_valued_floats_pass_and_bad_counts_do_not() {
        assert!(matches!(parse_event(r#"{"type":"support.chat.v1.unread","n":3.0,"t":""}"#), Some(ChannelEvent::Unread(u)) if u.count == 3));
        for bad in [
            r#"{"type":"support.chat.v1.unread","n":-1}"#,
            r#"{"type":"support.chat.v1.unread","n":1.5}"#,
            r#"{"type":"support.chat.v1.unread","n":10000}"#,
            r#"{"type":"support.chat.v1.unread","n":"2"}"#,
            r#"{"type":"support.chat.v1.unread"}"#,
            r#"{"type":"support.chat.v1.unread","n":1,"t":5}"#,
        ] {
            assert_eq!(parse_event(bad), None, "{bad}");
        }
    }

    #[test]
    fn preview_is_cut_to_80_and_flattened() {
        let raw = format!(r#"{{"type":"support.chat.v1.unread","n":1,"t":"{}\nx"}}"#, "a".repeat(200));
        match parse_event(&raw) {
            Some(ChannelEvent::Unread(u)) => assert_eq!(u.preview.chars().count(), 80),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn identity_needs_a_valid_token_and_ignores_the_sign_in_offer() {
        let ok = format!(r#"{{"type":"support.chat.v1.identity","v":"{TOKEN}"}}"#);
        assert_eq!(parse_event(&ok), Some(ChannelEvent::Identity(TOKEN.into())));
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.identity","token":"x","nonce":"y"}"#), None);
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.identity","v":"short"}"#), None);
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.identity","v":"bad token with spaces 123456"}"#), None);
        assert!(!valid_token(&"a".repeat(2049)));
        assert!(valid_token(&"a".repeat(2048)));
    }

    #[test]
    fn unknown_types_oversize_and_non_objects_are_dropped() {
        assert_eq!(parse_event(r#"{"type":"support.chat.v1.other"}"#), None);
        assert_eq!(parse_event(r#"[1]"#), None);
        assert_eq!(parse_event("not json"), None);
        let big = format!(r#"{{"type":"support.chat.v1.unread","n":1,"t":"{}"}}"#, "a".repeat(MAX_MESSAGE_BYTES));
        assert_eq!(parse_event(&big), None);
    }

    #[test]
    fn badge_caps_at_99() {
        assert_eq!(badge_text(7), "7");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
    }

    #[test]
    fn request_is_text_plain_post_with_sdk_header() {
        let r = unread_request("https://busymate.ai/", "acme", TOKEN, "1.1.0").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "https://busymate.ai/api/chat/unread");
        assert_eq!(r.body.as_deref(), Some(format!(r#"{{"a":"acme","v":"{TOKEN}"}}"#).as_str()));
        assert!(r.headers.contains(&("Content-Type".into(), "text/plain".into())));
        assert!(r.headers.contains(&("X-Busymate-SDK".into(), "tauri/1.1.0".into())));
        assert!(unread_request("http://busymate.ai", "acme", TOKEN, "1").is_none());
        assert!(unread_request("https://busymate.ai", "Acme!", TOKEN, "1").is_none());
        assert!(unread_request("https://busymate.ai", "acme", "short", "1").is_none());
    }

    fn answer(status: u16, body: &str) -> HttpResponse {
        HttpResponse { status, body: body.into(), headers: vec![] }
    }

    #[test]
    fn answers_204_200_and_everything_else() {
        assert_eq!(parse_unread_answer(&answer(204, "")), Some(Unread::default()));
        assert_eq!(
            parse_unread_answer(&answer(200, r#"{"n":3,"t":"Hello","at":"2026-12-02T10:00:00Z"}"#)),
            Some(Unread { count: 3, preview: "Hello".into(), at: Some("2026-12-02T10:00:00Z".into()) })
        );
        assert_eq!(parse_unread_answer(&answer(500, "")), None);
        assert_eq!(parse_unread_answer(&answer(200, "{")), None);
        assert_eq!(parse_unread_answer(&answer(200, r#"{"n":99999}"#)), None);
    }

    #[test]
    fn memory_store_round_trip() {
        let store = testing::MemoryStore::default();
        store.save("acme", TOKEN);
        assert_eq!(store.load("acme").as_deref(), Some(TOKEN));
        store.delete("acme");
        assert_eq!(store.load("acme"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_file_store_round_trip_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("bm-token-{}", std::process::id()));
        // SAFETY of env: only this test sets XDG_DATA_HOME in this crate.
        std::env::set_var("XDG_DATA_HOME", &dir);
        file_store::save("demo", TOKEN);
        assert_eq!(file_store::load("demo").as_deref(), Some(TOKEN));
        let mode = std::fs::metadata(file_store::path("demo").unwrap()).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        file_store::delete("demo");
        assert!(file_store::load("demo").is_none());
        assert!(file_store::path("../evil").is_none());
        assert!(file_store::path(".hidden").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
