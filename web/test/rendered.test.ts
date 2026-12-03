// rendered's laws: usage is a monoid, a join is union, and the device keeps what the core's records keep. The eviction
// order is the core's (`app/wasm/src/memo.rs`).

import { test } from "node:test"
import assert from "node:assert/strict"

import rendered from "../src/app/rendered"
import type { Core } from "../src/stores/core"
import { fakeIndexedDB } from "./fakeidb"
import idb from "../src/app/idb"
import { BLOCKS } from "../src/stores/objects"
import table from "../src/algebra/table"
import { forAll, forAllAsync, keys } from "./gen"
import type { Rng } from "./gen"

const NO_SLOT = { type: "NoSlot" } as const
const slots = (...ss: string[]) => ({ type: "Slots", slots: ss }) as const

const metas = (r: Rng): rendered.Meta[] => keys(r, 20).map(key => ({ key, bytes: 1 + r.int(100), used: r.int(50) }))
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


test("law: joining the box's pairs is union: again is once, and a second value at a key is a finding read as nothing", async () => {
  const store = rendered.memory(new Set(["markup"]))
  const k = table.key("markup", "ab")
  assert.deepEqual(await store.join([[k, "<p>a</p>", NO_SLOT]]), [])
  assert.deepEqual(await store.join([[k, "<p>a</p>", NO_SLOT]]), [])
  assert.deepEqual(await store.get([k]), ["<p>a</p>"])
  assert.deepEqual(await store.join([[k, "<p>b</p>", NO_SLOT]]), [k])
  assert.deepEqual(await store.get([k]), [null])
})

test("through answers what the device holds, or asks once and keeps the answer", async () => {
  const store = rendered.memory(new Set(["answer"]))
  const k = table.key("answer", "cd")
  let asked = 0
  const ask = () => ((asked += 1), Promise.resolve({ html: "<p>x</p>", key: k, copied: NO_SLOT }))
  assert.equal(await rendered.through(store, k, ask), "<p>x</p>")
  assert.equal(await rendered.through(store, k, ask), "<p>x</p>")
  assert.equal(asked, 1)
})

test("throughAll answers what through would for each, asks once a miss, and a failed ask is null", async () => {
  const store = rendered.memory(new Set(["answer"]))
  const [held, missed, failed] = ["aa", "bb", "cc"].map(n => table.key("answer", n))
  await store.join([[held!, "<p>held</p>", NO_SLOT]])
  let asked = 0
  const ask = (k: table.Key, html: string) => () => ((asked += 1), Promise.resolve({ html, key: k, copied: NO_SLOT }))
  const first = await rendered.throughAll(store, [
    { k: held!, ask: ask(held!, "<p>not asked</p>") },
    { k: missed!, ask: ask(missed!, "<p>missed</p>") },
    { k: failed!, ask: () => Promise.reject(new Error("refused")) },
  ])
  assert.deepEqual(first, ["<p>held</p>", "<p>missed</p>", null])
  assert.equal(asked, 1)
  assert.deepEqual(await store.get([missed!]), ["<p>missed</p>"], "the answer is kept")
})

test("through answers what a box of another build renders, and keeps it under neither name", async () => {
  const store = rendered.memory(new Set(["answer-of-this-build"]))
  const mine = table.key("answer-of-this-build", "cd")
  const theirs = table.key("answer-of-the-box", "cd")
  assert.equal(await rendered.through(store, mine, () => Promise.resolve({ html: "<p>x</p>", key: theirs, copied: NO_SLOT })), "<p>x</p>")
  assert.deepEqual(await store.get([mine, theirs]), [null, null])
})

test("law: a join keeps blocks of the build's own functions alone", () =>
  forAllAsync(100, async r => {
    const fns = ["markup", "answer", "older-markup", "older-answer"]
    const own = new Set(fns.filter(() => r.bool(0.5)))
    const rows = table.of<string>(table.keep())
    const store = rendered.memory(own, rows)
    await store.join(keys(r, 12).map((arg, i): rendered.Copy => [table.key(fns[r.int(fns.length)]!, arg), `<p>${i}</p>`, NO_SLOT]))
    assert.ok(rows.pairs().every(([k]) => own.has(table.fnOf(k))), "a join takes no stranger")
  }))

// A worker's device over the fake IndexedDB and a core that seals a slot under its own name while `held` holds it, and how
// often it was behind.
const device = (held: Set<string>, behind: () => boolean = () => false) => {
  const seen = { behind: 0 }
  // A core keeping blocks of `answer` alone; nothing here comes near the budget, so it lets nothing go.
  const core = { kept_functions: () => JSON.stringify(["answer"]), blocks_evicted: () => "[]" } as unknown as Core
  const store = rendered.device(core, {
    copies: cs =>
      Promise.resolve(
        behind()
          ? "Behind"
          : cs.flatMap(({ key, copied }) => {
              const seals = copied.type === "Slots" ? copied.slots.filter(x => held.has(x)) : []
              return seals.length > 0 ? [{ key, seals }] : []
            }),
      ),
    kept: rows => rows.flatMap(r => (r.seals.some(x => held.has(x)) ? [r.key] : [])),
    behind: () => Promise.resolve(void (seen.behind += 1)),
  })
  return { store, seen }
}

// A compaction's sweep: the rows it names deleted in its transaction.
const swept = (store: rendered.Device): Promise<string[]> =>
  idb.within(BLOCKS, "readwrite", async s => {
    const gone = await store.swept(s)
    await Promise.all(gone.map(k => idb.done(s.delete(k))))
    return gone
  })

test("a join writes only the copies the core records, takes the log first where another tab wrote to it, and a sweep takes the rest", async () => {
  const fake = fakeIndexedDB()
  const [erased, kept, both, stranger] = [table.key("answer", "erased"), table.key("answer", "kept"), table.key("answer", "both"), table.key("older-answer", "x")]
  const held = new Set(["live", "other"])
  const { store } = device(held)
  await store.join([[erased, "<p>erased words</p>", slots("gone")], [kept, "<p>other words</p>", slots("live")], [stranger, "<p>old</p>", slots("live")]])
  assert.ok(!fake.printed().some(r => r.includes("erased words")), "a copy of words no held key seals is written nowhere")
  assert.deepEqual(await store.get([erased, kept]), [null, "<p>other words</p>"])
  // A block joined again as a copy of another slot records both: it goes once neither is held.
  await store.join([[both, "<p>both</p>", slots("live")]])
  await store.join([[both, "<p>both</p>", slots("other")]])
  // A row an earlier build kept records no key.
  await idb.within(BLOCKS, "readwrite", s => idb.done(s.put({ key: table.key("answer", "older"), html: "<p>older</p>", bytes: 1, used: 1 })))
  assert.deepEqual((await swept(store)).sort(), [table.key("answer", "older")], "a sweep takes a row with no record")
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
