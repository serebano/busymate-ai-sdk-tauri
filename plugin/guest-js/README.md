# tauri-plugin-busymate-ai-api 1.1.1

JavaScript bindings for [`tauri-plugin-busymate-ai`](https://github.com/serebano/busymate-ai-sdk-tauri),
for your app's **own local frontend**. Install the release tarball (no npm registry
package is published):

```sh
npm install ./tauri-plugin-busymate-ai-api-1.1.1.tgz @tauri-apps/api
```

```js
import { openChat, closeChat, accountChanged, onChatEvent, DEFAULT_CHAT_URL } from 'tauri-plugin-busymate-ai-api'

await onChatEvent((event) => console.log(event.kind, event.detail))
const label = await openChat({ url: DEFAULT_CHAT_URL, assistant: 'busyproxy', origins: ['https://busymate.ai'] })
```

Follow-ups and openers (on by default):

```js
import { configure, mountLauncher, setScreen, onUnread } from 'tauri-plugin-busymate-ai-api'

await configure({ url: DEFAULT_CHAT_URL, assistant: 'acme', origins: ['https://busymate.ai'] })
mountLauncher()          // button + badge + teaser + opener bubbles
await setScreen('Plans') // ask for an opener for this screen
await onUnread((u) => console.log(u.count, u.preview))
```

Grant `busymate-ai:default` to your local window's capability. The identity
`account`/`mint` callbacks are Rust-only, on the plugin builder. See the
repository README and `docs/`.
