# Unread follow-ups (unread 1.0.0)

When the assistant follows up while the chat window is closed, your app can show a **badge** on its own launcher and a **follow-up bubble**, and open the chat at that message. This is on by default (`Builder::unread(false)` opts out). Hosts can use the API with their own UI or mount the built-in launcher.

## How it works

1. The chat page (in the SDK's chat window) posts JSON strings to `window.BusymateEvents`, which the plugin injects at document creation, **on your allowed chat origins only**:
   - `support.chat.v1.unread {n, t, at}` - the count, the first sentence (at most 80 characters, links stripped) and the ISO time. Emitted on load, on every new message while the window is hidden, and with `n: 0` once seen.
   - `support.chat.v1.identity {v}` - an opaque **visitor token** that lets the SDK ask the server for the count later with no page loaded.
2. The plugin command `events` re-checks the sender (a registered chat window on an allowed origin) and the schema (string up to 16 KB, `n` 0 to 9999, `t` cut to 80, `v` 16 to 2048 characters of `A-Za-z0-9._~+/=:-`). Unknown types are dropped silently. An `identity` without `v` is the host-to-frame sign-in offer, not ours, and is dropped.
3. App to chat: when the person taps the launcher or bubble, the plugin evaluates `window.postMessage({type:"support.chat.v1.open"}, location.origin)` in the chat page, which scrolls to the newest message. If the chat window is closed it is opened first and the message is sent as soon as the page has spoken.

## Works with the chat closed

The visitor token is stored in the **OS secret store** (macOS Keychain, Windows Credential Manager with DPAPI, the Linux kernel keyring plus an owner-only file), service `ai.busymate.sdk.visitor`, account = assistant slug. It is never logged and never sent to a webview or to your frontend. `refresh_unread()` calls `POST <chat origin>/api/chat/unread` (`Content-Type: text/plain`, body `{"a":"<slug>","v":"<token>"}`, header `X-Busymate-SDK: tauri/<version>`, no cookies, no redirects, 8 s timeout). `204` = nothing unread; `200 {"n","t","at"}`; any other status or a network error keeps the last known count. It runs by itself when the plugin starts, when one of your windows gets focus (at most every 30 s) and after a chat window closes.

On Linux the kernel keyring lasts until reboot, so the plugin also keeps the token in `$XDG_DATA_HOME/ai.busymate.sdk.visitor/<assistant>.token` (default `~/.local/share`), mode 0600 in a 0700 folder, and reads it back after a restart; supply `Builder::token_store(...)` to use libsecret or your own vault.

`reset()` (call it on host sign-out) deletes the token, the count and every opener.

## Rust

```rust
tauri_plugin_busymate_ai::Builder::new()
    .chat(ChatOptions {
        url: "https://busymate.ai/chat/w/acme?channel=desktop_sdk&locale=en".into(),
        assistant: Some("acme".into()),
        origins: vec!["https://busymate.ai".into()],
        ..Default::default()
    })
    .on_unread(|app, unread| { /* unread.count, unread.preview, unread.at */ })
    .build()
```

`app.busymate_ai().unread()`, `.refresh_unread().await`, `.open_conversation()`, `.reset()`. The chat set with `.chat(..)` (or the first `open_chat(..)`, or `.configure(..)`) tells the SDK which assistant and which origin to ask.

## JavaScript (your local frontend)

```js
import { configure, unread, onUnread, refreshUnread, openConversation, mountLauncher } from 'tauri-plugin-busymate-ai-api'

await configure({ url: DEFAULT_CHAT_URL, assistant: 'acme', origins: ['https://busymate.ai'] })
await onUnread(({ count, preview, at }) => badge.textContent = count)
mountLauncher() // optional: button + count badge + follow-up bubble + opener bubbles
```

Events: `busymate-ai://unread` with `{count, preview, at}`. The built-in launcher uses Shadow DOM, follows `prefers-color-scheme`, shows `99+` above 99, renders text only (never markup), is keyboard operable (Escape closes a bubble) and announces new messages through a polite live region. Closing the teaser keeps the message unread.

## Security

- The chat page reaches only three commands, granted at runtime to that window and its exact https origins: `bridge`, `microphone` and `events`.
- Only exact https origins are heard: `https://<assistant>.busymate.ai` plus the origins you list.
- Frozen sources are unchanged: `bridge.rs` (identity wire v2, build 2.0.0), `microphone.rs` and `chat-init.js`. The channel is a separate script, `events-init.js`.
