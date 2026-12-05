// Erased words have one place to be forgotten from: the device, whose lines' row the core's worker writes and whose
// rendered blocks each tab's worker reads and writes under the marks an erasure leaves there, while the page holds the
// blocks in view and asks the worker for the rest. So once the box erases words, run through the worker itself
// (`questions.serve` over the real core, a fake box and the fake IndexedDB): no row of the device, no message the worker
// sends, no answer its reads keep and nothing the page holds carries the erased words, the bytes of their key, or the
// ciphertext of a line every slot of which is erased, a join the page or another tab sends after the erase writes
// nothing back, and a reload brings none back.

import { after, test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import { fakeIndexedDB } from "./fakeidb"
import idb from "../src/app/idb"
import { BLOCKS } from "../src/stores/objects"
import type { Core, Named } from "../src/stores/core"
import questions from "../src/stores/questions"
import rendered from "../src/app/rendered"
import http from "../src/wire/http"
import type { ContentPayload, InboxSkeleton, SkeletonNode, SkeletonPayload, StorePayload, StoredObject } from "../src/wire/generated/wire"
import { BOX_INBOX_NODES, headsOf as objectHeads, held as prodromes } from "./held"

const built = process.env["SUZATARY_PRODROME_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
const core = createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core

type Shipped = { hash: string; text: string }
const box = JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as {
  inbox: Shipped[]
  conversations: Shipped[]
  skeleton: SkeletonPayload
  stale: Record<string, string>
  erased: Record<string, string[]>
}
const inbox: Named[] = box.inbox.map(o => ({ held: "literal" as const, hash: o.hash, literal: o.text }))
const literals = new Map(box.conversations.map(o => [o.hash, o.text]))
const erasure = box.conversations.find(o => o.text.includes("event=Erased("))!
const conversation = /conversation='([^']+)'/.exec(erasure.text)![1]!
// The words the vector erased, the key that opened them, and the blocks of them a page had rendered.
const WORDS = "I will draft that now."
const KEY = box.skeleton.nodes.flatMap(n => (n.header.node === "line" && n.header.step.step === "erased" ? n.header.step.keys : []))[0]!
const BYTES = box.stale[KEY]!
const FED = box.erased[KEY]!
// The ciphertext of each line every key of whose words the erasure names: the device keeps such a line as its husk.
const ERASED = new Set(box.skeleton.nodes.flatMap(n => (n.header.node === "line" && n.header.step.step === "erased" ? n.header.step.keys : [])))
const SEALED = box.skeleton.nodes
  .flatMap(n => (n.header.node === "line" && n.header.keys.length > 0 && n.header.keys.every(k => ERASED.has(k)) ? [literals.get(n.hash) ?? ""] : []))
  .flatMap(literal => [...literal.matchAll(/box='([^']+)'/g)].map(m => m[1]!))
if (SEALED.length === 0) throw new Error("replicas.json erases no line whole")

const headsOf = (nodes: readonly SkeletonNode[]): string[] => {
  const under = new Set(nodes.flatMap(n => n.parents))
  return nodes.map(n => n.hash).filter(h => !under.has(h)).sort()
}
// The box before the erasure: its lines without the erasure, the key that opens the words among their keys.
const before: SkeletonPayload = (() => {
  const nodes = box.skeleton.nodes.filter(n => n.hash !== erasure.hash)
  return { ...box.skeleton, nodes, heads: { are: "these", heads: headsOf(nodes) }, keys: { ...box.skeleton.keys, [KEY]: BYTES }, frontier: { digest: "1".repeat(64), count: nodes.length } }
})()

// A first piece of `p` with the rest to come: the lines naming `key` and all they rest on, else the first half, with
// the keys its lines name, as the box sends them.
const firstPiece = (p: SkeletonPayload, key?: string): SkeletonPayload => {
  const under = new Set<string>()
  const by = new Map(p.nodes.map(n => [n.hash, n]))
  const left = p.nodes.filter(n => n.header.node === "line" && key !== undefined && n.header.keys.includes(key)).map(n => n.hash)
  for (let h = left.pop(); h !== undefined; h = left.pop()) if (!under.has(h)) (under.add(h), left.push(...(by.get(h)?.parents ?? [])))
  const nodes = key === undefined ? p.nodes.slice(0, Math.ceil(p.nodes.length / 2)) : p.nodes.filter(n => under.has(n.hash))
  const named = new Set(nodes.flatMap(n => (n.header.node === "line" ? n.header.keys : [])))
  const keys = Object.fromEntries(Object.entries(p.keys).filter(([k]) => named.has(k)))
  return { ...p, nodes, keys, heads: { are: "these", heads: headsOf(nodes) }, rest: p.nodes.length - nodes.length, frontier: { digest: "2".repeat(64), count: nodes.length } }
}

// A store of objects as the box serves it to a replica holding `since`: all of it to one holding nothing, nothing more
// to one at its frontier.
const objectsOf = (objects: readonly StoredObject[], since: string): StorePayload => {
  const frontier = { digest: "9".repeat(64), count: objects.length }
  const sent = since === frontier.digest ? [] : [...objects]
  const size = sent.reduce((n, o) => n + o.literal.length, 0)
  return { objects: sent, heads: objectHeads(objects), untrusted: [], root: null, geneses: prodromes(objects), epoch: 1, since: "Known", frontier, keys: {}, rest: 0, size, weight: size, erased: [] }
}

// The box as `fetch` reaches it, serving its lines before the erasure or after it (the answers queued first, then the
// whole store), its inbox, and the two topic stores and the asks holding nothing.
let erased = false
const queued: (SkeletonPayload | "Down")[] = []
// Each answer tagged, as the box tags its reads, so a read this module may keep is kept.
let tags = 0
const json = (v: unknown): Response =>
  new Response(JSON.stringify(v), { status: 200, headers: { "content-type": "application/json", etag: `W/"${(tags += 1)}"` } })
Object.assign(globalThis, {
  fetch: async (input: string | URL): Promise<Response> => {
    const url = new URL(String(input), "http://box")
    if (url.pathname === "/api/stores/lines/skeleton") {
      const next = queued.shift() ?? (erased ? box.skeleton : before)
      return next === "Down" ? new Response("", { status: 503 }) : json(next)
    }
    if (url.pathname === "/api/stores/inbox/skeleton") {
      const since = url.searchParams.get("since") ?? ""
      const frontier = { digest: "9".repeat(64), count: BOX_INBOX_NODES.length }
      const parents = new Set(BOX_INBOX_NODES.flatMap(n => n.parents))
      const nodes = since === frontier.digest ? [] : [...BOX_INBOX_NODES]
      return json({ heads: { are: "these", heads: BOX_INBOX_NODES.map(n => n.hash).filter(h => !parents.has(h)) }, geneses: prodromes(inbox), epoch: 1, nodes, since: "Known", frontier, rest: 0, size: 0, weight: 0 } satisfies InboxSkeleton)
    }
    if (url.pathname === "/api/stores/inbox/content") {
      const hashes = (url.searchParams.get("hashes") ?? "").split(",")
      return json({ objects: hashes.flatMap(hash => inbox.filter(o => o.hash === hash).map(o => ({ held: "literal" as const, hash, literal: o.literal }))) } satisfies ContentPayload)
    }
    const store = /^\/api\/stores\/(topics|topic-aliases|asks)\/objects$/.exec(url.pathname)?.[1]
    if (store !== undefined) return json(objectsOf([], url.searchParams.get("since") ?? ""))
    if (url.pathname === "/api/stores/lines/content") {
      const hashes = (url.searchParams.get("hashes") ?? "").split(",")
      return json({ objects: hashes.flatMap(hash => (literals.has(hash) ? [{ held: "literal" as const, hash, literal: literals.get(hash)! }] : [])) } satisfies ContentPayload)
    }
    return new Response("", { status: 404 })
  },
})

// Every worker made, settled once the test ends.
const made: { readonly ask: <K extends questions.Kind>(q: questions.Of<K>) => Promise<questions.Answer<K>> }[] = []

// A worker over the device, every message it sends kept printed, and the page's blocks over it.
const worker = () => {
  const posted: string[] = []
  const serve = questions.serve(core, said => void posted.push(JSON.stringify(said)))
  const ask = async <K extends questions.Kind>(q: questions.Of<K>): Promise<questions.Answer<K>> => {
    const a = (await serve(q, () => Promise.resolve())) as questions.Answer<K>
    posted.push(JSON.stringify(a, (_, v: unknown) => (v instanceof Set ? [...v] : v)))
    return a
  }
  const page = rendered.viaWorker({
    get: keys => ask({ type: "Blocks", keys }),
    join: copies => ask({ type: "KeepBlocks", copies }),
    usage: () => ask({ type: "BlocksUsage" }),
  })
  made.push({ ask })
  return { ask, posted, page }
}

// Each worker pulled whole with the box answering, which stops its retries, then hidden, which compacts and stops its
// quiet timer: either timer left running keeps this file's process alive, whether the law held or not.
after(async () => {
  queued.length = 0
  for (const w of made) await w.ask({ type: "Pull" })
  for (const w of made) await w.ask({ type: "Shown", on: false })
})

// The conversation read through the worker, as the page reads it.
const read = async (w: ReturnType<typeof worker>): Promise<void> => {
  assert.equal(await w.ask({ type: "Pull" }), true, "the pull ends whole")
  const window = await w.ask({ type: "Window", id: conversation, window: {}, memory: null, drawn: [], offsets: [] })
  assert.equal(window.type, "Held")
}

test("law: once the box erases words, no row, message or page holds them or their key, nothing writes them back, and a reload brings none", async () => {
  const device = fakeIndexedDB()
  erased = false
  const first = worker()
  // A pull cut after its first piece keeps that piece, the key among its keys, on the device.
  queued.push(firstPiece(before, KEY), "Down")
  assert.equal(await first.ask({ type: "Pull" }), false, "the pull was cut")
  assert.ok(device.printed().some(r => r.includes(BYTES)), "the device holds the key")
  // The blocks a page rendered of the words while it read them, as the device kept them then.
  await idb.within(BLOCKS, "readwrite", s => Promise.all(FED.map(key => idb.done(s.put({ key, html: `<p>${WORDS}</p>`, bytes: 1, used: 1, seals: [KEY] } satisfies rendered.Row)))))
  assert.ok(device.printed().some(r => r.includes(WORDS)), "the device holds the rendered words")

  const holds = (text: string): boolean => text.includes(WORDS) || text.includes(BYTES) || SEALED.some(c => text.includes(c))
  const holders = (posted: readonly string[]): string[] => [
    ...device.printed().filter(holds).map(r => r.slice(0, r.indexOf(" "))),
    ...posted.filter(holds).map(m => `message ${m.slice(0, 60)}`),
    ...http.keptTexts().filter(holds).map(t => `kept answer ${t.slice(0, 60)}`),
  ]

  // The erasure comes in the first piece of the next pull, and the rest after it; the landing's write fails, so its
  // pieces stay on the device.
  erased = true
  queued.push(firstPiece(box.skeleton))
  const from = first.posted.length
  device.failing = k => k === "head"
  await first.ask({ type: "Pull" })
  device.failing = () => false
  assert.deepEqual(holders(first.posted.slice(from)), [], "a landing that failed leaves nothing holding them")
  await read(first)
  // A join the page sent before it heard of the erasure reaches the worker after it, and one the page asks after, each
  // as the box answered it: a copy of the erased slot.
  const copies = FED.map((k): rendered.Copy => [k, `<p>${WORDS}</p>`, { type: "Slots", slots: [KEY] }])
  await first.ask({ type: "KeepBlocks", copies })
  await first.page.join(copies)
  // Another tab's worker, which heard of no erasure, joins its page's copy of the blocks.
  const other = worker()
  await other.ask({ type: "KeepBlocks", copies })
  assert.deepEqual(holders(first.posted.slice(from)), [], "nothing holds the erased words or their key")
  assert.deepEqual(await first.page.get(FED), FED.map(() => null), "the page holds none of the blocks")

  // A worker made again over the same device restores the lines' row and the blocks from its rows, and pulls. (The
  // content it holds in memory is this process's, so its readings are the first worker's; the rows are what a reload
  // reads.)
  const reloaded = worker()
  await read(reloaded)
  assert.deepEqual(holders(reloaded.posted), [], "a reload brings none back")
  assert.deepEqual(await reloaded.page.get(FED), FED.map(() => null))
})
