// Busymate AI SDK for Tauri — follow-ups channel glue (unread 1.0.0).
// Injected by tauri-plugin-busymate-ai into the MAIN FRAME of the chat window
// only, on allowed chat origins only, before the chat's own scripts run.
//
// The hosted chat posts `support.chat.v1.unread {n, t, at}` and
// `support.chat.v1.identity {v}` as JSON STRINGS to `window.BusymateEvents`
// (`window.BusymateEvents ?? window.BusymateBridge`, never both). The plugin
// command `events` re-checks the sender's origin and the schema in Rust.
// App -> chat: the plugin evaluates
//   window.postMessage({type:"support.chat.v1.open"}, location.origin)
// in this page; nothing here needs to listen for it.
//
// This is a separate script from chat-init.js: the frozen identity glue is
// byte-for-byte unchanged.
;(function (config) {
  'use strict'
  var internals = window.__TAURI_INTERNALS__
  if (!internals || typeof internals.invoke !== 'function') return
  if (config.origins.indexOf(window.location.origin) < 0) return
  if (Object.prototype.hasOwnProperty.call(window, 'BusymateEvents')) return
  var invoke = internals.invoke
  var listeners = []
  var events = Object.freeze({
    postMessage: function (value) {
      var text = String(value)
      // The schema caps a message at 16 KB; never forward more.
      if (text.length > 16384) return
      Promise.resolve()
        .then(function () { return invoke('plugin:busymate-ai|events', { message: text }) })
        .then(function () {}, function () { /* a refused message is dropped, never retried */ })
    },
    addEventListener: function (type, listener) {
      if (type === 'message' && typeof listener === 'function' && listeners.indexOf(listener) < 0) listeners.push(listener)
    },
    removeEventListener: function (type, listener) {
      var index = listeners.indexOf(listener)
      if (index >= 0) listeners.splice(index, 1)
    }
  })
  Object.defineProperty(window, 'BusymateEvents', { value: events, configurable: false, enumerable: false, writable: false })
})(__BUSYMATE_CONFIG__)
