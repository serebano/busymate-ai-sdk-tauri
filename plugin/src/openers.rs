//! Openers (openers 1.0.0): the pure half.
//!
//! An opener is the assistant speaking first: one to three short messages above
//! your launcher, quick replies and a count badge, chosen for the screen the
//! person is on. A tap opens the chat with those messages already in the
//! thread. This module holds everything that needs no I/O: the value, the
//! checks the server's answer must pass, the requests, the caps and the seeded
//! chat address. Contract: `GET /api/openers/v1`, `POST /api/openers/v1/event`,
//! chat address `…?opener=<id>.<render>[&reply=<index>]`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::Url;

use crate::unread::{sdk_header, valid_token, HttpRequest, HttpResponse};

pub const MAX_MESSAGES: usize = 3;
pub const MAX_REPLIES: usize = 4;
pub const MAX_MESSAGE_CHARS: usize = 300;
pub const MAX_REPLY_CHARS: usize = 60;
pub const MAX_SCREEN_CHARS: usize = 120;
pub const MAX_BYTES: usize = 8192;
/// The platform value the server sees (`s=`).
pub const SURFACE: &str = "tauri";
const WEEK_SECS: u64 = 7 * 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TriggerKind {
    Delay,
    Scroll,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub kind: TriggerKind,
    /// Seconds for `delay` (0 to 60). `scroll` and `exit` are web matters; a desktop app shows them at once.
    pub value: u32,
}

impl Default for Trigger {
    fn default() -> Self {
        Self { kind: TriggerKind::Delay, value: 0 }
    }
}

impl Trigger {
    pub fn delay_seconds(&self) -> u32 {
        if self.kind == TriggerKind::Delay { self.value } else { 0 }
    }
}

/// How often openers may show. The defaults are the Console's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub per_visit: u32,
    pub per_week: u32,
    pub quiet_days_after_dismiss: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { per_visit: 1, per_week: 3, quiet_days_after_dismiss: 7 }
    }
}

/// One opener chosen for a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opener {
    pub id: String,
    /// The cached rendering for this screen and language (what the chat seeds the thread with).
    pub render: String,
    pub variant_id: Option<String>,
    pub messages: Vec<String>,
    pub quick_replies: Vec<String>,
    pub trigger: Trigger,
    /// The screen key this opener was chosen for.
    pub screen: String,
    #[serde(skip)]
    pub limits: Option<Limits>,
    #[serde(skip)]
    pub followups_win: bool,
    /// The Console's "small screens: badge only": a window narrower than 480 px shows the badge without the bubbles.
    #[serde(default)]
    pub small_screen_badge_only: bool,
    pub is_test: bool,
}

/// What the person did with an opener (wire names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenerEvent {
    Shown,
    Tapped,
    Dismissed,
    Held,
}

impl OpenerEvent {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Shown => "shown",
            Self::Tapped => "tapped",
            Self::Dismissed => "dismissed",
            Self::Held => "held",
        }
    }
}

fn valid_id(value: &str) -> bool {
    (1..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn clean_list(values: &[Value], max_count: usize, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    for value in values.iter().take(max_count * 2) {
        let Some(text) = value.as_str() else { continue };
        let flat: String = text.chars().take(max_chars * 2).map(|c| if c.is_control() { ' ' } else { c }).collect();
        let flat = flat.trim();
        if flat.is_empty() {
            continue;
        }
        out.push(flat.chars().take(max_chars).collect());
        if out.len() == max_count {
            break;
        }
    }
    out
}

fn count(value: Option<&Value>, fallback: u32) -> u32 {
    match value.and_then(Value::as_f64) {
        Some(n) if n.is_finite() && n >= 0.0 => n.min(100_000.0) as u32,
        _ => fallback,
    }
}

/// The opener in a 200 body, or `None` when anything is off. Never keeps the body.
pub fn parse_opener(body: &str, screen: &str) -> Option<Opener> {
    if body.len() > MAX_BYTES {
        return None;
    }
    let value: Value = serde_json::from_str(body).ok()?;
    let object = value.as_object()?;
    let id = object.get("id")?.as_str().filter(|v| valid_id(v))?.to_string();
    let render = object.get("render")?.as_str().filter(|v| valid_id(v))?.to_string();
    let variant_id = match object.get("variant_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(v)) if valid_id(v) => Some(v.clone()),
        Some(_) => return None,
    };
    let messages = clean_list(object.get("messages")?.as_array()?, MAX_MESSAGES, MAX_MESSAGE_CHARS);
    if messages.is_empty() {
        return None;
    }
    let quick_replies = object.get("replies").and_then(Value::as_array).map(|r| clean_list(r, MAX_REPLIES, MAX_REPLY_CHARS)).unwrap_or_default();
    let mut trigger = Trigger::default();
    if let Some(raw) = object.get("trigger").and_then(Value::as_object) {
        let kind = match raw.get("kind").and_then(Value::as_str)? {
            "delay" => TriggerKind::Delay,
            "scroll" => TriggerKind::Scroll,
            "exit" => TriggerKind::Exit,
            _ => return None,
        };
        let seconds = raw.get("value").and_then(Value::as_f64).filter(|n| n.is_finite()).map(|n| n.round().clamp(0.0, 60.0) as u32).unwrap_or(0);
        trigger = Trigger { kind, value: seconds };
    }
    let caps = object.get("caps").and_then(Value::as_object);
    let limits = caps.map(|c| Limits {
        per_visit: count(c.get("per_visit"), 1),
        per_week: count(c.get("per_week"), 3),
        quiet_days_after_dismiss: count(c.get("quiet_days"), 7),
    });
    Some(Opener {
        id,
        render,
        variant_id,
        messages,
        quick_replies,
        trigger,
        screen: screen.to_string(),
        limits,
        followups_win: caps.and_then(|c| c.get("followups_win")).and_then(Value::as_bool).unwrap_or(true),
        small_screen_badge_only: caps.and_then(|c| c.get("small_screen_badge_only")).and_then(Value::as_bool).unwrap_or(false),
        is_test: object.get("test").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// A screen key as the server and Console know it: at most 120 characters of
/// `A-Z a-z 0-9 space _ . / : -`, trimmed. Anything else gives `""` (no opener).
pub fn normalize_screen(raw: &str) -> String {
    let t = raw.trim();
    let ok = !t.is_empty() && t.chars().count() <= MAX_SCREEN_CHARS && t.bytes().all(|b| b.is_ascii_alphanumeric() || b" _./:-".contains(&b));
    if ok { t.to_string() } else { String::new() }
}

/// The page key on the wire: paths and `screen:` keys stay, a bare name gets `screen:`.
pub fn page_key(screen: &str) -> String {
    if screen.starts_with('/') || screen.starts_with("screen:") { screen.to_string() } else { format!("screen:{screen}") }
}

/// A BCP 47 tag ("en", "ro-MD"); anything else gives "en".
pub fn normalize_locale(raw: Option<&str>) -> String {
    fn ok(tag: &str) -> bool {
        let mut parts = tag.split('-');
        let first = parts.next().unwrap_or("");
        if !(2..=3).contains(&first.len()) || !first.bytes().all(|b| b.is_ascii_alphabetic()) {
            return false;
        }
        let rest: Vec<&str> = parts.collect();
        rest.len() <= 2 && rest.iter().all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    }
    match raw {
        Some(tag) if ok(tag) => tag.to_string(),
        _ => "en".to_string(),
    }
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub struct GetParams<'a> {
    pub origin: &'a str,
    pub assistant: &'a str,
    pub screen: &'a str,
    pub locale: Option<&'a str>,
    pub returning: bool,
    pub token: Option<&'a str>,
    pub version: &'a str,
    pub visits: u32,
}

/// `GET <origin>/api/openers/v1?a&p&l&r&s=tauri[&n][&v]`, no cookies.
pub fn get_request(p: &GetParams) -> Option<HttpRequest> {
    let page = normalize_screen(p.screen);
    if page.is_empty() || !crate::origin::valid_assistant(p.assistant) {
        return None;
    }
    let origin = crate::origin::normalized_origin(p.origin)?;
    let mut url = format!(
        "{origin}/api/openers/v1?a={}&p={}&l={}&r={}&s={SURFACE}&n={}",
        encode(p.assistant),
        encode(&page_key(&page)),
        encode(&normalize_locale(p.locale)),
        if p.returning { 1 } else { 0 },
        p.visits.clamp(1, 1_000_000)
    );
    if let Some(token) = p.token.filter(|t| valid_token(t)) {
        url.push_str("&v=");
        url.push_str(&encode(token));
    }
    Some(HttpRequest { method: "GET", url, body: None, headers: vec![sdk_header(p.version)] })
}

/// `POST <origin>/api/openers/v1/event`, a `text/plain` JSON body.
pub fn event_request(
    event: OpenerEvent,
    opener: &Opener,
    origin: &str,
    assistant: &str,
    token: Option<&str>,
    version: &str,
    reply_index: Option<i64>,
) -> Option<HttpRequest> {
    if !crate::origin::valid_assistant(assistant) {
        return None;
    }
    let origin = crate::origin::normalized_origin(origin)?;
    let mut body = serde_json::Map::new();
    body.insert("a".into(), assistant.into());
    body.insert("id".into(), opener.id.clone().into());
    if event != OpenerEvent::Held {
        body.insert("render".into(), opener.render.clone().into());
    }
    body.insert("s".into(), SURFACE.into());
    body.insert("p".into(), page_key(&opener.screen).into());
    body.insert("e".into(), event.wire().into());
    if event == OpenerEvent::Tapped {
        body.insert("i".into(), reply_index.unwrap_or(-1).into());
    }
    if opener.is_test {
        body.insert("x".into(), 1.into());
    }
    if let Some(variant) = &opener.variant_id {
        body.insert("variant_id".into(), variant.clone().into());
    }
    if let Some(token) = token.filter(|t| valid_token(t)) {
        body.insert("v".into(), token.into());
    }
    Some(HttpRequest {
        method: "POST",
        url: format!("{origin}/api/openers/v1/event"),
        body: Some(Value::Object(body).to_string()),
        headers: vec![("Content-Type".into(), "text/plain".into()), sdk_header(version)],
    })
}

/// What the engine decides from the server's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Opener(Opener),
    /// 204 with `x-opener-holdout`: the control group. Nothing is shown; `held` is reported.
    Held(Opener),
    None,
    Failed,
}

pub fn read_answer(response: &HttpResponse, screen: &str) -> Answer {
    match response.status {
        204 => match response.header("x-opener-holdout").and_then(|v| holdout(v, screen)) {
            Some(opener) => Answer::Held(opener),
            None => Answer::None,
        },
        200 => parse_opener(&response.body, screen).map(Answer::Opener).unwrap_or(Answer::Failed),
        _ => Answer::Failed,
    }
}

fn holdout(value: &str, screen: &str) -> Option<Opener> {
    let (opener, variant) = value.split_once('.')?;
    if !valid_id(opener) || !valid_id(variant) {
        return None;
    }
    Some(Opener {
        id: opener.into(),
        render: String::new(),
        variant_id: Some(variant.into()),
        messages: vec![],
        quick_replies: vec![],
        trigger: Trigger::default(),
        screen: screen.into(),
        limits: None,
        followups_win: true,
        small_screen_badge_only: false,
        is_test: false,
    })
}

/// A private or `no-store` answer must not be reused for another visitor.
pub fn cacheable(response: &HttpResponse) -> bool {
    let cc = response.header("cache-control").unwrap_or("").to_ascii_lowercase();
    if cc.split(',').any(|d| matches!(d.split('=').next().map(str::trim), Some("private") | Some("no-store"))) {
        return false;
    }
    serde_json::from_str::<Value>(&response.body).ok().and_then(|v| v.get("private").and_then(Value::as_bool)) != Some(true)
}

/// The chat address that opens with the opener already in the thread. Earlier seed items are replaced.
pub fn seeded_chat_url(base: &Url, opener: &Opener, reply: Option<usize>) -> Url {
    const SEED: [&str; 6] = ["opener", "reply", "opener_variant", "opener_page", "opener_surface", "opener_test"];
    let kept: Vec<(String, String)> = base.query_pairs().filter(|(k, _)| !SEED.contains(&k.as_ref())).map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    let mut url = base.clone();
    {
        let mut pairs = url.query_pairs_mut();
        pairs.clear();
        for (k, v) in &kept {
            pairs.append_pair(k, v);
        }
        pairs.append_pair("opener", &format!("{}.{}", opener.id, opener.render));
        if let Some(i) = reply.filter(|i| *i < opener.quick_replies.len()) {
            pairs.append_pair("reply", &i.to_string());
        }
        if let Some(variant) = &opener.variant_id {
            pairs.append_pair("opener_variant", variant);
        }
        if !opener.screen.is_empty() {
            pairs.append_pair("opener_page", &page_key(&opener.screen));
        }
        // The SDK pins channel=desktop_sdk, so the frame needs the surface to seed (POST /api/openers/v1/seed?s=).
        pairs.append_pair("opener_surface", "tauri");
        if opener.is_test {
            pairs.append_pair("opener_test", "1");
        }
    }
    url
}

/// How often an opener may show. Counted when the bubbles are drawn; kept on the device
/// (the per-launch count is not: a new launch is a new visit).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Caps {
    #[serde(default)]
    pub shown: Vec<u64>,
    #[serde(default)]
    pub dismissed: Option<u64>,
    #[serde(skip)]
    pub visit_count: u32,
}

impl Caps {
    /// Has anything been shown before? (a returning visitor)
    pub fn has_history(&self) -> bool {
        !self.shown.is_empty() || self.dismissed.is_some()
    }

    pub fn allows(&self, now: u64, limits: &Limits) -> bool {
        if self.visit_count >= limits.per_visit {
            return false;
        }
        if self.shown.iter().filter(|t| now.saturating_sub(**t) < WEEK_SECS).count() as u32 >= limits.per_week {
            return false;
        }
        if let Some(d) = self.dismissed {
            if now.saturating_sub(d) < u64::from(limits.quiet_days_after_dismiss) * 86_400 {
                return false;
            }
        }
        true
    }

    pub fn record_shown(&mut self, now: u64) {
        self.visit_count += 1;
        self.shown.retain(|t| now.saturating_sub(*t) < WEEK_SECS);
        self.shown.push(now);
        let excess = self.shown.len().saturating_sub(32);
        self.shown.drain(..excess);
    }

    pub fn record_dismissed(&mut self, now: u64) {
        self.dismissed = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"id":"op1","rev":2,"render":"r1","variant_id":"v1","messages":["Hi!","Need help with plans?"],"replies":["Pricing","Talk to a human"],"trigger":{"kind":"delay","value":5},"caps":{"per_visit":2,"per_week":4,"quiet_days":3,"followups_win":false}}"#;

    fn response(status: u16, body: &str, headers: &[(&str, &str)]) -> HttpResponse {
        HttpResponse { status, body: body.into(), headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    #[test]
    fn parses_a_full_answer() {
        let o = parse_opener(BODY, "Plans").unwrap();
        assert_eq!((o.id.as_str(), o.render.as_str(), o.variant_id.as_deref()), ("op1", "r1", Some("v1")));
        assert_eq!(o.messages, vec!["Hi!", "Need help with plans?"]);
        assert_eq!(o.quick_replies.len(), 2);
        assert_eq!(o.trigger, Trigger { kind: TriggerKind::Delay, value: 5 });
        assert_eq!(o.limits, Some(Limits { per_visit: 2, per_week: 4, quiet_days_after_dismiss: 3 }));
        assert!(!o.followups_win);
        assert_eq!(o.screen, "Plans");
    }

    #[test]
    fn limits_messages_replies_and_delay() {
        let long = "x".repeat(400);
        let body = format!(
            r#"{{"id":"a","render":"b","messages":["1","2","3","4"," ","{long}"],"replies":["a","b","c","d","e"],"trigger":{{"kind":"delay","value":999}}}}"#
        );
        let o = parse_opener(&body, "Home").unwrap();
        assert_eq!(o.messages.len(), 3);
        assert_eq!(o.quick_replies.len(), 4);
        assert_eq!(o.trigger.value, 60);
        let o = parse_opener(&format!(r#"{{"id":"a","render":"b","messages":["{long}"]}}"#), "Home").unwrap();
        assert_eq!(o.messages[0].chars().count(), 300);
        assert_eq!(o.limits, None);
    }

    #[test]
    fn rejects_bad_answers() {
        for bad in [
            r#"{"render":"b","messages":["x"]}"#,
            r#"{"id":"a b","render":"b","messages":["x"]}"#,
            r#"{"id":"a","render":"b","messages":[]}"#,
            r#"{"id":"a","render":"b","messages":[1]}"#,
            r#"{"id":"a","render":"b","variant_id":5,"messages":["x"]}"#,
            r#"{"id":"a","render":"b","messages":["x"],"trigger":{"kind":"later"}}"#,
            "[]",
            "nope",
        ] {
            assert_eq!(parse_opener(bad, "Home"), None, "{bad}");
        }
        assert_eq!(parse_opener(&format!(r#"{{"id":"a","render":"b","messages":["{}"]}}"#, "x".repeat(MAX_BYTES)), "Home"), None);
    }

    #[test]
    fn scroll_and_exit_show_at_once() {
        let o = parse_opener(r#"{"id":"a","render":"b","messages":["x"],"trigger":{"kind":"scroll","value":40}}"#, "Home").unwrap();
        assert_eq!(o.trigger.delay_seconds(), 0);
    }

    #[test]
    fn screen_and_locale_normalisation() {
        assert_eq!(normalize_screen("  Plans "), "Plans");
        assert_eq!(normalize_screen("/pricing/pro"), "/pricing/pro");
        assert_eq!(normalize_screen("bad<script>"), "");
        assert_eq!(normalize_screen(""), "");
        assert_eq!(normalize_screen(&"a".repeat(121)), "");
        assert_eq!(page_key("Plans"), "screen:Plans");
        assert_eq!(page_key("/x"), "/x");
        assert_eq!(page_key("screen:Home"), "screen:Home");
        assert_eq!(normalize_locale(Some("ro-MD")), "ro-MD");
        assert_eq!(normalize_locale(Some("x")), "en");
        assert_eq!(normalize_locale(Some("en_US")), "en");
        assert_eq!(normalize_locale(None), "en");
    }

    #[test]
    fn get_request_shape() {
        let r = get_request(&GetParams {
            origin: "https://busymate.ai",
            assistant: "acme",
            screen: "Plans",
            locale: Some("ro"),
            returning: true,
            token: Some("bv1.abcdefghijklmnop.QRSTUV"),
            version: "1.1.0",
            visits: 2,
        })
        .unwrap();
        assert_eq!(r.method, "GET");
        assert_eq!(
            r.url,
            "https://busymate.ai/api/openers/v1?a=acme&p=screen%3APlans&l=ro&r=1&s=tauri&n=2&v=bv1.abcdefghijklmnop.QRSTUV"
        );
        assert!(r.headers.contains(&("X-Busymate-SDK".into(), "tauri/1.1.0".into())));
        let none = get_request(&GetParams { origin: "https://busymate.ai", assistant: "acme", screen: "<>", locale: None, returning: false, token: None, version: "1", visits: 1 });
        assert!(none.is_none());
        let anon = get_request(&GetParams { origin: "https://busymate.ai", assistant: "acme", screen: "Home", locale: None, returning: false, token: None, version: "1", visits: 0 }).unwrap();
        assert!(!anon.url.contains("&v=") && anon.url.contains("&n=1"));
    }

    #[test]
    fn event_bodies() {
        let o = parse_opener(BODY, "Plans").unwrap();
        let r = event_request(OpenerEvent::Tapped, &o, "https://busymate.ai", "acme", Some("bv1.abcdefghijklmnop.QRSTUV"), "1.1.0", Some(1)).unwrap();
        let v: Value = serde_json::from_str(r.body.as_deref().unwrap()).unwrap();
        assert_eq!(v["e"], "tapped");
        assert_eq!(v["i"], 1);
        assert_eq!(v["s"], "tauri");
        assert_eq!(v["p"], "screen:Plans");
        assert_eq!(v["render"], "r1");
        assert_eq!(v["variant_id"], "v1");
        assert_eq!(r.url, "https://busymate.ai/api/openers/v1/event");
        assert!(r.headers.contains(&("Content-Type".into(), "text/plain".into())));
        let shown: Value = serde_json::from_str(event_request(OpenerEvent::Shown, &o, "https://busymate.ai", "acme", None, "1", None).unwrap().body.as_deref().unwrap()).unwrap();
        assert!(shown.get("i").is_none() && shown.get("v").is_none());
        let held: Value = serde_json::from_str(event_request(OpenerEvent::Held, &o, "https://busymate.ai", "acme", None, "1", None).unwrap().body.as_deref().unwrap()).unwrap();
        assert!(held.get("render").is_none());
        assert_eq!(held["e"], "held");
    }

    #[test]
    fn answers_and_holdout() {
        assert!(matches!(read_answer(&response(200, BODY, &[]), "Plans"), Answer::Opener(_)));
        assert_eq!(read_answer(&response(200, "{}", &[]), "Plans"), Answer::Failed);
        assert_eq!(read_answer(&response(204, "", &[]), "Plans"), Answer::None);
        assert_eq!(read_answer(&response(500, "", &[]), "Plans"), Answer::Failed);
        match read_answer(&response(204, "", &[("X-Opener-Holdout", "op1.var2")]), "Plans") {
            Answer::Held(o) => assert_eq!((o.id.as_str(), o.variant_id.as_deref()), ("op1", Some("var2"))),
            other => panic!("{other:?}"),
        }
        assert_eq!(read_answer(&response(204, "", &[("x-opener-holdout", "bad value")]), "Plans"), Answer::None);
    }

    #[test]
    fn private_answers_are_not_cacheable() {
        assert!(cacheable(&response(200, BODY, &[("Cache-Control", "public, s-maxage=60")])));
        assert!(!cacheable(&response(200, BODY, &[("Cache-Control", "private, max-age=0")])));
        assert!(!cacheable(&response(200, BODY, &[("cache-control", "no-store")])));
        assert!(!cacheable(&response(200, r#"{"private":true}"#, &[])));
    }

    #[test]
    fn small_screen_badge_only_reaches_the_launcher() {
        let body = r#"{"id":"op1","render":"r1","messages":["Hi"],"replies":[],"trigger":{"kind":"delay","value":0},"caps":{"small_screen_badge_only":true}}"#;
        let o = parse_opener(body, "Plans").unwrap();
        assert!(o.small_screen_badge_only);
        // The launcher reads it from the serialised opener to hide the bubbles in a window under 480 px.
        assert_eq!(serde_json::to_value(&o).unwrap()["smallScreenBadgeOnly"], serde_json::json!(true));
        let plain = parse_opener(BODY, "Plans").unwrap();
        assert_eq!(serde_json::to_value(&plain).unwrap()["smallScreenBadgeOnly"], serde_json::json!(false));
    }

    #[test]
    fn seed_url_replaces_old_seed_and_keeps_other_items() {
        let o = parse_opener(BODY, "Plans").unwrap();
        let base = Url::parse("https://busymate.ai/chat/w/acme?channel=desktop_sdk&locale=en&opener=old.old&reply=9").unwrap();
        let url = seeded_chat_url(&base, &o, Some(1));
        let q: Vec<(String, String)> = url.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
        assert_eq!(q[0], ("channel".into(), "desktop_sdk".into()));
        assert!(q.contains(&("opener".into(), "op1.r1".into())));
        assert!(q.contains(&("reply".into(), "1".into())));
        assert!(q.contains(&("opener_variant".into(), "v1".into())));
        assert!(q.contains(&("opener_page".into(), "screen:Plans".into())));
        assert!(q.contains(&("opener_surface".into(), "tauri".into())));
        assert_eq!(q.iter().filter(|(k, _)| k == "opener").count(), 1);
        assert!(!q.contains(&("reply".into(), "9".into())));
        let no_reply = seeded_chat_url(&base, &o, Some(7));
        assert!(!no_reply.query_pairs().any(|(k, _)| k == "reply"));
    }

    #[test]
    fn caps_per_visit_week_and_quiet_days() {
        let limits = Limits::default();
        let mut caps = Caps::default();
        assert!(!caps.has_history());
        assert!(caps.allows(1000, &limits));
        caps.record_shown(1000);
        assert!(caps.has_history());
        assert!(!caps.allows(1001, &limits), "one per visit");
        caps.visit_count = 0;
        caps.record_shown(2000);
        caps.visit_count = 0;
        caps.record_shown(3000);
        caps.visit_count = 0;
        assert!(!caps.allows(4000, &limits), "three per week");
        let mut later = Caps { shown: vec![1000], dismissed: None, visit_count: 0 };
        assert!(later.allows(1000 + WEEK_SECS, &limits));
        later.record_dismissed(5000);
        later.visit_count = 0;
        assert!(!later.allows(5000 + 6 * 86_400, &limits), "quiet days");
        assert!(later.allows(5000 + 7 * 86_400, &limits));
    }

    #[test]
    fn caps_round_trip_without_the_visit_count() {
        let mut caps = Caps::default();
        caps.record_shown(10);
        caps.record_dismissed(20);
        let json = serde_json::to_string(&caps).unwrap();
        let back: Caps = serde_json::from_str(&json).unwrap();
        assert_eq!(back.shown, vec![10]);
        assert_eq!(back.dismissed, Some(20));
        assert_eq!(back.visit_count, 0);
    }
}
