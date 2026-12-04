// Busymate AI SDK for Tauri — the optional launcher for YOUR app's local frontend.
// A round chat button with a count badge, the follow-up teaser bubble and the
// opener bubbles with quick replies. Shadow DOM (your CSS cannot leak in or out),
// light/dark through prefers-color-scheme, keyboard and screen-reader friendly.
// It has no imports: `createLauncher(api, options)` takes the SDK calls, so it is
// unit-tested without Tauri. Hosts that want their own UI use the API instead.

export const DEFAULT_LABELS = Object.freeze({
  open: 'Chat with us',
  openWithUnread: (n) => (n === 1 ? 'Chat with us, 1 unread message' : `Chat with us, ${n} unread messages`),
  dismiss: 'Close',
  teaser: 'New message',
})

/** The count as a badge shows it: "99+" above 99. */
export function badgeText(count) {
  const n = Math.max(0, Math.floor(Number(count) || 0))
  return n > 99 ? '99+' : String(n)
}

/** A window narrower than this many CSS px is a small screen (the web embed's breakpoint). */
const SMALL_WINDOW_WIDTH = 480

/** True unless the Console asked for badge-only on small screens and the window is narrower than 480 px (width unknown: true). */
export function showsBubbles(opener, width) {
  if (!opener || !opener.smallScreenBadgeOnly) return true
  return typeof width !== 'number' || !Number.isFinite(width) || width >= SMALL_WINDOW_WIDTH
}

// One elevation for everything that floats over the app (bubbles, quick replies, the launcher): a hairline edge
// (--line), a tight contact shadow and a soft ambient one (--shadow), so a bubble reads on a white, grey, photo or dark
// window. The website widget's values (13% black); in dark mode the edge turns light and the shadows deepen.
const CSS = `
:host{all:initial}
.root{position:fixed;z-index:2147483000;display:flex;flex-direction:column;gap:10px;font:14px/1.4 system-ui,-apple-system,"Segoe UI",sans-serif;color:var(--fg);--accent:#4f46e5;--on-accent:#fff;--bg:#fff;--fg:#1d1d1f;--line:#0002;--shadow:0 1px 2px #0002,0 6px 20px #0002}
.root.br{right:20px;bottom:20px;align-items:flex-end}.root.bl{left:20px;bottom:20px;align-items:flex-start}
@media (prefers-color-scheme:dark){.root{--bg:#2a2a2e;--fg:#f2f2f4;--line:#fff3;--shadow:0 1px 2px #0007,0 6px 20px #0007}}
.stack{display:flex;flex-direction:column;gap:6px;max-width:300px}.root.br .stack{align-items:flex-end}
.bubble{position:relative;background:var(--bg);color:var(--fg);border:1px solid var(--line);border-radius:16px;box-shadow:var(--shadow);padding:10px 34px 10px 14px;text-align:left;cursor:pointer;font:inherit;max-width:100%;overflow-wrap:anywhere}
.bubble:focus-visible,.fab:focus-visible,.reply:focus-visible,.x:focus-visible{outline:3px solid var(--accent);outline-offset:2px}
.x{position:absolute;top:4px;right:4px;width:28px;height:28px;border:0;border-radius:14px;background:transparent;color:var(--fg);opacity:.6;cursor:pointer;font-size:16px;line-height:1}
.x:hover{opacity:1;background:var(--line)}
.wrap{position:relative}
.replies{display:flex;flex-wrap:wrap;gap:6px;justify-content:flex-end}
.reply{min-height:36px;padding:6px 14px;border-radius:18px;border:1px solid var(--accent);background:var(--bg);color:var(--accent);box-shadow:var(--shadow);font:inherit;cursor:pointer}
.reply:hover{background:var(--accent);color:var(--on-accent)}
.fab{position:relative;width:56px;height:56px;border-radius:28px;border:0;background:var(--accent);color:var(--on-accent);box-shadow:var(--shadow);cursor:pointer;display:grid;place-items:center}
.fab svg{width:26px;height:26px;fill:currentColor}
.badge{position:absolute;top:-4px;right:-4px;min-width:22px;height:22px;padding:0 6px;border-radius:11px;background:#d92d20;color:#fff;font:600 12px/22px system-ui,sans-serif;text-align:center;box-sizing:border-box;border:2px solid var(--bg)}
[hidden]{display:none!important}
@media (prefers-reduced-motion:no-preference){.bubble{animation:in .18s ease-out}@keyframes in{from{opacity:0;transform:translateY(6px)}}}
`

/**
 * @param {object} api  `{ unread, onUnread, opener, onOpener, openConversation, tapOpener, dismissOpener }`
 * @param {{ document?: Document, position?: 'bottom-right'|'bottom-left', accent?: string, labels?: object, parent?: Element }} [options]
 */
export function createLauncher(api, options = {}) {
  const doc = options.document ?? globalThis.document
  const labels = { ...DEFAULT_LABELS, ...(options.labels ?? {}) }
  const host = doc.createElement('div')
  host.setAttribute('data-busymate-launcher', '')
  const root = host.attachShadow ? host.attachShadow({ mode: 'open' }) : host
  // A constructable stylesheet is not an inline <style>, so a strict `style-src 'self'` CSP (the Tauri default and
  // this SDK's example) does not block it; the <style> element is the fallback for older webviews.
  let sheet = null
  try {
    const Sheet = (doc.defaultView ?? globalThis).CSSStyleSheet
    if (typeof Sheet === 'function' && 'adoptedStyleSheets' in root) {
      sheet = new Sheet()
      sheet.replaceSync(CSS)
      root.adoptedStyleSheets = [sheet]
    }
  } catch {
    sheet = null
  }
  const box = doc.createElement('div')
  box.className = 'root ' + (options.position === 'bottom-left' ? 'bl' : 'br')
  if (options.accent && /^#[0-9a-fA-F]{3,8}$/.test(options.accent)) box.style.setProperty('--accent', options.accent)
  const stack = doc.createElement('div')
  stack.className = 'stack'
  stack.setAttribute('role', 'status')
  stack.setAttribute('aria-live', 'polite')
  const fab = doc.createElement('button')
  fab.className = 'fab'
  fab.type = 'button'
  fab.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 4h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9l-5 4v-4H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"/></svg>'
  const badge = doc.createElement('span')
  badge.className = 'badge'
  badge.setAttribute('aria-hidden', 'true')
  fab.appendChild(badge)
  box.append(stack, fab)
  if (sheet) root.append(box)
  else {
    const style = doc.createElement('style')
    style.textContent = CSS
    root.append(style, box)
  }

  let unread = { count: 0, preview: '', at: null }
  let opener = null
  let teaserClosed = false
  const unsubscribe = []
  // The window's width decides whether a badge-only opener shows its bubbles; it is re-checked on every resize.
  const view = options.view ?? doc.defaultView ?? globalThis.window
  const bubblesAllowed = () => showsBubbles(opener, view ? view.innerWidth : null)

  function bubble(text, onTap, onClose) {
    const wrap = doc.createElement('div')
    wrap.className = 'wrap'
    const b = doc.createElement('button')
    b.className = 'bubble'
    b.type = 'button'
    b.textContent = text // text, never markup: the preview and the messages are untrusted
    b.addEventListener('click', onTap)
    wrap.appendChild(b)
    if (onClose) {
      const x = doc.createElement('button')
      x.className = 'x'
      x.type = 'button'
      x.textContent = '×'
      x.setAttribute('aria-label', labels.dismiss)
      x.addEventListener('click', (event) => { event.stopPropagation(); onClose() })
      wrap.appendChild(x)
    }
    return wrap
  }

  function render() {
    stack.replaceChildren()
    const n = unread.count
    badge.hidden = n <= 0 && !(opener && opener.messages.length)
    const shown = n > 0 ? n : opener ? opener.messages.length : 0
    badge.textContent = badgeText(shown)
    fab.setAttribute('aria-label', n > 0 ? labels.openWithUnread(n) : labels.open)
    if (n > 0) {
      // A waiting follow-up wins over an opener.
      if (!teaserClosed && unread.preview) {
        stack.appendChild(bubble(unread.preview, () => api.openConversation(), () => { teaserClosed = true; render() }))
      }
    } else if (opener && bubblesAllowed()) {
      opener.messages.forEach((message, index) => {
        stack.appendChild(bubble(message, () => api.tapOpener(null), index === 0 ? () => api.dismissOpener() : null))
      })
      if (opener.quickReplies.length) {
        const row = doc.createElement('div')
        row.className = 'replies'
        opener.quickReplies.forEach((text, index) => {
          const r = doc.createElement('button')
          r.className = 'reply'
          r.type = 'button'
          r.textContent = text
          r.addEventListener('click', () => api.tapOpener(index))
          row.appendChild(r)
        })
        stack.appendChild(row)
      }
    }
  }

  function onKey(event) {
    if (event.key !== 'Escape') return
    if (opener && bubblesAllowed()) api.dismissOpener()
    else if (unread.count > 0 && !teaserClosed) { teaserClosed = true; render() }
  }

  fab.addEventListener('click', () => api.openConversation())
  box.addEventListener('keydown', onKey)
  const onResize = () => render()
  if (view && typeof view.addEventListener === 'function') view.addEventListener('resize', onResize)
  render()
  ;(options.parent ?? doc.body).appendChild(host)

  Promise.resolve(api.unread()).then((value) => { if (value) { unread = value; render() } }, () => {})
  Promise.resolve(api.opener()).then((value) => { opener = value ?? null; render() }, () => {})
  Promise.resolve(api.onUnread((value) => {
    if (value.count > unread.count) teaserClosed = false
    unread = value
    render()
  })).then((off) => { if (typeof off === 'function') unsubscribe.push(off) })
  Promise.resolve(api.onOpener((value) => { opener = value ?? null; render() })).then((off) => { if (typeof off === 'function') unsubscribe.push(off) })

  return {
    element: host,
    destroy() {
      unsubscribe.splice(0).forEach((off) => off())
      if (view && typeof view.removeEventListener === 'function') view.removeEventListener('resize', onResize)
      host.remove()
    },
  }
}
