// The core's worker against the core read in this thread: the questions go by message over a channel to the same
// `serve` the worker runs, which holds each chain as the box serves it (a fake box below), and each answer is the
// in-thread core's for the same objects, as the box's chains grow and the tab reads more of them. A reading kept by the
// set and the instant is read again from the core's session.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import type { Core, Named, Todos } from "../src/stores/core"
import { objectsOf, thirtyOf, verifyObjects } from "../src/stores/core"
import { foldObjects, linked, linker, linkerOf } from "./evaluate"
import questions from "../src/stores/questions"
import remote from "../src/stores/remote"
import lo from "../src/algebra/lo"
import time from "../src/app/time"
import { forAllAsync } from "./gen"
import { chainContentOf, chainSkeletonOf, entriesOf, heldChain, holdAll } from "./held"
import type text from "../src/wire/text"

type Priced = { readonly type: "Value"; readonly v: number | null } | { readonly type: "Refused"; readonly why: string }
type Line = { readonly place: { readonly type: string; readonly v?: string }; readonly priced: Priced; readonly children: readonly Line[] }
const treeOf = (t: text.Text<unknown>): Line => JSON.parse(new TextDecoder().decode(t.bytes)) as Line
// Each todo's node, by todo, with its price.
const todoNodes = (l: Line): [string, Priced][] =>
  [...(l.place.type === "Todo" ? [[l.place.v ?? "", l.priced] as [string, Priced]] : []), ...l.children.flatMap(todoNodes)].sort()

// A reading the worker answers as text, read back as the page's module would.
const readOf = (t: text.Text<{ readonly read: questions.Read }>): questions.Read => (JSON.parse(new TextDecoder().decode(t.bytes)) as { read: questions.Read }).read

const built = process.env["SUZATARY_PRODROME_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
const core = createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core
const chain = JSON.parse(readFileSync("app/api/tests/web/chain.json", "utf8")) as { links: Named[]; untrusted: string[] }

// The objects in causal order, so every prefix is a down-set a replica could hold.
const ordered: Named[] = (() => {
  const by = new Map(chain.links.map(l => [l.hash, l]))
  return verifyObjects(core, chain.links).linearisation.flatMap(h => by.get(h) ?? [])
})()
const todos = [...new Set(ordered.flatMap(o => /todo='([^']+)'/.exec(o.literal)?.[1] ?? []))]

// What the box serves of each chain, by name: a GET of `/api/<chain>/objects` answers all it holds.
const served = new Map<string, { readonly objects: readonly Named[]; readonly untrusted: readonly string[] }>()
Object.assign(globalThis, {
  fetch: async (input: string | URL): Promise<Response> => {
    const url = new URL(String(input), "http://box")
    const [, name, route] = /^\/api\/([a-z][a-z0-9-]*)\/(skeleton|content)$/.exec(url.pathname) ?? []
    const chain = name === undefined ? undefined : served.get(name)
    if (chain === undefined) return new Response("", { status: 404 })
    const answer = route === "content" ? chainContentOf(url.searchParams.get("hashes") ?? "", chain.objects) : chainSkeletonOf(chain.objects, chain.untrusted)
    return new Response(JSON.stringify(answer), { status: 200, headers: { "content-type": "application/json" } })
  },
})

// A core whose folds are counted.
// The box serving `chains`, and the worker told of them and pulled.
const serving = async (r: remote.Remote, chains: readonly { readonly name: string; readonly objects: readonly Named[]; readonly untrusted: readonly string[] }[]): Promise<void> => {
  served.clear()
  for (const c of chains) served.set(c.name, c)
  await r.ask({ type: "Served", chains: chains.map(c => c.name) }, "Page")
  for (const c of chains) await r.ask({ type: "Exchange", chain: c.name }, "Page")
}

// The worker's side and the tab's, joined by a channel, which each test closes so the run can end.
const channel = async (c: Core, check: (r: remote.Remote) => Promise<void>): Promise<void> => {
  const { port1, port2 } = new MessageChannel()
  questions.listen(port1, Promise.resolve(questions.serve(c)))
  const r = remote.over(port2)
  port1.start()
  port2.start()
  try {
    await check(r)
  } finally {
    port1.close()
    port2.close()
  }
}

const instant = (n: number): string => time.moment(Date.parse("2026-08-20T00:00:00Z") + n * 3600 * 1000).slice(0, 19)

test("law: an answer by message is the in-thread core's answer, as the box's chains grow and the tab reads more of them", () =>
  channel(core, r => {
    let grown = 0
    let otherGrown = 0
    // The worker keeps a chain it has read though the box no longer lists it, and its fold names that chain's heads.
    let remembered: readonly { name: string; objects: readonly Named[]; untrusted: readonly string[] }[] = []
    return forAllAsync(25, async rg => {
    grown = Math.min(ordered.length, grown + 1 + rg.int(Math.ceil(ordered.length / 8)))
    const life = ordered.slice(0, grown)
    // Another chain, holding a different down-set that grows as well: read at the same instant, it is its own reading.
    otherGrown = Math.max(otherGrown, rg.int(grown))
    const other = otherGrown > 0 && rg.bool() ? [{ name: "other", objects: ordered.slice(0, otherGrown), untrusted: [] }] : []
    const held = [{ name: "life", objects: life, untrusted: chain.untrusted }, ...other]
    await serving(r, held)
    const at = instant(rg.int(24 * 40))
    if (other.length > 0) remembered = other
    const set = holdAll(new core.Chains(), [...held, ...(other.length > 0 ? [] : remembered)].map(c => heldChain(core, c.name, c.objects, c.untrusted)))
    try {
      const listed = await r.ask({ type: "List", chain: "life", at }, "Page")
      assert.equal(listed.type, "Read")
      if (listed.type === "Read") assert.deepEqual(listed.fold, entriesOf(core, life, at, chain.untrusted, "life", set))
      const read = readOf(await r.ask({ type: "Reading", chain: "life", at }, "Page"))
      const f = foldObjects(core, life, at, chain.untrusted)
      assert.equal(read.type, "Read")
      if (read.type !== "Read") return
      assert.deepEqual([read.at, read.specs, read.functions], [f.at, f.specs, f.functions])
      for (const o of other.filter(c => c.objects.length > 0)) {
        const theirs = readOf(await r.ask({ type: "Reading", chain: o.name, at }, "Page"))
        const g = foldObjects(core, o.objects, at, o.untrusted)
        assert.equal(theirs.type, "Read")
        if (theirs.type === "Read") assert.deepEqual([theirs.reading.chain, theirs.specs, theirs.functions], [o.name, g.specs, g.functions], "two chains at one instant are two readings")
      }
      // The list's tree of a few todos priced through the reading kept: each todo's node is its own row's price.
      const members = rg.array(1 + rg.int(4), () => rg.pick([...todos, "nosuchtodo"])).filter((t, i, all) => all.indexOf(t) === i)
      const placed = members.map(todo => ({ todo, title: todo, kind: "todo", worth: { type: "Value" as const, v: null }, specs: [], moves: [] }))
      const linkSet = linkerOf(set, f.functions, f.at)
      const price = linked(core, linker(t => linkSet.link(t)), f.env, f.at)
      const direct = (todo: string): Priced => {
        try {
          return { type: "Value", v: price({ kind: "ref", todo }) }
        } catch (e) {
          return { type: "Refused", why: e instanceof Error ? e.message : String(e) }
        }
      }
      const tree = treeOf(await r.ask({ type: "Tree", basis: { type: "Fold", reading: read.reading }, members: placed, by: "flat" }, "Page"))
      assert.deepEqual(todoNodes(tree), members.map(m => [m, direct(m)]).sort())
      linkSet.free()
      const id = rg.pick(todos)
      const ms = Date.parse(`${at}Z`)
      const t: Todos = core.Todos.fromKeeper(objectsOf(life))
      assert.deepEqual(JSON.parse(new TextDecoder().decode((await r.ask({ type: "Thirty", chain: "life", id, ms }, "Page")).bytes)), JSON.parse(new TextDecoder().decode(thirtyOf(t, set, chain.untrusted, "life", id, time.moment(ms)).bytes)))
      t.free()
    } finally {
      set.free()
    }
    })
  }))

test("two chains held and read at one instant are two readings, each its own chain's", () =>
  channel(core, async r => {
    const few = ordered.filter(o => o.literal.startsWith("Genesis(") || o.literal.includes(`todo='${todos[0] ?? ""}'`))
    await serving(r, [
      { name: "life", objects: ordered, untrusted: chain.untrusted },
      { name: "work", objects: few, untrusted: chain.untrusted },
    ])
    const at = instant(5)
    const life = readOf(await r.ask({ type: "Reading", chain: "life", at }, "Page"))
    const work = readOf(await r.ask({ type: "Reading", chain: "work", at }, "Page"))
    assert.ok(life.type === "Read" && work.type === "Read")
    assert.deepEqual(work.specs, foldObjects(core, few, at, chain.untrusted).specs)
    assert.notDeepEqual(work.specs, life.specs, "work's reading is not life's")
    assert.notDeepEqual(life.reading, work.reading)
  }))

test("a remount reads the reading kept, by its name; a chain that moved is a new reading", () =>
  channel(core, async r => {
    const at = instant(10)
    await serving(r, [{ name: "life", objects: ordered.slice(0, -1), untrusted: chain.untrusted }])
    const mount = async () => readOf(await r.ask({ type: "Reading", chain: "life", at }, "Page"))
    const first = await mount()
    assert.deepEqual(await mount(), first, "the page mounted again reads the same reading")
    await serving(r, [{ name: "life", objects: ordered, untrusted: chain.untrusted }])
    const moved = await mount()
    assert.ok(first.type === "Read" && moved.type === "Read")
    assert.notDeepEqual(moved.reading, first.reading, "a chain that moved is read under a new name")
  }))

test("the box's rows price a group through the core, a todo as its row", () =>
  channel(core, async r => {
    const functions = { a: { kind: "flat", value: 0.5 }, b: { kind: "absent" } }
    const member = (todo: string) => ({ todo, title: todo, kind: "todo", worth: { type: "Value" as const, v: null }, specs: [], moves: [] })
    const tree = treeOf(await r.ask({ type: "Tree", basis: { type: "Rows", at: instant(0), functions }, members: [member("a"), member("c")], by: "flat" }, "Page"))
    const nodes = new Map(todoNodes(tree))
    assert.deepEqual(nodes.get("a"), { type: "Value", v: 0.5 })
    assert.equal(nodes.get("c")?.type, "Refused")
    assert.equal(tree.priced.type, "Refused", "a group over a todo with no row does not price")
  }))

test("a worker that is gone fails every question waiting and every one after, in words", async () => {
  let fail: (why: string) => void = () => {}
  const r = remote.over({ postMessage: () => {}, addEventListener: () => {} }, f => (fail = f))
  const waiting = r.ask({ type: "List", chain: "life", at: null }, "Page")
  fail("the core's worker stopped")
  await assert.rejects(waiting, /stopped/)
  await assert.rejects(r.ask({ type: "List", chain: "life", at: null }, "Page"), /stopped/)
})

// The tab makes its core from the worker's module (`remote.core`): a module that never came would wait for the tab's life.
test("a worker that stops before it hands over its module fails the wait for it, and one that hands it over serves it", async () => {
  let fail: (why: string) => void = () => {}
  const stopped = remote.over({ postMessage: () => {}, addEventListener: () => {} }, f => (fail = f))
  const waiting = stopped.module()
  fail("the core's worker stopped")
  await assert.rejects(waiting, /stopped/)

  let hear: (e: { readonly data: questions.Out }) => void = () => {}
  const handing = remote.over({ postMessage: () => {}, addEventListener: (_, f) => (hear = f) })
  const empty = new WebAssembly.Module(new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]))
  hear({ data: { module: lo.val(empty) } })
  assert.equal(await handing.module(), empty)
})

test("a chain no pull of which has landed reads as unheld", () =>
  channel(core, async r => {
    served.clear()
    await r.ask({ type: "Served", chains: ["life"] }, "Page")
    assert.deepEqual(await r.ask({ type: "List", chain: "life", at: null }, "Page"), { type: "Unheld" })
    assert.deepEqual(readOf(await r.ask({ type: "Reading", chain: "life", at: instant(0) }, "Page")), { type: "Unheld" })
  }))
