// The stored format. `v14/` is a device as the engine before the pull machine kept it, and what that engine wrote over
// it. Its browser recorded `device.json`'s rows: a writer's tab that added a todo and sent a line, pulled every store
// whole, compacted its lines once quiet and loaded again (every store's log a snapshot, frames after it and a floor, the
// own lines' row, the content and the blocks); that build's `ownlines` then kept the `own/seen` and `own/acted` rows of a
// line told refused and acted on, and the row an earlier build kept of a chain (`carry:life`), which this build ignores.
// The box then moved (a todo and a conversation the device does not hold): `box.json` is its answer
// to the ask each store's next pull makes. That build's worker, at the clock `AT`, pulled every store against those
// answers: `after.json` holds every row of the device after it, `heads.json` each store's frontier and heads, and
// `asked.json` the asks it made. The worker of this build, over the same rows, answers and clock, asks the same, writes
// the same rows byte for byte, and reaches the same heads.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import { fakeIndexedDB } from "./fakeidb"
import idb from "../src/app/idb"
import { REPLICA } from "../src/stores/objects"
import replicalog from "../src/prodrome/replicalog"
import type { Core } from "../src/stores/core"
import questions from "../src/stores/questions"

const built = process.env["SUZATARY_PRODROME_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
const core = createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core

// The clock both engines pulled at: every `at` a frame or a row keeps is this.
const AT = 1_798_000_000_000

type Rows = { readonly keyPath: string | null; readonly rows: readonly (readonly [IDBValidKey, unknown])[] }
type Device = { readonly version: number; readonly stores: Record<string, Rows> }
const read = <A>(file: string): A => JSON.parse(readFileSync(`web/test/v14/${file}`, "utf8")) as A
// The inbox's and the chains' form is this build's own (a skeleton, its content by name): the engine before the pull
// machine kept them whole, so the recording says nothing of what this build asks and writes for them. A carry row of
// an earlier build is no row of this build's, and is left out the same way. The lines store's form is this build's own
// too (its frames no longer carry the shapes the recorded device wrote), so its rows, its asks and its heads are left out.
const INBOX = "inbox/"
const CHAIN = "chain/"
const CARRY = "carry:"
const LINES = ["lines/", "floor/lines"]
const theirs = (key: IDBValidKey): boolean => [INBOX, CHAIN, CARRY, ...LINES].some(prefix => String(key).startsWith(prefix))
const withoutInbox = (d: Device): Device => ({
  ...d,
  stores: Object.fromEntries(Object.entries(d.stores).map(([name, rows]) => [name, { ...rows, rows: rows.rows.filter(([k]) => !theirs(k)) }])),
})
const device = withoutInbox(read<Device>("device.json"))
const after = withoutInbox(read<Device>("after.json"))
const box = read<Record<string, string>>("box.json")
const recorded = read<Record<string, { since: string; heads: string[] }>>("heads.json")
const stood = Object.fromEntries(Object.entries(recorded).filter(([name]) => name !== "inbox" && name !== "lines" && !name.startsWith(CHAIN)))
const earlier = read<string[]>("asked.json").filter(path => !path.startsWith("/api/stores/inbox/") && !path.startsWith("/api/stores/lines/") && !/^\/api\/[a-z][a-z0-9-]*\/objects/.test(path))

const bytes = (hex: string): Uint8Array => Uint8Array.from(hex.match(/../g) ?? [], h => parseInt(h, 16))
const hex = (b: Uint8Array): string => Array.from(b, x => x.toString(16).padStart(2, "0")).join("")
const decoded = (v: unknown): unknown =>
  Array.isArray(v)
    ? v.map(decoded)
    : v !== null && typeof v === "object"
      ? "$bytes" in v && typeof v.$bytes === "string"
        ? bytes(v.$bytes)
        : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, decoded(x)]))
      : v
const encoded = (v: unknown): unknown =>
  v instanceof Uint8Array
    ? { $bytes: hex(v) }
    : Array.isArray(v)
      ? v.map(encoded)
      : v !== null && typeof v === "object"
        ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, encoded(x)]))
        : v

// The inbox the box serves as an empty store: the recording has no answer for the skeleton, which it never asked.
const EMPTY_INBOX = JSON.stringify({
  heads: { are: "these", heads: [] },
  geneses: [],
  epoch: 1796081918,
  nodes: [],
  since: "Known",
  frontier: { digest: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", count: 0 },
  rest: 0,
  size: 0,
  weight: 0,
})

// The lines store, likewise, is served empty: the recording's lines are in a form this build no longer reads.
const EMPTY_LINES = JSON.stringify({ ...JSON.parse(EMPTY_INBOX), keys: {} })

// The chains the box serves as empty: the recording has no answer for their skeletons either.
const EMPTY_CHAIN = JSON.stringify({ ...JSON.parse(EMPTY_INBOX), untrusted: [], root: null })

// The asks the worker made of the box, by path; the box answers those it was recorded answering.
const asked: string[] = []
Object.assign(globalThis, {
  fetch: async (input: string | URL, init?: RequestInit): Promise<Response> => {
    const url = new URL(String(input), "http://box")
    const path = `${url.pathname}${url.search}`
    if ((init?.method ?? "GET") !== "GET") return new Response("", { status: 503 })
    if (url.pathname === "/api/stores/lines/skeleton") return new Response(EMPTY_LINES, { status: 200, headers: { "content-type": "application/json" } })
    if (url.pathname === "/api/stores/inbox/skeleton") return new Response(EMPTY_INBOX, { status: 200, headers: { "content-type": "application/json" } })
    if (/^\/api\/[a-z][a-z0-9-]*\/skeleton$/.test(url.pathname)) return new Response(EMPTY_CHAIN, { status: 200, headers: { "content-type": "application/json" } })
    asked.push(path)
    const answer = box[path]
    return answer === undefined ? new Response("", { status: 503 }) : new Response(answer, { status: 200, headers: { "content-type": "application/json" } })
  },
})

// Every row of each store the recording holds, as it printed them.
const rowsNow = async (): Promise<Record<string, unknown>> => {
  const out: Record<string, unknown> = {}
  for (const name of Object.keys(device.stores))
    out[name] = await idb.within({ ...REPLICA, store: name }, "readonly", async s => {
      const keys = (await idb.done(s.getAllKeys())).filter(k => !theirs(k))
      return Promise.all(keys.map(async k => [k, encoded(await idb.done(s.get(k)))]))
    })
  return out
}

// Each store's log as the device holds it after the worker ran, read back through this build's core.
const heldNow = async (name: string): Promise<{ readonly heads: string[]; readonly since: string }> => {
  const rows = await idb.within(REPLICA, "readonly", async s => {
    const keys = await idb.done(s.getAllKeys())
    return Promise.all(keys.map(async k => [String(k), await idb.done(s.get(k))] as const))
  })
  const snapshot = rows.find(([k]) => k === `${name}/snapshot`)?.[1] as { bytes: Uint8Array } | undefined
  const frames = rows.filter(([k]) => k.startsWith(`${name}/log/`)).map(([, v]) => v as Uint8Array)
  const held =
    name === "lines" ? new core.Lines() : name === "topics" ? new core.Memberships() : name === "topic-aliases" ? new core.TopicAliases() : new core.Asks()
  held.load(snapshot?.bytes, replicalog.framed(frames))
  const reading = { heads: JSON.parse(held.heads()) as string[], since: held.since() }
  held.free()
  return reading
}

test("a device the engine before the pull machine kept is pulled as that engine pulled it: the same asks, rows and heads", async () => {
  const fake = fakeIndexedDB()
  await idb.within(REPLICA, "readonly", () => Promise.resolve())
  for (const [name, store] of Object.entries(device.stores))
    await idb.within({ ...REPLICA, store: name }, "readwrite", s =>
      Promise.all(store.rows.map(([k, v]) => idb.done(store.keyPath === null ? s.put(decoded(v), k) : s.put(decoded(v))))),
    )
  const chain = new Map(device.stores["chain"]?.rows.map(([k]) => [String(k), true]) ?? [])
  assert.deepEqual(["objects:own/lines", "objects:own/seen", "objects:own/acted"].filter(k => !chain.has(k)), [], "the recording holds every row of the chain store")

  const clock = Date.now
  Date.now = () => AT
  try {
    const said: string[] = []
    const serve = questions.serve(core, s => void said.push(JSON.stringify(s)))
    const ask = <K extends questions.Kind>(q: questions.Of<K>): Promise<questions.Answer<K>> => serve(q, () => Promise.resolve()) as Promise<questions.Answer<K>>
    await ask({ type: "Pull" })
    for (const name of Object.keys(recorded).filter(n => n.startsWith(CHAIN))) await ask({ type: "Exchange", chain: name.slice("chain/".length) })
    // What runs behind the answers (a prefetch, a landing's clean-up) settles as the earlier engine's had.
    await new Promise(done => setTimeout(done, 2000))

    assert.deepEqual([...new Set(asked.filter(p => !p.startsWith("/api/stores/lines/")))].sort(), [...new Set(earlier)].sort(), "the same asks, from the same frontiers")
    const now = await rowsNow()
    for (const [name, store] of Object.entries(after.stores)) assert.deepEqual(now[name], store.rows, `${name}: the same rows, byte for byte`)
    for (const [name, was] of Object.entries(stood)) assert.deepEqual(await heldNow(name), { heads: was.heads, since: was.since }, `${name}: the same heads`)
    const aside = [...fake.rows("suzatary", "replica").keys()].filter(k => k.startsWith("aside/") && !k.startsWith(`aside/${INBOX}`) && !k.startsWith(`aside/${CHAIN}`))
    assert.deepEqual(aside, [], "nothing set aside")
    assert.deepEqual(said.filter(s => /does not read|not kept|set aside|kept aside/.test(s) && !s.includes("store/inbox") && !s.includes("store/chain/")), [], "nothing said unread")
  } finally {
    Date.now = clock
  }
})
