// The box's folds kept by what they read: one fetch per chain per heads, a fold past its next change asked again, and a
// reader taking a chain the tab has not heard to stand where the fold read it.

import { test } from "node:test"
import assert from "node:assert/strict"

import folds from "../src/stores/folds"
import type { FoldPayload } from "../src/wire/generated/wire"
import { forAllAsync } from "./gen"

// The answer of a box that read `read` when it folded.
const payload = (next: string | null, read: folds.Known): FoldPayload => ({
  at: "2026-09-02T12:00:00",
  read: Object.fromEntries([...read].map(([name, h]) => [name, [...(h ?? [])]])),
  entries: [],
  failed: [],
  next: next === null ? null : { at: next, exact: true },
})

const NOTHING_TOLD: folds.Known = new Map()

// A stand-in for the views module's key: the known heads as they are, none while a chain is unheard.
const key: folds.Key = known => ([...known.values()].some(h => h === null) ? undefined : JSON.stringify([...known]))

// A stand-in for the views module's reading of an instant: the tests write naive UTC.
const until: folds.Until = at => Date.parse(`${at}Z`)

// A box whose heads are `box()` at the moment each ask reaches it.
const fetching = (box: () => folds.Known) => {
  const asked: string[] = []
  return { asked, ask: (chain: string) => (asked.push(chain), Promise.resolve(payload(null, box()))) }
}

test("law: one fetch per chain per heads, however many visits and in whatever order", async () => {
  await forAllAsync(100, async r => {
    let known: folds.Known = new Map([["life", ["a"]], ["project", ["b"]]])
    const f = fetching(() => known)
    const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, f.ask, () => 0)
    // One fold per chain is kept, so a visit fetches exactly when what the chain's fold read has moved since its last.
    const last = new Map<string, string | undefined>()
    let moved = 0
    for (let i = 0; i < 20; i += 1) {
      if (r.bool(0.2)) known = new Map([["life", [r.pick(["a", "c"])]], ["project", [r.pick(["b", "d"])]]])
      const chain = r.pick(["life", "project"])
      await c.of(chain)
      if (last.get(chain) !== key(known)) moved += 1
      last.set(chain, key(known))
    }
    assert.equal(f.asked.length, moved)
  })
})

test("a fold that names one chain is kept while only a chain it does not name has moved", async () => {
  let known: folds.Known = new Map([["life", ["a"]], ["project", ["b"]]])
  const asked: string[] = []
  const own = (chain: string): Promise<FoldPayload> => {
    asked.push(chain)
    const fold = payload(null, new Map([["life", known.get("life") ?? null]]))
    return Promise.resolve({ ...fold, read: folds.withUnnamed(fold.read, ["life"], known) })
  }
  const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, own, () => 0)
  await c.of("life")
  await c.of("life")
  assert.equal(asked.length, 1)
  known = new Map([["life", ["c"]], ["project", ["b"]]])
  await c.of("life")
  assert.equal(asked.length, 2)
  assert.deepEqual(folds.withUnnamed({}, ["life"], known), { project: ["b"] })
})

test("visits while a fetch is on its way share it, heard heads or not", async () => {
  for (const heard of [["a"], null]) {
    const known: folds.Known = new Map([["life", heard]])
    const f = fetching(() => known)
    const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, f.ask, () => 0)
    await Promise.all([c.of("life"), c.of("life"), c.of("life")])
    assert.deepEqual(f.asked, ["life"])
  }
})

test("a fold is asked again once the instant its numbers next move has come", async () => {
  const asked: string[] = []
  let now = 0
  const at = Date.UTC(2026, 8, 3) // the fold's next change, 2026-09-03T00:00:00
  const known: folds.Known = new Map([["life", ["a"]]])
  const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, chain => (asked.push(chain), Promise.resolve(payload("2026-09-03T00:00:00", known))), () => now)
  await c.of("life")
  now = at - 1
  await c.of("life")
  assert.equal(asked.length, 1)
  now = at
  await c.of("life")
  assert.equal(asked.length, 2)
})

test("a reader takes a chain the tab has not heard to stand where the fold read it, a reread asks the box", async () => {
  let known: folds.Known = new Map([["life", null], ["project", ["b"]]])
  let told: folds.Known = new Map()
  const f = fetching(() => new Map([["life", ["a"]], ["project", ["b"]]]))
  const c = folds.cache(() => known, () => told, key, until, f.ask, () => 0)
  await c.of("life")
  await c.of("life")
  assert.equal(f.asked.length, 1)
  await c.again("life")
  assert.equal(f.asked.length, 2)
  // Something else said the chain moved.
  told = new Map([["life", ["c"]]])
  await c.of("life")
  assert.equal(f.asked.length, 3)
  known = new Map([["life", ["c"]], ["project", ["b"]]])
  await c.of("life")
  assert.equal(f.asked.length, 4)
})

test("a reader whose heads arrive after the ask takes the fold when its answer names those heads", async () => {
  // The box has read a all along; the tab hears it only while the ask is on its way.
  let known: folds.Known = new Map([["life", null]])
  const f = fetching(() => new Map([["life", ["a"]]]))
  const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, f.ask, () => 0)
  const first = c.of("life")
  known = new Map([["life", ["a"]]])
  // A reader before the answer lands waits for it.
  const second = c.of("life")
  assert.equal(await second, await first)
  assert.equal(await c.of("life"), await first)
  assert.deepEqual(f.asked, ["life"])
  // Heads the answer did not name are another fold, also for a reader that waited.
  known = new Map([["life", null]])
  await c.again("life")
  assert.equal(f.asked.length, 2)
  const unheard = c.again("life")
  known = new Map([["life", ["b"]]])
  const waited = c.again("life")
  assert.equal(f.asked.length, 3)
  await unheard
  await waited
  assert.equal(f.asked.length, 4)
})

test("a fold is kept under the heads known when it was asked: heads that moved while it was on its way ask again", async () => {
  let known: folds.Known = new Map([["life", ["a"]]])
  const f = fetching(() => known)
  const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, f.ask, () => 0)
  // Asked at a, landing once the stream says b: the fold read at a is not taken for b.
  const first = c.of("life")
  known = new Map([["life", ["b"]]])
  await first
  await c.of("life")
  assert.deepEqual(f.asked, ["life", "life"])
  // Asked at d, landing once the stream says e, it is not taken for e.
  known = new Map([["life", ["d"]]])
  const pending = c.of("life")
  known = new Map([["life", ["e"]]])
  await pending
  await c.of("life")
  assert.deepEqual(f.asked, ["life", "life", "life", "life"], "asked at a, b, d, then again at e")
})

test("a failed fetch is not kept", async () => {
  let n = 0
  const known: folds.Known = new Map([["life", ["a"]]])
  const c = folds.cache(() => known, () => NOTHING_TOLD, key, until, () => ((n += 1), n === 1 ? Promise.reject(new Error("offline")) : Promise.resolve(payload(null, known))), () => 0)
  await assert.rejects(c.of("life"))
  await c.of("life")
  assert.equal(n, 2)
})
