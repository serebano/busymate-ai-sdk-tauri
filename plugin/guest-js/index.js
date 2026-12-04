// Busymate AI SDK for Tauri — JavaScript bindings for YOUR app's local frontend.
// The hosted chat window never loads this file: it talks to the plugin through
// the glue the plugin injects (identity wire v2, microphone adapter 1.0.0).
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

/** Default guest chat. `channel=desktop_sdk` is the hosted product's channel for third-party desktop SDK apps. */
export const DEFAULT_CHAT_URL = 'https://busymate.ai/chat/w/busyproxy?channel=desktop_sdk&locale=en'
/** The event the plugin emits to your frontend. */
export const CHAT_EVENT = 'busymate-ai://chat'
export const SDK_VERSION = '1.1.2'
export const IDENTITY_BUILD = '2.0.0'
export const MICROPHONE_ADAPTER = '1.0.0'
/** The unread count event (payload: `{count, preview, at}`). */
export const UNREAD_EVENT = 'busymate-ai://unread'
/** The opener event (payload: the opener, or `null` when it goes away). */
export const OPENER_EVENT = 'busymate-ai://opener'
export { badgeText, createLauncher, showsBubbles } from './launcher.js'
import { createLauncher } from './launcher.js'

/**
 * Open the hosted chat in its own window. Resolves to the window label.
 * Identity callbacks (`account`, `mint`) are configured in Rust on the plugin builder.
 * @param {import('./index').ChatOptions} options
 * @returns {Promise<string>}
 */
export function openChat(options) {
  return invoke('plugin:busymate-ai|open_chat', { options })
}

/** Close one chat window, or every chat window when `label` is omitted. */
export function closeChat(label) {
  return invoke('plugin:busymate-ai|close_chat', { label: label ?? null })
}

/** Tell open chats the signed-in account changed (sign-in, sign-out, switch). */
export function accountChanged() {
  return invoke('plugin:busymate-ai|account_changed')
}

/**
 * Observe host-side chat events (no tokens, nonces, account ids or audio).
 * @param {(event: import('./index').ChatEvent) => void} handler
 * @returns {Promise<() => void>} unlisten
 */
export function onChatEvent(handler) {
  return listen(CHAT_EVENT, (event) => handler(event.payload))
}

/**
 * The chat URL with its `locale` query parameter set, other parameters preserved.
 * @param {string} url
 * @param {string} locale
 */
export function withLocale(url, locale) {
  const parsed = new URL(url)
  if (locale) parsed.searchParams.set('locale', locale)
  else parsed.searchParams.delete('locale')
  return parsed.toString()
}

// ── follow-ups (unread 1.0.0) ────────────────────────────────────────────────

/**
 * Set the chat the badge and the openers belong to, without opening it. Needs `assistant`.
 * @param {import('./index').ChatOptions} options
 */
export function configure(options) {
  return invoke('plugin:busymate-ai|configure', { options })
}

/** The unread follow-ups waiting in the chat: `{count, preview, at}`. */
export function unread() {
  return invoke('plugin:busymate-ai|unread')
}

/** Ask the server for the count now. It also runs on start, on window focus and after the chat closes. */
export function refreshUnread() {
  return invoke('plugin:busymate-ai|refresh_unread')
}

/** Observe the unread count. Resolves to an unlisten function. */
export function onUnread(handler) {
  return listen(UNREAD_EVENT, (event) => handler(event.payload))
}

/** Show the conversation at the newest message (opens the chat when it is closed). Resolves to the window label. */
export function openConversation() {
  return invoke('plugin:busymate-ai|open_conversation')
}

// ── openers (openers 1.0.0) ──────────────────────────────────────────────────

/** The person is on this screen of your app, e.g. `setScreen('Plans')`. */
export function setScreen(screen) {
  return invoke('plugin:busymate-ai|set_screen', { screen })
}

/** The opener showing right now, or `null`. */
export function opener() {
  return invoke('plugin:busymate-ai|opener')
}

/** Observe the opener to show (`null` = it went away). Resolves to an unlisten function. */
export function onOpener(handler) {
  return listen(OPENER_EVENT, (event) => handler(event.payload))
}

/** Tap on the bubble (`null`) or on quick reply `index`: opens the chat with the opener already in the thread. */
export function tapOpener(index) {
  return invoke('plugin:busymate-ai|tap_opener', { reply: index ?? null })
}

/** The person closed the opener. */
export function dismissOpener() {
  return invoke('plugin:busymate-ai|dismiss_opener')
}

/** Host sign-out: forget the visitor token, the count and every opener. */
export function reset() {
  return invoke('plugin:busymate-ai|reset')
}

/**
 * Mount the built-in launcher (button + badge + teaser + opener bubbles) in your window.
 * @param {{ position?: 'bottom-right'|'bottom-left', accent?: string, labels?: object, parent?: Element }} [options]
 * @returns {{ element: Element, destroy(): void }}
 */
export function mountLauncher(options) {
  return createLauncher({ unread, onUnread, opener, onOpener, openConversation, tapOpener, dismissOpener }, options)
}
