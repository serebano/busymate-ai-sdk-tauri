// The built-in launcher against a tiny fake DOM (no browser, no Tauri).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { badgeText, createLauncher, showsBubbles } from '../guest-js/launcher.js'

class El {
  constructor(tag) { this.tag = tag; this.children = []; this.attrs = {}; this.listeners = {}; this.hidden = false; this.className = ''; this.textContent = ''; this.innerHTML = ''; this.style = { setProperty: (k, v) => { this.attrs['style:' + k] = v } }; this.parent = null }
  append(...kids) { kids.forEach((k) => { k.parent = this; this.children.push(k) }) }
  appendChild(k) { this.append(k); return k }
  replaceChildren() { this.children = [] }
  setAttribute(k, v) { this.attrs[k] = v }
  attachShadow() { this.shadow = new El('#shadow'); this.shadow.adoptedStyleSheets = []; return this.shadow }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn) }
  click() { (this.listeners.click ?? []).forEach((fn) => fn({ stopPropagation() {} })) }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this) }
  all(pred, out = []) { this.children.forEach((c) => { if (pred(c)) out.push(c); c.all(pred, out) }); return out }
}
const doc = () => ({ createElement: (t) => new El(t), body: new El('body') })
const tick = () => new Promise((r) => setTimeout(r, 0))

function api(over = {}) {
  const calls = []
  const handlers = {}
  return {
    calls, handlers,
    unread: async () => ({ count: 0, preview: '', at: null }),
    opener: async () => null,
    onUnread: async (h) => { handlers.unread = h; return () => { handlers.unread = null } },
    onOpener: async (h) => { handlers.opener = h; return () => { handlers.opener = null } },
    openConversation: async () => calls.push(['open']),
    tapOpener: async (i) => calls.push(['tap', i]),
    dismissOpener: async () => calls.push(['dismiss']),
    ...over,
  }
}

const classes = (root, name) => root.all((c) => c.className === name)

test('badge text caps at 99+', () => {
  assert.equal(badgeText(0), '0')
  assert.equal(badgeText(99), '99')
  assert.equal(badgeText(100), '99+')
  assert.equal(badgeText('x'), '0')
})

test('shows the count badge and the teaser; the teaser opens the conversation', async () => {
  const d = doc(); const a = api({ unread: async () => ({ count: 2, preview: 'We have an answer', at: null }) })
  const l = createLauncher(a, { document: d })
  await tick(); await tick()
  const box = l.element.shadow
  const badge = classes(box, 'badge')[0]
  assert.equal(badge.textContent, '2'); assert.equal(badge.hidden, false)
  const fab = classes(box, 'fab')[0]
  assert.equal(fab.attrs['aria-label'], 'Chat with us, 2 unread messages')
  const bubble = classes(box, 'bubble')[0]
  assert.equal(bubble.textContent, 'We have an answer')
  bubble.click(); fab.click()
  assert.deepEqual(a.calls, [['open'], ['open']])
})

test('the preview is rendered as text, never markup', async () => {
  const d = doc(); const a = api({ unread: async () => ({ count: 1, preview: '<img src=x onerror=alert(1)>', at: null }) })
  const l = createLauncher(a, { document: d }); await tick(); await tick()
  const b = classes(l.element.shadow, 'bubble')[0]
  assert.equal(b.textContent, '<img src=x onerror=alert(1)>'); assert.equal(b.innerHTML, '')
})

test('opener bubbles with quick replies; tap, reply and close report to the SDK', async () => {
  const d = doc(); const a = api()
  const l = createLauncher(a, { document: d }); await tick(); await tick()
  a.handlers.opener({ messages: ['Hi!', 'Need help?'], quickReplies: ['Pricing', 'Human'] })
  const box = l.element.shadow
  const bubbles = classes(box, 'bubble'); assert.equal(bubbles.length, 2)
  assert.equal(classes(box, 'badge')[0].textContent, '2')
  const replies = classes(box, 'reply'); assert.equal(replies.length, 2)
  replies[1].click(); bubbles[0].click(); classes(box, 'x')[0].click()
  assert.deepEqual(a.calls, [['tap', 1], ['tap', null], ['dismiss']])
  a.handlers.opener(null)
  assert.equal(classes(box, 'bubble').length, 0)
  assert.equal(classes(box, 'badge')[0].hidden, true)
})

test('a waiting follow-up wins over the opener; closing the teaser leaves the badge', async () => {
  const d = doc(); const a = api()
  const l = createLauncher(a, { document: d }); await tick(); await tick()
  a.handlers.opener({ messages: ['Hi!'], quickReplies: [] })
  a.handlers.unread({ count: 1, preview: 'Follow-up', at: null })
  const box = l.element.shadow
  assert.deepEqual(classes(box, 'bubble').map((b) => b.textContent), ['Follow-up'])
  classes(box, 'x')[0].click()
  assert.equal(classes(box, 'bubble').length, 0)
  assert.equal(classes(box, 'badge')[0].textContent, '1')
  a.handlers.unread({ count: 2, preview: 'Another', at: null }) // a newer message shows the teaser again
  assert.equal(classes(box, 'bubble').length, 1)
})

test('destroy removes the element and unsubscribes', async () => {
  const d = doc(); const a = api()
  const l = createLauncher(a, { document: d }); await tick(); await tick()
  assert.equal(d.body.children.length, 1)
  l.destroy()
  assert.equal(d.body.children.length, 0); assert.equal(a.handlers.unread, null); assert.equal(a.handlers.opener, null)
})

test('badge-only opener in a window under 480 px shows the badge only, and re-checks on resize', async () => {
  const d = doc(); const a = api()
  const listeners = []
  const view = { innerWidth: 400, addEventListener: (t, fn) => { if (t === 'resize') listeners.push(fn) }, removeEventListener: (t, fn) => { const i = listeners.indexOf(fn); if (i >= 0) listeners.splice(i, 1) } }
  const l = createLauncher(a, { document: d, view }); await tick(); await tick()
  a.handlers.opener({ messages: ['Hi!', 'Need help?'], quickReplies: ['Pricing'], smallScreenBadgeOnly: true })
  const box = l.element.shadow
  assert.equal(classes(box, 'bubble').length, 0); assert.equal(classes(box, 'reply').length, 0)
  assert.equal(classes(box, 'badge')[0].textContent, '2'); assert.equal(classes(box, 'badge')[0].hidden, false)
  view.innerWidth = 480; listeners.forEach((fn) => fn())
  assert.equal(classes(box, 'bubble').length, 2); assert.equal(classes(box, 'reply').length, 1)
  view.innerWidth = 479; listeners.forEach((fn) => fn())
  assert.equal(classes(box, 'bubble').length, 0)
  l.destroy(); assert.equal(listeners.length, 0)
})

test('showsBubbles: only badge-only openers hide, and only under 480 px', () => {
  assert.equal(showsBubbles({ smallScreenBadgeOnly: true }, 479), false)
  assert.equal(showsBubbles({ smallScreenBadgeOnly: true }, 480), true)
  assert.equal(showsBubbles({ smallScreenBadgeOnly: true }, undefined), true)
  assert.equal(showsBubbles({ smallScreenBadgeOnly: false }, 100), true)
  assert.equal(showsBubbles(null, 100), true)
})

test('styles itself with a constructable stylesheet when it can (a strict style-src CSP blocks an inline <style>), else a <style> element', async () => {
  const d = doc()
  class Sheet { replaceSync(css) { this.css = css } }
  d.defaultView = { CSSStyleSheet: Sheet, innerWidth: 800, addEventListener() {}, removeEventListener() {} }
  const modern = createLauncher(api(), { document: d })
  assert.equal(modern.element.shadow.adoptedStyleSheets.length, 1)
  assert.match(modern.element.shadow.adoptedStyleSheets[0].css, /\.fab/)
  assert.equal(modern.element.shadow.all((c) => c.tag === 'style').length, 0)
  const old = createLauncher(api(), { document: doc() })
  assert.equal(old.element.shadow.all((c) => c.tag === 'style').length, 1)
})
