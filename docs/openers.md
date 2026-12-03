# Openers (openers 1.0.0)

An opener is the assistant speaking first: one to three short messages above your launcher, quick replies and a count badge, chosen for the screen the person is on. A tap opens the chat with those messages already in the thread, and a tapped quick reply is the person's first message.

**On by default.** `Builder::openers(false)` opts out: no request, no timer and no state. What shows is decided by the workspace's Console Openers settings (a workspace without openers answers `204`, so it costs one small request per screen at most, cached for the launch).

## Use it

```js
import { setScreen, onOpener, tapOpener, dismissOpener, mountLauncher } from 'tauri-plugin-busymate-ai-api'

mountLauncher()          // built-in bubbles, quick replies, badge, light/dark, accessible
await setScreen('Plans') // call when the person navigates; any screen key you like
```

Own UI instead of the built-in one:

```js
await onOpener((opener) => { /* null = it went away */
  // opener.messages (1-3), opener.quickReplies (0-4), opener.trigger, opener.id, opener.variantId
})
await tapOpener(null)  // bubble tapped: opens the chat with the opener in the thread
await tapOpener(1)     // quick reply 1 tapped: it becomes the visitor's first message
await dismissOpener()  // closed
```

Rust: `app.busymate_ai().set_screen("Plans")`, `.opener()`, `.tap_opener(Some(1)).await`, `.dismiss_opener().await`, `Builder::on_opener(..)`, `Builder::openers_limits(OpenerLimits { .. })`. Event: `busymate-ai://opener` (the opener, or `null`).

## Wire

- `GET <chat origin>/api/openers/v1?a=<assistant>&p=<screen>&l=<locale>&r=<0|1>&s=tauri&n=<visits>[&v=<visitor token>]` with `X-Busymate-SDK: tauri/<version>`. The page key is `screen:<name>` (a path starting with `/` is kept). `l` comes from your chat URL's `locale`. `r=1` once an opener was shown on this device. The visitor token is the follow-ups one.
- `200 {id, render, variant_id?, messages[1..3], replies[0..4], trigger:{kind,value}, caps?:{per_visit, per_week, quiet_days, followups_win, small_screen_badge_only}, test?}`, checked (8 KB, ids, lengths, control characters removed). `204` = nothing. `204` with `x-opener-holdout: <opener>.<variant>` = the control group: nothing is shown and `held` is reported.
- Answers are cached per screen and language for the launch, unless the server marks them `private` or `no-store`. Leaving the screen, an account change and `reset()` drop pending and shown openers.
- `POST <chat origin>/api/openers/v1/event` (`text/plain` JSON `{a, id, render, s, p, e, i?, variant_id?, v?}`), `e` = `shown | tapped | dismissed | held`. The server alone records accepted replies.
- Seed: the chat address gets `opener=<id>.<render>`, `reply=<index>`, `opener_variant`, `opener_page`. If a chat window is open it is sent to the seeded address.

## Caps and rules

- One opener per launch, three per 7 days, 7 quiet days after a close. The server's `caps` win over the defaults.
- A waiting follow-up wins: while a follow-up is unread, no opener shows, and one that is showing is hidden when the follow-up arrives.
- `delay` triggers (0 to 60 s) are honoured; `scroll` and `exit` show at once on desktop.
- Caps live in `busymate-openers.json` in the app's local data directory (timestamps only).

## Privacy

Opener answers are never cached for another visitor when marked private. No cookies and no redirects: the visitor token goes only to the chat origin. Nothing personal is kept in the opener state.
