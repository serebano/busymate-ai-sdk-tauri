# Changelog

## Unreleased

- License: the SDK is now MIT. Adds a `LICENSE` file; packages carry it from the next release. No SDK code or wire change.

## 1.1.3

- **Linux keeps the visitor token across restarts** (serebano/busymate-ai-src#7676). The kernel keyring does not survive a reboot, so on Linux the unread badge and the opener's visitor identity were lost after a restart. The default token store now also writes the token to `$XDG_DATA_HOME/ai.busymate.sdk.visitor/<assistant>.token` (default `~/.local/share`), mode 0600 in a 0700 folder, and reads it back when the keyring is empty; sign-out deletes both. macOS and Windows are unchanged. `plugin/src/unread.rs` only; no wire, identity bridge or microphone change.

## 1.1.2

- **Bubbles read on any window background** (serebano/busymate-ai-src#7676). The built-in launcher's follow-up bubble, opener bubbles, quick replies and button wear one elevation: a hairline edge, a tight contact shadow and a soft ambient one (`0 1px 2px, 0 6px 20px` at 13% black, the website widget's values). The quick replies had no shadow. In dark mode the edge turns light and the shadows deepen. `plugin/guest-js/launcher.js` only; no layout change, no asset, no request, no Rust or wire change.

## 1.1.1

Launcher and example fixes (serebano/busymate-ai-src#7676), found in the real-window proof on macOS. The built-in launcher (`guest-js/launcher.js`) styled itself with an inline `<style>` element, which a strict `style-src 'self'` CSP (the Tauri default, and this example's) blocks, so in a packaged app the badge and bubbles drew unstyled at the bottom left. It now uses a constructable stylesheet (not an inline style) and keeps the `<style>` element as the fallback for older webviews. The example's Reset button handler also contained a pasted copy of the launcher/openers setup (a second launcher and a second `configure` on every Reset); it is removed. No change to the identity bridge or microphone adapter (pinned hashes unchanged).

## 1.1.0

Follow-ups and Openers (serebano/busymate-ai-src#7676). New files `plugin/src/unread.rs`, `openers.rs`, `features.rs`, `http.rs`, `events-init.js` and `plugin/guest-js/launcher.js`; `lib.rs`, `commands.rs`, `build.rs`, the JS bindings and the permission set change. The frozen identity wire v2 (build 2.0.0), `bridge.rs`, `chat-init.js` and the microphone adapter 1.0.0 are byte-for-byte unchanged. Version 1.0.4 stays immutable.

- **Follow-ups channel (unread 1.0.0).** The plugin injects `window.BusymateEvents` (a separate init script, chat origins only). The chat posts `support.chat.v1.unread {n,t,at}` and `support.chat.v1.identity {v}`; the plugin command `events` checks sender, origin and schema; the app sends `support.chat.v1.open` back. The visitor token is kept in the OS secret store (Keychain, Credential Manager/DPAPI, Linux kernel keyring), never logged. `refresh_unread()` calls `POST /api/chat/unread` and runs on start, on window focus and after the chat closes, so the badge works with the chat closed. On by default; `Builder::unread(false)` opts out.
- **Openers (openers 1.0.0).** `set_screen("Plans")` asks `GET /api/openers/v1?...&s=tauri`, honours caps (1 per launch, 3 per 7 days, 7 quiet days; server caps win), the `delay` trigger, the control group (`held`) and "a waiting follow-up wins", posts `shown`/`tapped`/`dismissed` events and opens the chat seeded with `opener=<id>.<render>[&reply=<i>]`. **On by default**; `Builder::openers(false)` opts out (no request, timer or state).
- **API.** Rust: `Builder::{chat, unread, openers, openers_limits, token_store, on_unread, on_opener}`, `BusymateAi::{configure, unread, refresh_unread, open_conversation, set_screen, opener, tap_opener, dismiss_opener, reset}`. JS: `configure`, `unread`, `onUnread`, `refreshUnread`, `openConversation`, `setScreen`, `opener`, `onOpener`, `tapOpener`, `dismissOpener`, `reset`, events `busymate-ai://unread` and `busymate-ai://opener`.
- **Built-in launcher** `mountLauncher()` for your local frontend: button with count badge, follow-up bubble, opener bubbles with quick replies; Shadow DOM, light/dark, keyboard and live-region accessible, text-only rendering.
- **Permissions.** The default set gains the local calls (`allow-unread`, `allow-set-screen`, ...). `allow-events` is granted at runtime to the chat window's exact origins, like `allow-bridge` and `allow-microphone`.
- 57 Rust tests (schema, token, requests, caps, seeding, the full engine with a fake transport and token store) and 17 JS tests (injected glue, launcher). Docs: `docs/unread.md`, `docs/openers.md`. Example app: launcher, screen field, `refreshUnread()`.
- Linux note: the kernel keyring does not survive a reboot; pass `Builder::token_store(..)` for libsecret.

## 1.0.4

The default hosted chat address is now `https://busymate.ai/chat/w/<assistant>` (default guest chat `https://busymate.ai/chat/w/busyproxy?channel=desktop_sdk&locale=en`), the single chat path across busymate.ai. Existing `/support/<assistant>` addresses keep working: Busymate redirects them permanently and the SDK only checks the origin, so a stored URL needs no migration. The identity wire v2 (build 2.0.0) and the microphone adapter 1.0.0 are unchanged (serebano/busymate-ai-src#6080). Distribution 1.0.3 is skipped on this platform so every Busymate SDK shares one 1.0.4 release.

## 1.0.2

Release packaging: the microphone adapter source (`microphone.rs` sha256 `2f2156f4c59015490fbad03930d078574ceb24f2fad5e82b7553bde9fcc7f458`; adapter 1.0.0, wire 1) is attached to every GitHub release and listed in `SHA256SUMS`; docs link the release ([Download the adapter](docs/microphone.md#download-the-adapter)). `release-manifest.json` lists `adapterAssets` and `scripts/verify-release.py` checks them. No adapter or bridge code change (refs serebano/busymate-ai-src#2156).

## 1.0.1

Default guest chat now uses `channel=desktop_sdk`
(`https://busymate.ai/support/busyproxy?channel=desktop_sdk&locale=en`), the
hosted product's channel for third-party desktop SDK apps: top-level window,
normal chat layout with no Console title-bar inset, locale applied on the
first frame. `channel=embed` (1.0.0) needs an allow-listed parent frame and
fails as a top-level native window. busymate.ai no longer treats a Tauri
window as its own Console app (serebano/busymate-ai-src#1849). Docs link the
busymate.ai Tauri guide. Identity wire 2/build 2.0.0 and microphone adapter
1.0.0 are unchanged; `lib.rs` and the JS bindings change, so this is a new
version.

## 1.0.0

First independent Tauri v2 distribution: `tauri-plugin-busymate-ai` (Rust) and
`tauri-plugin-busymate-ai-api` (JavaScript bindings). Hosted chat in its own
webview window; identity bridge `busymate.bridge/2` (wire v2, build 2.0.0)
answered from the app's Rust side; microphone adapter (wire 1, adapter 1.0.0)
with tap-only OS permission on macOS (AVFoundation), Windows (privacy consent
switches) and Linux; WebView2/WKWebView/WebKitGTK media decisions through
Tauri's `on_permission_request`; runtime IPC capability scoped to the chat
window and its exact origins; navigation allowlist; renderer recovery with
`restored`. Requires Tauri 2.12+. Default guest chat uses `channel=embed`.
Hosted chat receives updates separately; your app release is needed to install
or upgrade native SDK code.
