// rendered's laws: usage is a monoid, a join is union, and the device keeps what the core's records keep. Which key goes and
// which is a finding is the core's (`app/wasm/src/memo.rs`, with its own laws); these are the device's transport.

import { test } from "node:test"
import assert from "node:assert/strict"

import http from "../src/wire/http"
import rendered from "../src/app/rendered"
import { answerKey, device, swept } from "./blockdevice"
import { fakeIndexedDB } from "./fakeidb"
import idb from "../src/app/idb"
import { BLOCKS } from "../src/stores/objects"
import table from "../src/algebra/table"
import { forAll, forAllAsync, keys } from "./gen"
import type { Rng } from "./gen"

const NO_SLOT = { type: "NoSlot" } as const
const slots = (...ss: string[]) => ({ type: "Slots", slots: ss }) as const

const metas = (r: Rng): { bytes: number }[] => keys(r, 20).map(() => ({ bytes: 1 + r.int(100) }))
const usage = (r: Rng): rendered.Usage => ({ count: r.int(9), bytes: r.int(1000) })

test("law: usage is a monoid under combine, and the usage of a concatenation is the combine", () =>
  forAll(300, r => {
    const [a, b, c] = [usage(r), usage(r), usage(r)]
    assert.deepEqual(rendered.combine(a, rendered.none), a)
    assert.deepEqual(rendered.combine(rendered.none, a), a)
    assert.deepEqual(rendered.combine(rendered.combine(a, b), c), rendered.combine(a, rendered.combine(b, c)))
    const [xs, ys] = [metas(r), metas(r)]
    assert.deepEqual(rendered.usageOf([...xs, ys].flat()), rendered.combine(rendered.usageOf(xs), rendered.usageOf(ys)))
  }))


// A key of a function this build keeps blocks of, and one of another build's.
const [mine, theirs] = [answerKey("mine"), table.key("0000", "theirs")]

test("law: joining the box's pairs is union: again is once, and a second value at a key is a finding read as nothing", async () => {
  fakeIndexedDB()
  const { store } = device(new Set(["live"]))
  const [a, b] = [[mine, "<p>a</p>", slots("live")], [mine, "<p>b</p>", slots("live")]] as const
  assert.deepEqual(await store.join([a]), [])
  assert.deepEqual(await store.join([a]), [])
  assert.deepEqual(await store.get([mine]), ["<p>a</p>"])
  assert.deepEqual(await store.join([b]), [mine])
  assert.deepEqual(await store.get([mine]), [null])
  assert.deepEqual(await store.join([a]), [], "a finding is told once")
  assert.deepEqual(await store.get([mine]), [null], "and no later answer gives the key back")
})

test("through answers what the device holds, or asks once and keeps the answer", async () => {
  fakeIndexedDB()
  const { store } = device(new Set(["live"]))
  let asked = 0
  const ask = () => ((asked += 1), Promise.resolve({ html: "<p>x</p>", key: mine, copied: slots("live") }))
  assert.equal(await rendered.through(store, mine, ask), "<p>x</p>")
  assert.equal(await rendered.through(store, mine, ask), "<p>x</p>")
  assert.equal(asked, 1)
})

test("throughAll answers what through would for each, asks once a miss, and a failed ask is unanswered unless the box refused it", async () => {
  fakeIndexedDB()
  const { store } = device(new Set(["live"]))
  const [held, missed, failed, refused] = ["aa", "bb", "cc", "dd"].map(answerKey)
  await store.join([[held!, "<p>held</p>", slots("live")]])
  let asked = 0
  const ask = (k: table.Key, html: string) => () => ((asked += 1), Promise.resolve({ html, key: k, copied: slots("live") }))
  const first = await rendered.throughAll(store, [
    { k: held!, ask: ask(held!, "<p>not asked</p>") },
    { k: missed!, ask: ask(missed!, "<p>missed</p>") },
    { k: failed!, ask: () => Promise.reject(new Error("refused")) },
    { k: refused!, ask: () => Promise.reject(new http.ApiError("no", 422)) },
  ])
  assert.deepEqual(first, [{ type: "Drawn", html: "<p>held</p>" }, { type: "Drawn", html: "<p>missed</p>" }, { type: "Unanswered" }, { type: "Refused" }])
  assert.equal(asked, 1)
  assert.deepEqual(await store.get([missed!]), ["<p>missed</p>"], "the answer is kept")
})

test("throughAll asks the box once for a key two overlapping batches both lack, and asks again once the first has written it", async () => {
  fakeIndexedDB()
  const { store } = device(new Set(["live"]))
  const key = answerKey("ee")
  let asked = 0
  const ask = () => ((asked += 1), new Promise<{ html: string; key: table.Key; copied: ReturnType<typeof slots> }>(ok => setTimeout(() => ok({ html: "<p>e</p>", key, copied: slots("live") }), 5)))
  const [a, b] = await Promise.all([rendered.throughAll(store, [{ k: key, ask }]), rendered.throughAll(store, [{ k: key, ask }])])
  assert.deepEqual([a, b], [[{ type: "Drawn", html: "<p>e</p>" }], [{ type: "Drawn", html: "<p>e</p>" }]])
  assert.equal(asked, 1)
  assert.deepEqual(await rendered.throughAll(store, [{ k: key, ask }]), [{ type: "Drawn", html: "<p>e</p>" }])
  assert.equal(asked, 1, "the device holds it now")
})

test("through answers what a box of another build renders, and keeps it under neither name", async () => {
  fakeIndexedDB()
  const { store } = device(new Set(["live"]))
  assert.equal(await rendered.through(store, mine, () => Promise.resolve({ html: "<p>x</p>", key: theirs, copied: slots("live") })), "<p>x</p>")
  assert.deepEqual(await store.get([mine, theirs]), [null, null])
})

test("law: a join keeps blocks of the build's own functions alone", () =>
  forAllAsync(100, async r => {
    fakeIndexedDB()
    const { store } = device()
    const [own, other] = [answerKey("x").split(" ")[0]!, "0000"]
    const fns = [own, other]
    const joined = keys(r, 12).map((arg, i): rendered.Copy => [table.key(fns[r.int(fns.length)]!, arg), `<p>${i}</p>`, NO_SLOT])
    await store.join(joined)
    const got = await store.get(joined.map(([k]) => k))
    joined.forEach(([k], i) => assert.ok(got[i] === null || table.fnOf(k) === own, "a join takes no stranger"))
  }))

test("a join writes only the copies the core records, takes the log first where another tab wrote to it, and a sweep takes the rest", async () => {
  const fake = fakeIndexedDB()
  const [erased, kept, both] = ["erased", "kept", "both"].map(answerKey) as [string, string, string]
  const stranger = table.key("0000", "x")
  const held = new Set(["live", "other"])
  const { store } = device(held)
  await store.join([[erased, "<p>erased words</p>", slots("gone")], [kept, "<p>other words</p>", slots("live")], [stranger, "<p>old</p>", slots("live")]])
  assert.ok(!fake.printed().some(r => r.includes("erased words")), "a copy of words no held key seals is written nowhere")
  assert.deepEqual(await store.get([erased, kept]), [null, "<p>other words</p>"])
  // A block joined again as a copy of another slot records both: it goes once neither is held.
  await store.join([[both, "<p>both</p>", slots("live")]])
  await store.join([[both, "<p>both</p>", slots("other")]])
  // A row that records no key reads as none.
  await idb.within(BLOCKS, "readwrite", s => idb.done(s.put({ key: answerKey("older"), html: "<p>older</p>", bytes: 1, used: 1 })))
  assert.deepEqual(await store.get([answerKey("older")]), [null], "a row with no record is a miss")
  assert.deepEqual(await swept(store), [], "and no sweep takes it")
  held.delete("other")
  assert.deepEqual(await swept(store), [], "a row stays while one key its record names is held")
  held.delete("live")
  assert.deepEqual((await swept(store)).sort(), [both, kept].sort(), "and goes once none is")
  assert.deepEqual(await store.get([kept, both]), [null, null])
  // The tab is behind once: it takes the log, and the join is decided again.
  let once = true
  const late = device(new Set(["gone"]), () => ((once = !once), !once))
  await late.store.join([[erased, "<p>erased words</p>", slots("gone")]])
  assert.equal(late.seen.behind, 1, "a tab behind takes the log before it joins")
  assert.ok(fake.printed().some(r => r.includes("erased words")), "and joins what its core then records")
})

test("law: two workers over one device that answer the same words, in either order and after reading each other's row, both draw the key and find nothing", () =>
  forAllAsync(60, async r => {
    fakeIndexedDB()
    const held = new Set(["live"])
    const [a, b] = [device(held).store, device(held).store]
    const copy = [mine, "<p>x</p>", slots("live")] as const
    const [first, second] = r.bool(0.5) ? [a, b] : [b, a]
    assert.deepEqual(await first.join([copy]), [])
    if (r.bool(0.5)) assert.deepEqual(await second.get([mine]), ["<p>x</p>"], "the other worker reads the row")
    assert.deepEqual(await second.join([copy]), [], "the same words are no finding")
    assert.deepEqual(await first.get([mine]), ["<p>x</p>"])
    assert.deepEqual(await second.get([mine]), ["<p>x</p>"])
  }))
