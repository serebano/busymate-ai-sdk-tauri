//! Follow-ups and openers engine. Runtime-free: the transport, the token store
//! and the UI sink are traits, so the whole flow (visitor token -> unread count
//! -> opener choice -> caps -> events -> seed) is tested on the host with fakes.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::openers::{self, Answer, Caps, GetParams, Limits, Opener, OpenerEvent};
use crate::unread::{self, ChannelEvent, HttpRequest, HttpResponse, TokenStore, Unread};

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Sends one request. `None` = a network error (the last known state stays).
pub trait Transport: Send + Sync {
    fn send(&self, request: HttpRequest) -> BoxFuture<Option<HttpResponse>>;
}

/// Where the engine tells the host's UI (and persists the caps).
pub trait Sink: Send + Sync {
    fn unread(&self, unread: &Unread);
    fn opener(&self, opener: Option<&Opener>);
    fn load_caps(&self) -> Caps;
    fn save_caps(&self, caps: &Caps);
}

/// Which chat the features talk to: the origin of the chat URL and the assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub assistant: String,
    pub origin: String,
    pub url: String,
    pub locale: Option<String>,
}

#[derive(Default)]
struct State {
    target: Option<Target>,
    unread: Unread,
    token: Option<String>,
    token_loaded: bool,
    current: Option<Opener>,
    cache: HashMap<(String, String), Answer>,
    visits: HashMap<String, u32>,
    caps: Caps,
    caps_loaded: bool,
    generation: u64,
}

pub struct Features {
    pub unread_enabled: bool,
    pub openers_enabled: bool,
    pub limits: Option<Limits>,
    version: String,
    transport: Arc<dyn Transport>,
    store: Arc<dyn TokenStore>,
    sink: Arc<dyn Sink>,
    state: Mutex<State>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Features {
    pub fn new(
        unread_enabled: bool,
        openers_enabled: bool,
        limits: Option<Limits>,
        version: &str,
        transport: Arc<dyn Transport>,
        store: Arc<dyn TokenStore>,
        sink: Arc<dyn Sink>,
    ) -> Arc<Self> {
        Arc::new(Self { unread_enabled, openers_enabled, limits, version: version.into(), transport, store, sink, state: Mutex::new(State::default()) })
    }

    pub fn target(&self) -> Option<Target> {
        self.state.lock().unwrap().target.clone()
    }

    /// Set (or change) the chat the features belong to. A different assistant or
    /// origin drops what was cached for the old one.
    pub fn configure(&self, target: Target) {
        let had_opener = {
            let mut s = self.state.lock().unwrap();
            self.configure_locked(&mut s, target)
        };
        // The opener of the old assistant must leave the launcher too.
        if had_opener {
            self.sink.opener(None);
        }
    }

    fn configure_locked(&self, s: &mut State, target: Target) -> bool {
        let mut had_opener = false;
        let changed = s.target.as_ref().map(|t| (&t.assistant, &t.origin)) != Some((&target.assistant, &target.origin));
        if changed {
            s.token = None;
            s.token_loaded = false;
            s.unread = Unread::default();
            s.cache.clear();
            s.generation += 1;
            had_opener = s.current.take().is_some();
        }
        s.target = Some(target);
        had_opener
    }

    pub fn unread(&self) -> Unread {
        self.state.lock().unwrap().unread.clone()
    }

    pub fn current_opener(&self) -> Option<Opener> {
        self.state.lock().unwrap().current.clone()
    }

    fn token(&self) -> Option<String> {
        let (assistant, loaded, cached) = {
            let s = self.state.lock().unwrap();
            (s.target.as_ref()?.assistant.clone(), s.token_loaded, s.token.clone())
        };
        if loaded {
            return cached;
        }
        let token = self.store.load(&assistant);
        let mut s = self.state.lock().unwrap();
        s.token = token.clone();
        s.token_loaded = true;
        token
    }

    fn set_unread(&self, next: Unread) {
        let hide_opener = {
            let mut s = self.state.lock().unwrap();
            if s.unread == next {
                return;
            }
            s.unread = next.clone();
            let wins = s.current.as_ref().map(|o| o.followups_win).unwrap_or(false);
            let hide = wins && next.count > 0;
            if hide {
                s.current = None;
            }
            hide
        };
        self.sink.unread(&next);
        if hide_opener {
            self.sink.opener(None);
        }
    }

    /// A message from the chat page (already off the wire).
    pub async fn handle_event(&self, event: ChannelEvent) {
        if !self.unread_enabled {
            return;
        }
        match event {
            ChannelEvent::Identity(token) => {
                let Some(assistant) = self.target().map(|t| t.assistant) else { return };
                self.store.save(&assistant, &token);
                let mut s = self.state.lock().unwrap();
                s.token = Some(token);
                s.token_loaded = true;
            }
            ChannelEvent::Unread(next) => self.set_unread(next),
        }
    }

    /// `POST /api/chat/unread` with the stored token; works with the chat closed.
    pub async fn refresh_unread(&self) {
        if !self.unread_enabled {
            return;
        }
        let Some(target) = self.target() else { return };
        let Some(token) = self.token() else { return };
        let Some(request) = unread::unread_request(&target.origin, &target.assistant, &token, &self.version) else { return };
        if let Some(response) = self.transport.send(request).await {
            if let Some(next) = unread::parse_unread_answer(&response) {
                self.set_unread(next);
            }
        }
    }

    fn caps(&self) -> Caps {
        let loaded = self.state.lock().unwrap().caps_loaded;
        if !loaded {
            let caps = self.sink.load_caps();
            let mut s = self.state.lock().unwrap();
            if !s.caps_loaded {
                s.caps = caps;
                s.caps_loaded = true;
            }
        }
        self.state.lock().unwrap().caps.clone()
    }

    async fn post_event(&self, event: OpenerEvent, opener: &Opener, reply: Option<i64>) {
        let Some(target) = self.target() else { return };
        let token = self.token();
        if let Some(request) = openers::event_request(event, opener, &target.origin, &target.assistant, token.as_deref(), &self.version, reply) {
            let _ = self.transport.send(request).await;
        }
    }

    fn still(&self, generation: u64) -> bool {
        self.state.lock().unwrap().generation == generation
    }

    /// The person is on this screen. Fetches (once per screen and language per launch),
    /// checks caps and the follow-up rule, waits the trigger's delay, then shows.
    pub async fn set_screen(&self, screen: &str) {
        if !self.openers_enabled {
            return;
        }
        let screen = openers::normalize_screen(screen);
        let (generation, had) = {
            let mut s = self.state.lock().unwrap();
            s.generation += 1;
            let had = s.current.take().is_some();
            (s.generation, had)
        };
        if had {
            self.sink.opener(None);
        }
        if screen.is_empty() {
            return;
        }
        let Some(target) = self.target() else { return };
        let locale = openers::normalize_locale(target.locale.as_deref());
        let key = (screen.clone(), locale.clone());
        let visits = {
            let mut s = self.state.lock().unwrap();
            let v = s.visits.entry(screen.clone()).or_insert(0);
            *v += 1;
            *v
        };
        let cached = self.state.lock().unwrap().cache.get(&key).cloned();
        let answer = match cached {
            Some(answer) => answer,
            None => {
                let returning = self.caps().has_history();
                let token = self.token();
                let Some(request) = openers::get_request(&GetParams {
                    origin: &target.origin,
                    assistant: &target.assistant,
                    screen: &screen,
                    locale: Some(&locale),
                    returning,
                    token: token.as_deref(),
                    version: &self.version,
                    visits,
                }) else {
                    return;
                };
                let Some(response) = self.transport.send(request).await else { return };
                let answer = openers::read_answer(&response, &screen);
                if answer != Answer::Failed && openers::cacheable(&response) {
                    self.state.lock().unwrap().cache.insert(key, answer.clone());
                }
                answer
            }
        };
        if !self.still(generation) {
            return;
        }
        let opener = match answer {
            Answer::Opener(opener) => opener,
            Answer::Held(held) => {
                self.post_event(OpenerEvent::Held, &held, None).await;
                return;
            }
            Answer::None | Answer::Failed => return,
        };
        let limits = opener.limits.or(self.limits).unwrap_or_default();
        if !self.caps().allows(now(), &limits) || self.blocked_by_followup(&opener) {
            return;
        }
        let delay = opener.trigger.delay_seconds();
        if delay > 0 {
            tokio::time::sleep(Duration::from_secs(u64::from(delay))).await;
            if !self.still(generation) {
                return;
            }
        }
        // Re-check after the wait: a follow-up may have arrived, caps may have changed.
        let caps = {
            let mut caps = self.caps();
            if !caps.allows(now(), &limits) || self.blocked_by_followup(&opener) {
                return;
            }
            caps.record_shown(now());
            caps
        };
        {
            let mut s = self.state.lock().unwrap();
            if s.generation != generation {
                return;
            }
            s.caps = caps.clone();
            s.current = Some(opener.clone());
        }
        self.sink.save_caps(&caps);
        self.sink.opener(Some(&opener));
        self.post_event(OpenerEvent::Shown, &opener, None).await;
    }

    fn blocked_by_followup(&self, opener: &Opener) -> bool {
        opener.followups_win && self.state.lock().unwrap().unread.count > 0
    }

    /// The person closed the bubbles.
    pub async fn dismiss(&self) {
        let opener = {
            let mut s = self.state.lock().unwrap();
            s.generation += 1;
            s.current.take()
        };
        let Some(opener) = opener else { return };
        let caps = {
            let mut s = self.state.lock().unwrap();
            s.caps.record_dismissed(now());
            s.caps.clone()
        };
        self.sink.save_caps(&caps);
        self.sink.opener(None);
        self.post_event(OpenerEvent::Dismissed, &opener, None).await;
    }

    /// The person tapped the bubble (`None`) or a quick reply. Returns the opener to seed the chat with.
    pub async fn tap(&self, reply: Option<usize>) -> Option<Opener> {
        let opener = {
            let mut s = self.state.lock().unwrap();
            s.generation += 1;
            s.current.take()
        }?;
        self.sink.opener(None);
        let index = reply.filter(|i| *i < opener.quick_replies.len()).map(|i| i as i64);
        self.post_event(OpenerEvent::Tapped, &opener, index.or(Some(-1))).await;
        Some(opener)
    }

    /// A different account signed in or out: nothing personal may carry over.
    pub fn account_changed(&self) {
        let had = {
            let mut s = self.state.lock().unwrap();
            s.generation += 1;
            s.cache.clear();
            s.current.take().is_some()
        };
        if had {
            self.sink.opener(None);
        }
    }

    /// Host sign-out: forget the visitor token, the count and every opener.
    pub fn reset(&self) {
        let assistant = self.target().map(|t| t.assistant);
        if let Some(assistant) = assistant {
            self.store.delete(&assistant);
        }
        let (had_unread, had_opener) = {
            let mut s = self.state.lock().unwrap();
            s.generation += 1;
            s.cache.clear();
            s.token = None;
            s.token_loaded = true;
            let u = !s.unread.is_empty();
            s.unread = Unread::default();
            (u, s.current.take().is_some())
        };
        if had_unread {
            self.sink.unread(&Unread::default());
        }
        if had_opener {
            self.sink.opener(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unread::testing::MemoryStore;

    const TOKEN: &str = "bv1.abcdefghijklmnop.QRSTUVWXYZ012345";
    const OPENER: &str = r#"{"id":"op1","render":"r1","variant_id":"v1","messages":["Hi!"],"replies":["Pricing","Human"],"trigger":{"kind":"delay","value":0}}"#;

    #[derive(Default)]
    struct FakeTransport {
        sent: Mutex<Vec<HttpRequest>>,
        replies: Mutex<HashMap<String, HttpResponse>>,
    }

    impl FakeTransport {
        fn reply(&self, path: &str, status: u16, body: &str, headers: &[(&str, &str)]) {
            self.replies.lock().unwrap().insert(
                path.into(),
                HttpResponse { status, body: body.into(), headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() },
            );
        }
        fn count(&self, needle: &str) -> usize {
            self.sent.lock().unwrap().iter().filter(|r| r.url.contains(needle)).count()
        }
        fn bodies(&self, needle: &str) -> Vec<String> {
            self.sent.lock().unwrap().iter().filter(|r| r.url.contains(needle)).filter_map(|r| r.body.clone()).collect()
        }
    }

    impl Transport for FakeTransport {
        fn send(&self, request: HttpRequest) -> BoxFuture<Option<HttpResponse>> {
            let reply = self.replies.lock().unwrap().iter().find(|(path, _)| request.url.contains(path.as_str())).map(|(_, r)| r.clone());
            self.sent.lock().unwrap().push(request);
            Box::pin(async move { reply.or(Some(HttpResponse { status: 204, body: String::new(), headers: vec![] })) })
        }
    }

    #[derive(Default)]
    struct FakeSink {
        unread: Mutex<Vec<Unread>>,
        openers: Mutex<Vec<Option<Opener>>>,
        caps: Mutex<Caps>,
    }

    impl Sink for FakeSink {
        fn unread(&self, unread: &Unread) {
            self.unread.lock().unwrap().push(unread.clone());
        }
        fn opener(&self, opener: Option<&Opener>) {
            self.openers.lock().unwrap().push(opener.cloned());
        }
        fn load_caps(&self) -> Caps {
            self.caps.lock().unwrap().clone()
        }
        fn save_caps(&self, caps: &Caps) {
            *self.caps.lock().unwrap() = caps.clone();
        }
    }

    struct Rig {
        features: Arc<Features>,
        transport: Arc<FakeTransport>,
        sink: Arc<FakeSink>,
        store: Arc<MemoryStore>,
    }

    fn rig(unread_on: bool, openers_on: bool) -> Rig {
        let transport = Arc::new(FakeTransport::default());
        let sink = Arc::new(FakeSink::default());
        let store = Arc::new(MemoryStore::default());
        let features = Features::new(unread_on, openers_on, None, "1.1.0", transport.clone(), store.clone(), sink.clone());
        features.configure(Target {
            assistant: "acme".into(),
            origin: "https://busymate.ai".into(),
            url: "https://busymate.ai/chat/w/acme?channel=desktop_sdk&locale=ro".into(),
            locale: Some("ro".into()),
        });
        Rig { features, transport, sink, store }
    }

    #[tokio::test]
    async fn identity_is_stored_and_refresh_posts_it() {
        let r = rig(true, true);
        r.transport.reply("/api/chat/unread", 200, r#"{"n":2,"t":"Hello","at":"2026-12-02T10:00:00Z"}"#, &[]);
        r.features.refresh_unread().await;
        assert_eq!(r.transport.count("/api/chat/unread"), 0, "no token yet: no request");
        r.features.handle_event(ChannelEvent::Identity(TOKEN.into())).await;
        assert_eq!(r.store.load("acme").as_deref(), Some(TOKEN));
        r.features.refresh_unread().await;
        assert_eq!(r.transport.count("/api/chat/unread"), 1);
        assert!(r.transport.bodies("/api/chat/unread")[0].contains(TOKEN));
        assert_eq!(r.features.unread().count, 2);
        assert_eq!(r.sink.unread.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn token_survives_a_new_engine_through_the_store() {
        let r = rig(true, true);
        r.store.save("acme", TOKEN);
        r.transport.reply("/api/chat/unread", 200, r#"{"n":1,"t":"x"}"#, &[]);
        r.features.refresh_unread().await;
        assert_eq!(r.features.unread().count, 1);
    }

    #[tokio::test]
    async fn failed_refresh_keeps_the_last_count_and_204_clears() {
        let r = rig(true, true);
        r.store.save("acme", TOKEN);
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 3, preview: "p".into(), at: None })).await;
        r.transport.reply("/api/chat/unread", 500, "", &[]);
        r.features.refresh_unread().await;
        assert_eq!(r.features.unread().count, 3);
        r.transport.reply("/api/chat/unread", 204, "", &[]);
        r.features.refresh_unread().await;
        assert_eq!(r.features.unread().count, 0);
    }

    #[tokio::test]
    async fn unread_off_does_nothing() {
        let r = rig(false, true);
        r.features.handle_event(ChannelEvent::Identity(TOKEN.into())).await;
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 1, preview: String::new(), at: None })).await;
        r.features.refresh_unread().await;
        assert_eq!(r.store.load("acme"), None);
        assert_eq!(r.features.unread().count, 0);
        assert!(r.transport.sent.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn opener_flow_fetch_show_event_tap_seed() {
        let r = rig(true, true);
        r.store.save("acme", TOKEN);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[("Cache-Control", "public, s-maxage=60")]);
        r.features.set_screen("Plans").await;
        let shown = r.features.current_opener().expect("opener shown");
        assert_eq!(shown.id, "op1");
        let get = r.transport.sent.lock().unwrap()[0].clone();
        assert!(get.url.contains("a=acme") && get.url.contains("s=tauri") && get.url.contains("l=ro") && get.url.contains("p=screen%3APlans") && get.url.contains("&v="), "{}", get.url);
        assert_eq!(r.transport.count("/api/openers/v1/event"), 1);
        assert!(r.transport.bodies("/event")[0].contains(r#""e":"shown""#));
        let opener = r.features.tap(Some(1)).await.unwrap();
        assert_eq!(opener.render, "r1");
        assert!(r.transport.bodies("/event")[1].contains(r#""e":"tapped""#) && r.transport.bodies("/event")[1].contains(r#""i":1"#));
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.sink.openers.lock().unwrap().last().unwrap(), &None);
    }

    #[tokio::test]
    async fn answer_is_cached_per_screen_and_locale() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        // generous limits so caps do not hide the second show
        let limits = Some(Limits { per_visit: 9, per_week: 9, quiet_days_after_dismiss: 0 });
        let features = Features::new(true, true, limits, "1.1.0", r.transport.clone(), r.store.clone(), r.sink.clone());
        features.configure(r.features.target().unwrap());
        features.set_screen("Plans").await;
        features.set_screen("Plans").await;
        let gets = r.transport.sent.lock().unwrap().iter().filter(|q| q.method == "GET").count();
        assert_eq!(gets, 1);
    }

    #[tokio::test]
    async fn private_answers_are_fetched_again() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[("Cache-Control", "private")]);
        let limits = Some(Limits { per_visit: 9, per_week: 9, quiet_days_after_dismiss: 0 });
        let features = Features::new(true, true, limits, "1.1.0", r.transport.clone(), r.store.clone(), r.sink.clone());
        features.configure(r.features.target().unwrap());
        features.set_screen("Plans").await;
        features.set_screen("Plans").await;
        assert_eq!(r.transport.sent.lock().unwrap().iter().filter(|q| q.method == "GET").count(), 2);
    }

    #[tokio::test]
    async fn one_opener_per_launch_by_default() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_some());
        r.features.set_screen("Home").await;
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.transport.count("/event"), 1, "second screen is capped, no second shown event");
    }

    #[tokio::test]
    async fn waiting_follow_up_wins_and_hides_a_shown_opener() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 1, preview: "x".into(), at: None })).await;
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.transport.count("/event"), 0);
        // The other order: opener first, follow-up arrives later.
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_some());
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 1, preview: "x".into(), at: None })).await;
        assert!(r.features.current_opener().is_none());
    }

    #[tokio::test]
    async fn openers_off_makes_no_request() {
        let r = rig(true, false);
        r.features.set_screen("Plans").await;
        assert!(r.transport.sent.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn no_content_and_errors_show_nothing() {
        let r = rig(true, true);
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_none());
        r.transport.reply("/api/openers/v1?", 500, "", &[]);
        r.features.set_screen("Other").await;
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.transport.count("/event"), 0);
    }

    #[tokio::test]
    async fn control_group_reports_held_and_shows_nothing() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 204, "", &[("x-opener-holdout", "op1.var9")]);
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_none());
        let body = &r.transport.bodies("/event")[0];
        assert!(body.contains(r#""e":"held""#) && body.contains("var9") && !body.contains("render"));
    }

    #[tokio::test]
    async fn dismiss_reports_and_starts_the_quiet_period() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.set_screen("Plans").await;
        r.features.dismiss().await;
        assert!(r.features.current_opener().is_none());
        assert!(r.transport.bodies("/event")[1].contains(r#""e":"dismissed""#));
        assert!(r.sink.caps.lock().unwrap().dismissed.is_some());
        assert_eq!(r.sink.caps.lock().unwrap().shown.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn delay_trigger_waits_and_a_new_screen_cancels_it() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, r#"{"id":"op1","render":"r1","messages":["Hi"],"trigger":{"kind":"delay","value":5}}"#, &[]);
        let f = r.features.clone();
        let task = tokio::spawn(async move { f.set_screen("Plans").await });
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(r.features.current_opener().is_none(), "not yet");
        tokio::time::sleep(Duration::from_secs(4)).await;
        task.await.unwrap();
        assert!(r.features.current_opener().is_some());

        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, r#"{"id":"op1","render":"r1","messages":["Hi"],"trigger":{"kind":"delay","value":5}}"#, &[]);
        let f = r.features.clone();
        let task = tokio::spawn(async move { f.set_screen("Plans").await });
        tokio::time::sleep(Duration::from_secs(2)).await;
        r.features.set_screen("   ").await; // leaving the screen cancels the pending opener
        tokio::time::sleep(Duration::from_secs(10)).await;
        task.await.unwrap();
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.transport.count("/event"), 0);
    }

    #[tokio::test]
    async fn account_change_clears_opener_and_cache_reset_clears_token() {
        let r = rig(true, true);
        r.store.save("acme", TOKEN);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.set_screen("Plans").await;
        r.features.account_changed();
        assert!(r.features.current_opener().is_none());
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 2, preview: String::new(), at: None })).await;
        r.features.reset();
        assert_eq!(r.store.load("acme"), None);
        assert_eq!(r.features.unread().count, 0);
    }

    #[tokio::test]
    async fn changing_assistant_drops_old_state() {
        let r = rig(true, true);
        r.features.handle_event(ChannelEvent::Unread(Unread { count: 2, preview: String::new(), at: None })).await;
        r.features.configure(Target { assistant: "other".into(), origin: "https://busymate.ai".into(), url: "https://busymate.ai/chat/w/other".into(), locale: None });
        assert_eq!(r.features.unread().count, 0);
    }

    #[tokio::test]
    async fn changing_assistant_removes_the_old_opener_from_the_launcher() {
        let r = rig(true, true);
        r.transport.reply("/api/openers/v1?", 200, OPENER, &[]);
        r.features.set_screen("Plans").await;
        assert!(r.features.current_opener().is_some());
        r.features.configure(Target { assistant: "other".into(), origin: "https://busymate.ai".into(), url: "https://busymate.ai/chat/w/other".into(), locale: None });
        assert!(r.features.current_opener().is_none());
        assert_eq!(r.sink.openers.lock().unwrap().last().unwrap(), &None, "the launcher is told");
    }
}
