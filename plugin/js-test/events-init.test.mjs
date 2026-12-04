// Runs the REAL injected follow-ups glue (plugin/src/events-init.js) in a VM with a fake Tauri IPC.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import vm from 'node:vm'

const source = readFileSync(new URL('../src/events-init.js', import.meta.url), 'utf8')
const tick = () => new Promise((resolve) => setTimeout(resolve, 0))

function run({ origin = 'https://busymate.ai', config, invoke = async () => null, internals = true, preset } = {}) {
  const calls = []
  const window = {
    location: { origin },
    __TAURI_INTERNALS__: internals ? { invoke: (cmd, args) => { calls.push({ cmd, args }); return invoke(cmd, args) } } : undefined,
  }
  if (preset) window.BusymateEvents = preset
  const cfg = config ?? { origins: ['https://busymate.ai', 'https://acme.busymate.ai'] }
  vm.runInNewContext(source.replace('__BUSYMATE_CONFIG__', JSON.stringify(cfg)), { window, JSON, Promise, Object, String })
  return { window, calls }
}

test('defines window.BusymateEvents on allowed origins only', () => {
  const { window } = run()
  assert.equal(typeof window.BusymateEvents.postMessage, 'function')
  assert.equal(typeof window.BusymateEvents.addEventListener, 'function')
  assert.ok(Object.isFrozen(window.BusymateEvents))
  assert.equal(run({ origin: 'https://evil.example' }).window.BusymateEvents, undefined)
  assert.equal(run({ internals: false }).window.BusymateEvents, undefined)
})

test('never replaces an object the page already has', () => {
  const preset = { postMessage() {} }
  assert.equal(run({ preset }).window.BusymateEvents, preset)
})

test('forwards one string to the plugin command `events`', async () => {
  const { window, calls } = run()
  const message = JSON.stringify({ type: 'support.chat.v1.unread', n: 1, t: 'Hi', at: null })
  window.BusymateEvents.postMessage(message)
  await tick(); await tick()
  assert.equal(JSON.stringify(calls), JSON.stringify([{ cmd: 'plugin:busymate-ai|events', args: { message } }]))
})

test('drops messages over 16 KB and swallows a refused call', async () => {
  const { window, calls } = run({ invoke: async () => { throw new Error('denied') } })
  window.BusymateEvents.postMessage('x'.repeat(16385))
  await tick()
  assert.equal(calls.length, 0)
  window.BusymateEvents.postMessage('{}')
  await tick(); await tick()
  assert.equal(calls.length, 1) // refused, no retry, no unhandled rejection
})

test('is not writable or replaceable by the page', () => {
  const { window } = run()
  assert.throws(() => { 'use strict'; window.BusymateEvents = {} }, TypeError)
})
