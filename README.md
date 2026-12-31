# Busymate AI SDK for Tauri — 1.1.3

## What it is for

This repository is for developers of **desktop apps built with Tauri v2**. With it, your app shows your Busymate AI assistant's chat inside its own window. People ask in your app; the assistant answers from what you gave it about your business, and your team can take over the conversation. If your users sign in to your app, the chat can know who they are.

You need a Busymate AI workspace. [Try it with your website address](https://busymate.ai/try?utm_source=github&utm_medium=readme&utm_campaign=busymate-ai-sdk-tauri), without signing up.

## What is in it

Official independent Tauri v2 plugin for Busymate AI hosted chat:
`tauri-plugin-busymate-ai` (Rust crate) plus `tauri-plugin-busymate-ai-api`
(JavaScript bindings for your app's own frontend). Install once in your app;
hosted chat receives web updates independently.

The plugin opens the hosted chat in its own webview window, answers the
identity bridge (`busymate.bridge/2`, wire v2, immutable build 2.0.0) from your
app's **Rust** side, and adds the microphone adapter (wire 1, adapter 1.0.0)
that asks the OS only when the user taps the chat's microphone or voice control.

## Install

Requires Tauri **2.12** or later (the app-level `on_permission_request` hook)
and Rust 1.77.2+. Nothing is published to crates.io or npm; use the tagged
source or the release files.

```toml
# src-tauri/Cargo.toml
[dependencies]
tauri-plugin-busymate-ai = { git = "https://github.com/serebano/busymate-ai-sdk-tauri", tag = "1.1.3" }
```

Or download `tauri-plugin-busymate-ai-1.1.3.crate` from the
[1.1.3 release](https://github.com/serebano/busymate-ai-sdk-tauri/releases/tag/1.1.3),
extract it (`tar xzf …crate`) and depend on it with `path = "…"`.

JavaScript bindings (optional, for opening the chat from your frontend):

```sh
npm install ./tauri-plugin-busymate-ai-api-1.1.3.tgz @tauri-apps/api
```

## Integrate

```rust
use tauri_plugin_busymate_ai::{BusymateAiExt, ChatOptions, MintError, MintToken};

fn main() {
    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_busymate_ai::Builder::new()
                // Your signed-in account id, or None. Only SHA-256(appId:id) reaches the chat.
                .account(|_app| my_session::current_user_id())
                // A fresh single-use assertion from YOUR authenticated backend, every call.
                .mint(|_app, request| async move {
                    my_backend::mint_busymate(&request.nonce, request.aud.as_deref(),
                        &request.assistant, &request.origin)
                        .await
                        .map_err(|e| MintError::Failed(e.to_string()))
                })
                .on_close(|app, label| { let _ = app.busymate_ai().close_chat(Some(label)); })
                .build(),
        )
        // REQUIRED for the microphone: the webview's own media decision.
        .on_permission_request(tauri_plugin_busymate_ai::permission_handler);

    // macOS: let the SDK recover the chat after WebKit's content process dies.
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        tauri_plugin_busymate_ai::web_content_process_terminated(webview)
    });

    builder
        .setup(|app| {
            app.busymate_ai().open_chat(ChatOptions {
                url: "https://acme.busymate.ai/".into(), // your tenant's actual chat URL
                assistant: Some("acme".into()),
                origins: vec![],                        // extra exact https origins, if any
                ..Default::default()
            })?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
```

Add `"busymate-ai:default"` to your **local** window's capability if your
frontend calls `openChat` / `closeChat` / `accountChanged`. Do not add
`allow-bridge` or `allow-microphone` to any capability: the plugin grants those
two commands at runtime, only to the chat window and only for its exact https
origins. On macOS add `NSMicrophoneUsageDescription` to `src-tauri/Info.plist`
(see [microphone integration](docs/microphone.md)).

1. Read [identity and authentication](docs/identity.md).
2. Configure the [complete SDK reference](docs/configuration.md).
3. Follow [microphone and voice integration](docs/microphone.md), including the per-OS notes.
4. Validate on real Windows, macOS and Linux machines with the acceptance checklist; no OS prompt should occur merely on opening chat.


## Follow-ups and openers (1.1.0)

Both are **on by default** and work with your own UI or the built-in launcher.

- **Follow-ups**: an unread badge and a follow-up bubble, from a channel between the chat window and your app, with the visitor token in the OS secret store so it works with the chat closed. `.chat(ChatOptions { .. })` on the builder, then `mountLauncher()` or `onUnread(..)` in your frontend. [docs/unread.md](docs/unread.md)
- **Openers**: the assistant speaks first on a screen: `setScreen('Plans')`. Caps, events and a seeded chat included; `.openers(false)` opts out. [docs/openers.md](docs/openers.md)

## Run the example app

`example-app/` is a real Tauri app that consumes this plugin and its JS bindings
from the repository. It has a settings view (chat URL, locale, assistant,
exact origins, guest vs identified with your mint endpoint, identity bridge
on/off, microphone on/off, close handling) and a callbacks log. See the
[example guide](example-app/README.md).

```sh
cd example-app
npm ci
npm run tauri dev          # or: npm run build && cargo run -p busymate-ai-tauri-example
```

The default guest chat is
`https://busymate.ai/chat/w/busyproxy?channel=desktop_sdk&locale=en`.
`desktop_sdk` is the hosted product's channel for third-party desktop apps on
the official SDKs: the chat is the window's top-level page with the normal
chat layout (no Console title-bar inset), and `locale` applies from the first
frame. Do not use `embed` in a native window (it needs an allow-listed parent
frame and refuses to start top-level) or `desktop` (Busymate's own Console
app). Integration guide: [busymate.ai/docs/guides/tauri-sdk](https://busymate.ai/docs/guides/tauri-sdk?utm_source=github&utm_medium=readme&utm_campaign=busymate-ai-sdk-tauri).

## Download the adapter

`microphone.rs` (microphone adapter 1.0.0, wire 1) ships in this SDK and is attached to every GitHub release, with `SHA256SUMS`:

- Latest release: https://github.com/serebano/busymate-ai-sdk-tauri/releases/latest/download/microphone.rs
- Pinned, SDK 1.1.3: https://github.com/serebano/busymate-ai-sdk-tauri/releases/download/1.1.3/microphone.rs
- Checksums: https://github.com/serebano/busymate-ai-sdk-tauri/releases/download/1.1.3/SHA256SUMS (`shasum -a 256 -c SHA256SUMS --ignore-missing`)

The SDK installs the adapter itself; the standalone file is for audit and vendoring.

This repository and its releases are the only source of the adapter. busymate.ai no longer publishes adapter copies; its legacy `https://busymate.ai/sdk/microphone/1.0.0/` files stay frozen for existing integrations.

## Release process

Every release attaches each `adapterAssets` file from [release-manifest.json](release-manifest.json) under its basename, plus `SHA256SUMS` covering every asset. `python3 scripts/verify-release.py` checks that each adapter asset is pinned in `files` with a matching sha256.

## Versions and ownership

Platform distribution 1.1.0 is distinct from identity wire 2/build 2.0.0 and
microphone wire 1/adapter 1.0.0. The [release manifest](release-manifest.json)
pins the wire-relevant sources and the verbatim [v2 wire contract](CONTRACT-v2.md);
`python3 scripts/verify-release.py` checks them. This repository is canonical
for the Tauri SDK. Frozen web/shared contracts remain owned by the hosted
product; busymate.ai publishes the human integration guides.

`sdk-check` builds, lints and unit-tests the plugin and builds and tests the
example app on our own Linux and macOS runners, and type-checks both for Windows
with clippy for `x86_64-pc-windows-gnu` from Linux (there is no Windows runner,
so nothing is executed on Windows). It does not certify OS
permission dialogs, the hosted chat's live behavior inside a Tauri window, app
store or notarized distribution, or your backend integration. See
[changelog](CHANGELOG.md).

## Part of Busymate AI

[Busymate AI](https://busymate.ai?utm_source=github&utm_medium=readme&utm_campaign=busymate-ai-sdk-tauri) gives a business its own AI assistant. It answers customers on the website, in messaging apps, by email and inside the business's own apps, and hands over to a person when one is needed. The product itself is closed source; these are its public repositories:

- **Start here:** [busymate-ai](https://github.com/serebano/busymate-ai), with what the product is, issues and discussions
- **SDKs:** [Web](https://github.com/serebano/busymate-ai-sdk-web) · [iOS](https://github.com/serebano/busymate-ai-sdk-ios) · [Android](https://github.com/serebano/busymate-ai-sdk-android) · [macOS](https://github.com/serebano/busymate-ai-sdk-macos) · [Windows](https://github.com/serebano/busymate-ai-sdk-windows) · [Linux](https://github.com/serebano/busymate-ai-sdk-linux) · [Electron](https://github.com/serebano/busymate-ai-sdk-electron) · **Tauri** (this one) · [Verify](https://github.com/serebano/busymate-ai-sdk-verify)
- **Plugins for AI apps:** [Claude](https://github.com/serebano/busymate-ai-plugin-anthropic) · [ChatGPT and Codex](https://github.com/serebano/busymate-ai-plugin-openai)
- **Integrations and apps:** [Shopify app](https://github.com/serebano/busymate-ai-connector-shopify) · [Desktop app downloads](https://github.com/serebano/busymate-ai-desktop)

[Documentation](https://busymate.ai/docs?utm_source=github&utm_medium=readme&utm_campaign=busymate-ai-sdk-tauri) · [SDK overview](https://busymate.ai/docs/guides/sdks?utm_source=github&utm_medium=readme&utm_campaign=busymate-ai-sdk-tauri) · [Report a problem](https://github.com/serebano/busymate-ai/issues/new/choose)

## License

[MIT](LICENSE)
