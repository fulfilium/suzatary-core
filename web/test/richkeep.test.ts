// richkeep over the Rust's fold vector: what the box rendered is kept, and only a confirmed row reads it back.

import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import d from "../src/wire/decoder"
import wire from "../src/wire/generated/payload"
import type { FieldDrawing, Entry, Rich } from "../src/wire/generated/wire"
import richkeep from "../src/app/richkeep"
import { device } from "./blockdevice"
import { fakeIndexedDB } from "./fakeidb"

const decoded = d.json(wire.FoldPayload)(readFileSync("app/api/tests/web/fold.json", "utf8"))
if (decoded.type !== "Val") throw new Error("fold.json does not decode")
const entries = decoded.v.entries

// A fresh device, and how many blocks it keeps.
const memory = () => {
  fakeIndexedDB()
  const { store } = device()
  return Object.assign(store, { kept: async () => (await store.usage()).count })
}

const each = (r: Rich, f: (d: FieldDrawing) => FieldDrawing): Rich =>
  ({ body: f(r.body), detail: f(r.detail), rationale: f(r.rationale), waiting_on: f(r.waiting_on) })

const unrendered = (es: readonly Entry[]): Entry[] =>
  es.map(e => (e.authored === null ? e : { ...e, authored: { ...e.authored, rich: each(e.authored.rich, d => d.kind === "drawn" ? { kind: "awaited", name: d.name } : d) } }))

test("a fold the box rendered, kept and read back into the same fold unrendered, is the fold again", async () => {
  const store = memory()
  const fx = { store }
  await richkeep.keep(entries, fx)
  assert.equal(await store.kept(), new Set(richkeep.given(entries).map(g => g.k)).size)
  assert.deepEqual(await richkeep.fill(unrendered(entries), fx), entries)
})

test("an unconfirmed row is never filled, whatever this device holds for its source", async () => {
  const store = memory()
  const fx = { store }
  const trusted = entries.find(e => !e.unconfirmed && e.authored !== null)
  const provisional = entries.find(e => e.unconfirmed && e.authored !== null)
  assert.ok(trusted !== undefined && provisional !== undefined && provisional.authored !== null && trusted.authored !== null)
  const copied: Entry = { ...provisional, authored: { ...provisional.authored, body: trusted.authored.body, rich: trusted.authored.rich } }
  await richkeep.keep([trusted], fx)
  const [back] = await richkeep.fill(unrendered([copied]), fx)
  assert.equal(back?.authored?.rich.body.kind, "awaited")
})

test("a field the core named no key for is neither kept nor looked up", async () => {
  const keyless = (es: readonly Entry[]): Entry[] =>
    es.map(e => (e.authored === null ? e : { ...e, authored: { ...e.authored, rich: each(e.authored.rich, () => ({ kind: "source" })) } }))
  const none = { store: memory() }
  await richkeep.keep(keyless(entries), none)
  assert.equal(await none.store.kept(), 0)
  assert.deepEqual(await richkeep.fill(unrendered(keyless(entries)), none), unrendered(keyless(entries)))
})
