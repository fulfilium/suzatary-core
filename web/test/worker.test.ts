// The core's worker against the core read in this thread: the questions go by message over a channel to the same
// `serve` the worker runs, which holds each chain as the box serves it (a fake box below), and each answer is the
// in-thread core's for the same objects, as the box's chains grow and the tab reads more of them.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import type { Core, Named, Todos } from "../src/stores/core"
import { objectsOf, thirtyOf, verifyObjects } from "../src/stores/core"
import questions from "../src/stores/questions"
import remote from "../src/stores/remote"
import lo from "../src/algebra/lo"
import time from "../src/app/time"
import { forAllAsync } from "./gen"
import { chainContentOf, chainSkeletonOf, entriesOf, heldChain, holdAll } from "./held"
import type text from "../src/wire/text"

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
      const id = rg.pick(todos)
      const ms = Date.parse(`${at}Z`)
      const t: Todos = new core.Todos(objectsOf(life))
      assert.deepEqual(JSON.parse(new TextDecoder().decode((await r.ask({ type: "Thirty", chain: "life", id, ms }, "Page")).bytes)), JSON.parse(new TextDecoder().decode(thirtyOf(t, set, chain.untrusted, "life", id, time.moment(ms)).bytes)))
      t.free()
    } finally {
      set.free()
    }
    })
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
  }))
