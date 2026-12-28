// The hand-over of what this tab wrote (`written`), against a fake store and a fake box: only the rule's own refusal,
// in a receipt, is final; and a refusal is said with the person's words, once, before its record may go.

import { test } from "node:test"
import assert from "node:assert/strict"

import type { Core, Written } from "../src/stores/core"
import written from "../src/stores/written"
import http from "../src/wire/http"
import storereads from "../src/wire/storereads"
import signer from "../src/stores/signer"
import uploads from "../src/stores/uploads"
import { core } from "./core"
import { fakeIndexedDB } from "./fakeidb"
import { rng, chained } from "./gen"
import clock from "../src/algebra/clock"

// The real core: the table of what an answer that is no receipt means is its own (`receipt::Unreceipted`).

// A stopped hand-over arms a wake that goes on while posts fail; these never fire, so no test leaves a timer for node to wait on.
const INERT: clock.Timers = { now: () => Date.now(), set: () => 0, clear: () => {} }
const inert = <N extends string>(c: Core, entry: (name: N) => written.Entry, say: (why: string) => void, timers: clock.Timers = INERT): written.T<N> => written.of<N>(c, entry, say, () => {}, timers)

type Fake = { readonly store: Written; readonly calls: string[] }

// The lines' entry, posted to the lines' route and signed.
const lines = (e: Pick<written.Entry, "noun" | "store" | "stepped" | "told">): ((name: "lines") => written.Entry) => () => ({
  ...e,
  exclusive: f => f(),
  post: (literals, since, keys) => storereads.post("lines", literals, since, keys),
  signs: () => "Signs",
})

// A store holding `pieces` posts of one unsent line each, its refusals `refusals` (the core's JSON), each move it is asked for recorded.
const fake = (refusals: unknown[] = [], pieces = 1, waiting: unknown[] = []): Fake => {
  const calls: string[] = []
  const store = {
    unsigned: () => "[]",
    unsent: () => JSON.stringify(Array.from({ length: pieces }, (_, k) => [{ hash: String(k).repeat(64), turn: 0, literal: "Change(…)", keys: [], uploads: [] }])),
    since: () => "",
    answered: () => (calls.push("answered"), undefined),
    refuse: (_: string, why: string) => (calls.push(`refuse:${why}`), undefined),
    refusals: () => JSON.stringify(refusals),
    waiting: () => JSON.stringify(waiting),
    due: () => undefined,
    held_writes: () => "[]",
  } as unknown as Written
  return { store, calls }
}

test("an answer for later leaves every line unsent, refuses nothing, stops the hand-over, and is said once", async () => {
  for (const status of [400, 401, 403, 404, 405, 408, 409, 410, 415, 429]) {
    let posts = 0
    Object.assign(globalThis, { fetch: async () => (posts++, new Response(JSON.stringify({ error: `not yet (${status})` }), { status })) })
    const { store, calls } = fake([], 2)
    const said: string[] = []
    const writes = inert(core, lines({ noun: "line", store, stepped: async () => {} }), why => void said.push(why))
    await writes.handOver("lines")
    await writes.handOver("lines")
    assert.deepEqual(calls, [], `${status}: nothing answered, nothing refused`)
    assert.equal(posts, 2, `${status}: the first piece alone, at each hand-over`)
    assert.equal(said.length, 1, `${status}: said once`)
  }
})

test("a refusal of the post itself refuses its lines for good, as the rule's does, and the next piece goes", async () => {
  for (const status of [413, 422]) {
    let posts = 0
    Object.assign(globalThis, { fetch: async () => (posts++, new Response(JSON.stringify({ error: `never (${status})` }), { status })) })
    const { store, calls } = fake([], 2)
    const writes = inert(core, lines({ noun: "line", store, stepped: async () => {} }), () => {})
    await writes.handOver("lines")
    assert.deepEqual(calls, [`refuse:never (${status})`, `refuse:never (${status})`], `${status}: each piece refused`)
    assert.equal(posts, 2, `${status}: no piece holds back the next`)
  }
})

test("an answer that is no HTTP answer at all is no answer: nothing refused, nothing said", async () => {
  Object.assign(globalThis, { fetch: async () => Promise.reject(new TypeError("offline")) })
  const { store, calls } = fake([], 2)
  const said: string[] = []
  await inert(core, lines({ noun: "line", store, stepped: async () => {} }), why => void said.push(why)).handOver("lines")
  assert.deepEqual(calls, [])
  assert.deepEqual(said, [])
})

test("the core stops silently on exactly what http.unanswered reads as no answer: every error that is no ApiError, and every 5xx", () => {
  const thrown: unknown[] = [
    new TypeError("offline"),
    new DOMException("the read was cut", "AbortError"),
    new Error("receipts: unexpected shape"),
    "a string thrown by this tab's own code",
    ...Array.from({ length: 600 }, (_, status) => new http.ApiError(`status ${status}`, status)),
  ]
  for (const x of thrown) {
    const then = JSON.parse(new core.Telling().failed("line", x instanceof http.ApiError ? x.status : undefined, "why")) as { type: string; said?: string[] }
    assert.equal(then.type === "Stop" && then.said?.length === 0, http.unanswered(x), String(x))
  }
})

test("a refusal a load finds is said with the person's words, once, and marked seen", async () => {
  const refused = { hash: "b".repeat(64), kind: "Final", reason: "say something", literal: "Change(…said…)", words: "Is the permit due?", signature: false }
  const { store } = fake([refused])
  const seen: string[][] = []
  let told = new Set<string>()
  const said: string[] = []
  const writes = inert(
    core,
    lines({
      noun: "line",
      store,
      stepped: async () => {},
      told: { seen: async literals => void seen.push([...literals]), told: async () => told },
    }),
    why => void said.push(why),
  )
  await writes.said("lines")
  assert.equal(said.length, 1)
  assert.match(said[0] ?? "", /Is the permit due\?/, "the words, to copy")
  assert.deepEqual(seen, [[refused.literal]])
  told = new Set([refused.literal])
  await writes.said("lines")
  assert.equal(said.length, 1, "a refusal already said is not said again")
})

test("a post the box did not answer leaves every line unsent and says nothing: the next sync posts it", async () => {
  for (const status of [500, 502, 503]) {
    Object.assign(globalThis, { fetch: async () => new Response("", { status }) })
    const { store, calls } = fake()
    const said: string[] = []
    const writes = inert(core, lines({ noun: "line", store, stepped: async () => {} }), why => void said.push(why))
    await writes.handOver("lines")
    assert.deepEqual(calls, [], `${status}: nothing answered, nothing refused`)
    assert.deepEqual(said, [], `${status}: nothing said`)
  }
})

test("a line the box has not taken yet is said once in its rule's words, and told apart from a refusal", async () => {
  const waits = { hash: "c".repeat(64), reason: "it is dated 600 s ahead of the box's clock", literal: "Change(…ahead…)", words: "Is it due?", at: null, signature: false }
  const { store } = fake([], 1, [waits])
  const seen: string[] = []
  let told = new Set<string>()
  const said: string[] = []
  const writes = inert(
    core,
    lines({
      noun: "line",
      store,
      stepped: async () => {},
      told: { seen: async literals => void seen.push(...literals), told: async () => told },
    }),
    why => void said.push(why),
  )
  await writes.said("lines")
  assert.equal(said.length, 1)
  assert.match(said[0] ?? "", /has not taken a line yet: it is dated 600 s ahead/)
  assert.match(said[0] ?? "", /Is it due\?/, "the words, to copy")
  assert.deepEqual(seen, [core.told_waits(waits.literal)], "marked as told it waits, not as told it was refused")
  told = new Set(seen)
  await writes.said("lines")
  assert.equal(said.length, 1, "said once")
})

test("a signature refused or waiting with what it signs says nothing of its own: one sentence for one line", async () => {
  const line = { hash: "d".repeat(64), kind: "Final", reason: "say something", literal: "Change(…said…)", words: "Is it due?", signature: false }
  const signed = { hash: "e".repeat(64), kind: "Final", reason: "rests on dddddddddddd…, which this box refused", literal: "Signed(…)", words: null, signature: true }
  const waits = { ...line, hash: "f".repeat(64), literal: "Change(…ahead…)", reason: "it is dated 600 s ahead of the box's clock", at: null }
  const waitsSigned = { ...signed, hash: "0".repeat(64), literal: "Signed(…ahead…)", reason: "rests on ffffffffffff…, which this box has not taken yet, and waits with it", at: null }
  const { store } = fake([line, signed], 1, [waits, waitsSigned])
  const seen: string[] = []
  const said: string[] = []
  const writes = inert(
    core,
    lines({
      noun: "line",
      store,
      stepped: async () => {},
      told: { seen: async literals => void seen.push(...literals), told: async () => new Set(seen) },
    }),
    why => void said.push(why),
  )
  await writes.said("lines")
  assert.equal(said.length, 2, `one refusal and one wait, each said once: ${JSON.stringify(said)}`)
  assert.ok(!said.some(s => s.includes("dddddddddddd") || s.includes("ffffffffffff")), "no sentence for a signature")
  assert.deepEqual(
    [...seen].sort(),
    [line.literal, signed.literal, core.told_waits(waits.literal), core.told_waits(waitsSigned.literal)].sort(),
    "every record marked told, the signatures' too, so each may go",
  )
})

// A store of objects on a device: each event appends a change named by its index, a frame written is kept whole, a change
// is unsigned until a kept `Signed(<name>)` names it, and each signature the hand-over makes is recorded. A core prints a
// signature as `Signed(<name>)`.
const objects = (): { readonly store: Written & written.Appends; readonly kept: string[]; readonly signedLater: string[] } => {
  const kept: string[] = []
  const signedLater: string[] = []
  const names = (literals: readonly string[]): string[] => literals.filter(l => !l.startsWith("Signed(")).map(l => l.slice(0, 64))
  const store = {
    append: (events: string) => {
      const made = (JSON.parse(events) as string[]).map((e, k) => ({ hash: String(k + 1).repeat(64), literal: String(k + 1).repeat(64) + e }))
      return JSON.stringify({ names: made.map(m => m.hash), made })
    },
    writing: (literals: string) => new TextEncoder().encode(literals),
    unsigned: () => JSON.stringify(names(kept).filter(n => !kept.includes(`Signed(${n})`) && !signedLater.includes(`Signed(${n})`))),
    signed: (literal: string) => (signedLater.push(literal), { delta: new Uint8Array(), moved: "[]", free: () => {} }),
    unsent: () => "[]",
    since: () => "",
    refusals: () => "[]",
    waiting: () => "[]",
    due: () => undefined,
    held_writes: () => "[]",
  } as unknown as Written & written.Appends
  return { store, kept, signedLater }
}
const printing: Core = { ...core, signed: (object: string) => JSON.stringify({ hash: "9".repeat(64), text: `Signed(${object})` }) }
const entryOf = (store: Written) => (): written.Entry => ({ noun: "topic", store, exclusive: f => f(), stepped: async () => {}, post: storereads.post.bind(null, "topics"), signs: () => "Signs" })
// The device's key signs its first `ok` signatures and refuses every one after.
const signingOnly = (ok: number): (() => void) => {
  const real = crypto.subtle.sign.bind(crypto.subtle)
  let n = 0
  Object.defineProperty(crypto.subtle, "sign", {
    configurable: true,
    value: (...a: Parameters<SubtleCrypto["sign"]>) => (n++ < ok ? real(...a) : Promise.reject(new Error("the key is gone"))),
  })
  return () => void Reflect.deleteProperty(crypto.subtle, "sign")
}

test("an own write keeps its changes with every signature made before a failing one, in one frame, and the hand-over signs the rest", async () => {
  fakeIndexedDB()
  assert.equal((await signer.renew()).type, "Held")
  for (const ok of [0, 1, 2]) {
    const { store, kept, signedLater } = objects()
    const said: string[] = []
    const writes = inert(printing, entryOf(store), why => void said.push(why))
    const restore = signingOnly(ok)
    await writes.own("topics", written.appended(store, ["Added(a)", "Added(b)"]), async () => true, async frame => void kept.push(...(JSON.parse(new TextDecoder().decode(frame)) as string[])))
    restore()
    const changes = ["1".repeat(64), "2".repeat(64)]
    assert.deepEqual(kept, [...changes.map(c => c + (c[0] === "1" ? "Added(a)" : "Added(b)")), ...changes.slice(0, ok).map(c => `Signed(${c})`)], `${ok}: both changes and the signatures made, in one frame`)
    await writes.handOver("topics")
    assert.deepEqual(signedLater, changes.slice(ok).map(c => `Signed(${c})`), `${ok}: the hand-over signs what the write could not`)
  }
})

test("an own write whose frame the device does not keep throws, and holds nothing", async () => {
  fakeIndexedDB()
  await signer.renew()
  const { store } = objects()
  const writes = inert(printing, entryOf(store), () => {})
  await assert.rejects(writes.own("topics", written.appended(store, ["Added(a)"]), async () => true, async () => Promise.reject(new Error("the disk is full"))), /the disk is full/)
})

test("signing what the core holds never throws: a store or a key that throws at any step answers what was made before it", async () => {
  fakeIndexedDB()
  await signer.renew()
  for (const at of ["unsigned", "signed", "sign"] as const) {
    let made = 0
    const store = {
      unsigned: () => {
        if (at === "unsigned") throw new Error("unreadable")
        return JSON.stringify(["1".repeat(64), "2".repeat(64)])
      },
      signed: () => {
        if (at === "signed" && made === 1) throw new Error("not a signature")
        made++
        return { delta: new Uint8Array(), moved: "[]", free: () => {} }
      },
    } as unknown as Written
    const writes = inert(printing, entryOf(store), () => {})
    const restore = signingOnly(at === "sign" ? 1 : 2)
    const signed = await writes.signatures("topics")
    restore()
    assert.equal(signed.type, "Partly", at)
    assert.equal(signed.made.length, at === "unsigned" ? 0 : 1, `${at}: what was made before the throw`)
  }
})

// THE REFERENCE: what written.ts decided before the core did (release 2.1.325), kept as written then, with the status
// table it read (`receipt::Unreceipted::of`). The core's telling is held to it; never regenerate it from the core.
type Untaken = { hash: string; reason: string; literal: string | null; words: string | null; signature: boolean }
// The article the core now spells from the noun ("an act"); the reference said "a" before.
const a = (noun: string): string => `${/^[aeiou]/.test(noun) ? "an" : "a"} ${noun}`
const reference = (say: (why: string) => void) => {
  const toldHere = new Set<string>()
  const shapes = new Set<string>()
  const waits = (noun: string, w: Untaken): string =>
    `The box has not taken ${a(noun)} yet: ${w.reason}. It goes again with the next sync${w.words === null || w.words === "" ? "" : `. What you wrote: “${w.words}”`}`
  const sentence = (noun: string, r: Untaken): string =>
    `The box refused ${a(noun)}: ${r.reason}${r.words === null || r.words === "" ? "" : `. What you wrote: “${r.words}”`}`
  type Told = { seen: (literals: readonly string[]) => void; told: () => ReadonlySet<string> } | undefined
  const waited = (noun: string, waiting: readonly Untaken[], device: Told): void => {
    const told = device === undefined ? new Set<string>() : device.told()
    const key = (w: Untaken): string => core.told_waits(w.literal ?? w.hash)
    const fresh = waiting.filter(w => !told.has(key(w)) && !toldHere.has(key(w)))
    for (const w of fresh) {
      if (!w.signature) say(waits(noun, w))
      toldHere.add(key(w))
    }
    const marked = fresh.flatMap(w => (w.literal === null ? [] : [key(w)]))
    if (marked.length > 0) device?.seen(marked)
  }
  const tell = (noun: string, refusals: readonly Untaken[], device: Told): void => {
    for (const r of refusals) if (!r.signature) say(sentence(noun, r))
    device?.seen(refusals.flatMap(r => (r.literal === null ? [] : [r.literal])))
  }
  const unreceipted = (status: number | undefined): string =>
    status === undefined || status >= 500 ? "Unanswered" : status === 426 ? "Outdated" : status === 413 || status === 422 ? "Refused" : "Later"
  return {
    settled: (noun: string, before: readonly Untaken[], after: readonly Untaken[], waiting: readonly Untaken[], device: Told): void => {
      const had = new Set(before.map(r => r.hash))
      tell(noun, after.filter(r => !had.has(r.hash)), device)
      waited(noun, waiting, device)
    },
    loaded: (noun: string, refusals: readonly Untaken[], waiting: readonly Untaken[], device: NonNullable<Told>): void => {
      const told = device.told()
      tell(noun, refusals.filter(r => r.literal !== null && !told.has(r.literal)), device)
      waited(noun, waiting, device)
    },
    failed: (noun: string, status: number | undefined, why: string): "Stop" | "Refuse" => {
      switch (unreceipted(status)) {
        case "Unanswered":
          return "Stop"
        case "Outdated":
          say(`The box runs a newer build: reload, and this ${noun} goes with the next sync.`)
          return "Stop"
        case "Later":
          if (!shapes.has(why)) say(`The box did not take a post of this tab's writes yet: ${why}`)
          shapes.add(why)
          return "Stop"
        default:
          return "Refuse"
      }
    },
  }
}

// Writes of a store the device keeps a told set for (`line`) and one it does not (`topic`), in any order of events.
const SCRIPTS = 300
test("the core's telling says and marks exactly what written.ts did, over generated scripts of moves, loads and failures", () => {
  for (let seed = 1; seed <= SCRIPTS; seed++) {
    const r = rng(seed * 2654435761)
    const writes = (noun: string): Untaken[] =>
      Array.from({ length: 5 }, (_, k) => ({
        hash: String(k).repeat(64),
        reason: r.pick(["a rule", "it is dated 600 s ahead", "rests on 000000000000…"]),
        literal: noun === "line" ? `Change(${noun} ${k})` : null,
        words: r.pick([null, "", "Is it due?"]),
        signature: r.bool(0.3),
      }))
    const some = (all: readonly Untaken[]): Untaken[] => all.filter(() => r.bool()).map(w => ({ ...w, reason: r.pick([w.reason, "another rule"]) }))
    const said: { old: string[]; now: string[] } = { old: [], now: [] }
    const device = { old: new Set<string>(), now: new Set<string>() }
    const old = reference(why => void said.old.push(why))
    const telling = new core.Telling()
    const now = (told: string): void => {
      const t = JSON.parse(told) as { said: string[]; seen: string[] }
      said.now.push(...t.said)
      for (const s of t.seen) device.now.add(s)
    }
    const kept = { seen: (ls: readonly string[]) => ls.forEach(l => device.old.add(l)), told: () => new Set(device.old) }
    for (let step = 0; step < 12; step++) {
      const noun = r.pick(["line", "topic"])
      const all = writes(noun)
      const memory = noun === "line" ? kept : undefined
      const told = noun === "line" ? JSON.stringify([...device.now]) : undefined
      switch (r.int(3)) {
        case 0: {
          const [before, after, waiting] = [some(all), some(all), some(all)]
          old.settled(noun, before, after, waiting, memory)
          now(telling.settled(noun, JSON.stringify(before), JSON.stringify(after), JSON.stringify(waiting), told))
          break
        }
        case 1: {
          if (noun !== "line") break
          const [refused, waiting] = [some(all), some(all)]
          old.loaded(noun, refused, waiting, kept)
          now(telling.loaded(noun, JSON.stringify(refused), JSON.stringify(waiting), JSON.stringify([...device.now])))
          break
        }
        case 2: {
          const status = r.pick([undefined, 400, 401, 404, 409, 413, 422, 426, 429, 500, 503])
          const why = r.pick(["not yet", "not trusted", "too big"])
          const then = JSON.parse(telling.failed(noun, status, why)) as { type: "Stop"; said: string[] } | { type: "Refuse" }
          if (then.type === "Stop") said.now.push(...then.said)
          assert.equal(then.type, old.failed(noun, status, why), `seed ${seed}, step ${step}`)
          break
        }
      }
      assert.deepEqual(said.now, said.old, `seed ${seed}, step ${step}: said`)
      assert.deepEqual([...device.now].sort(), [...device.old].sort(), `seed ${seed}, step ${step}: marked told`)
    }
  }
})

// The box takes a line only once it holds the files the line names, so a post never meets "later" for its own upload: each
// file the device holds a row for is put first, a file the box withholds refuses its line and posts nothing, and a put that
// does not reach the box stops the hand-over before any post. Over generated worlds of files and the lines naming them,
// handed over twice, the second after the box is reachable again.
const FILES = ["a", "b", "c", "d"].map(c => c.repeat(64))
type Fate = "Held" | "Owed" | "Sensitive" | "Unreachable"
const UPLOAD_SCRIPTS = Number(process.env["SUZATARY_UPLOAD_CASES"] ?? 300)
test("a line naming files reaches the box only after their puts, and a withheld file posts nothing", async () => {
  for (let seed = 1; seed <= UPLOAD_SCRIPTS; seed++) {
    fakeIndexedDB()
    const r = rng(seed * 2654435761)
    const fates = new Map<string, Fate>(FILES.map(id => [id, r.pick<Fate>(["Held", "Owed", "Sensitive", "Unreachable"])]))
    const boxHolds = new Set(FILES.filter(id => fates.get(id) === "Held"))
    for (const id of FILES) if (fates.get(id) !== "Held") await uploads.hold(id, new Uint8Array([1, 2, 3]))
    const lines = Array.from({ length: 1 + r.int(3) }, (_, k) => ({ hash: String(k + 1).repeat(64), names: FILES.filter(() => r.bool(0.4)) }))
    let reachable = false
    let later = 0
    const posted: string[] = []
    const refused: string[] = []
    const puts: string[] = []
    Object.assign(globalThis, {
      fetch: async (input: unknown) => {
        const id = String(input).split("/").pop() ?? ""
        const fate = fates.get(id)
        if (fate === "Unreachable" && !reachable) throw new TypeError("offline")
        puts.push(id)
        if (fate === "Sensitive") return new Response(JSON.stringify({ kind: "sensitive", why: "names an identity number", folder: "/Private" }))
        boxHolds.add(id)
        return new Response(JSON.stringify({ kind: "kept", file: { id, media_type: "image/png", name: "", private: "" }, attachment: {} }))
      },
    })
    const done = new Set<string>()
    const store = {
      unsigned: () => "[]",
      unsent: () => JSON.stringify(lines.filter(l => !done.has(l.hash)).map(l => [{ hash: l.hash, turn: 0, literal: `Change(${l.hash.slice(0, 1)})`, keys: [], uploads: l.names }])),
      since: () => "",
      answered: () => undefined,
      refuse: (posted: string) => {
        for (const [n] of JSON.parse(posted) as [string, number][]) (refused.push(n), done.add(n))
      },
      refusals: () => "[]",
      waiting: () => "[]",
      due: () => undefined,
      held_writes: () => "[]",
    } as unknown as Written
    const entry = (): written.Entry => ({
      noun: "line",
      store,
      exclusive: f => f(),
      stepped: async () => {},
      ready: uploads.ready,
      signs: () => "Signs",
      post: async literals => {
        const line = lines.find(l => literals[0]?.includes(`(${l.hash.slice(0, 1)})`))
        if (line === undefined) throw new Error("a post of no line")
        if (line.names.some(id => !boxHolds.has(id))) {
          later++
          throw new http.ApiError("no upload on the box yet", 409)
        }
        posted.push(line.hash)
        done.add(line.hash)
        return {} as never
      },
    })
    const writes = inert(core, entry, () => {})
    await writes.handOver("lines")
    reachable = true
    await writes.handOver("lines")
    const at = `seed ${seed}`
    assert.equal(later, 0, `${at}: no post met a file the box did not hold`)
    for (const line of lines) {
      const withheld = line.names.some(id => fates.get(id) === "Sensitive")
      assert.equal(posted.includes(line.hash), !withheld, `${at}: a line is posted unless a file it names is withheld`)
      assert.equal(refused.includes(line.hash), withheld, `${at}: a line naming a withheld file is refused, never posted`)
    }
  }
})

test("a hand-over the box did not answer is posted again by itself, for every store, at a growing pace", async () => {
  type Task = { at: number; k: () => void }
  let now = 1_000_000
  const tasks = new Map<number, Task>()
  let made = 0
  const timers: clock.Timers = {
    now: () => now,
    set: (k, ms) => (tasks.set(++made, { at: now + ms, k }), made),
    clear: h => void tasks.delete(h),
  }
  // The clock moves to the soonest wake and runs it, then the promises it started.
  const next = async (): Promise<number> => {
    const [id, soonest] = [...tasks].sort(([, a], [, b]) => a.at - b.at)[0] ?? []
    assert.ok(id !== undefined && soonest !== undefined, "a wake is armed")
    const waited = Math.max(0, soonest.at - now)
    now = Math.max(now, soonest.at)
    tasks.delete(id)
    soonest.k()
    await chained()
    return waited
  }
  const real = globalThis.fetch
  const posted: string[] = []
  Object.assign(globalThis, { fetch: async (url: string) => (posted.push(url), Promise.reject(new TypeError("offline"))) })
  try {
    const entry = lines({ noun: "line", store: fake().store, stepped: async () => {} })
    const writes = written.of<"lines" | "asks">(core, () => entry("lines"), () => {}, () => {}, timers)
    for (const name of ["lines", "asks"] as const) await writes.handOver(name)
    assert.equal(posted.length, 2, "one post for each store")
    const waits: number[] = []
    for (let round = 0; round < 4; round++) waits.push(await next())
    assert.ok(posted.length >= 6, `the stores are posted again with no hand-over asked for: ${posted.length}`)
    const sorted = [...waits].sort((a, b) => a - b)
    assert.ok(sorted.at(-1)! > sorted[0]!, `the wait grows: ${waits.join(",")}`)
  } finally {
    Object.assign(globalThis, { fetch: real })
  }
})

// A tab whose box refuses every line for now: what it holds unsent is set, and what it posted since the last time is read
// once the store's move is heard and what that starts has ended.
const refusedForNow = () => {
  const line = (name: string, turn = 0) => [{ hash: name.repeat(64), turn, literal: `${name}${turn}`, keys: [], uploads: [] }]
  const posts: string[] = []
  let unsent: ReturnType<typeof line>[] = []
  Object.assign(globalThis, {
    fetch: async (_: string, init: RequestInit) => (posts.push(...JSON.parse(String(init.body)).objects), new Response(JSON.stringify({ error: "not yet" }), { status: 409 })),
  })
  const store = { ...fake().store, unsent: () => JSON.stringify(unsent) } as Written
  const writes = inert(core, lines({ noun: "line", store, stepped: async () => {} }), () => {})
  const posted = (): string[] => posts.splice(0)
  const heard = async (): Promise<string[]> => (void writes.heard("lines"), await new Promise(done => setTimeout(done, 5)), posted())
  return { line, holds: (...ls: ReturnType<typeof line>[]) => void (unsent = ls), writes, posted, heard }
}

test("a line another tab kept is handed over here whoever read it in, once", async () => {
  const { line, holds, writes, heard } = refusedForNow()
  holds(line("a"))
  await writes.handOver("lines")
  assert.deepEqual(await heard(), ["a0"], "the hand-over's own post, and no other for the same line over the same side")
  holds(line("b"), line("a"))
  assert.deepEqual(await heard(), ["b0"], "a new line is posted, and the box's refusal for now stops the rest")
  assert.deepEqual(await heard(), [], "once")
  holds(line("a"))
  assert.deepEqual(await heard(), [], "fewer lines are no new line")
  holds(line("a", 1))
  assert.deepEqual(await heard(), ["a1"], "a line the person sent again is a new writing")
})

test("a page that handed over no line yet hands over the one another tab kept", async () => {
  const { line, holds, heard } = refusedForNow()
  assert.deepEqual(await heard(), [], "nothing waits")
  holds(line("a"))
  assert.deepEqual(await heard(), ["a0"])
  assert.deepEqual(await heard(), [], "once")
})

test("a line is posted once whichever comes first, its move or its writer's hand-over", async () => {
  const { line, holds, writes, posted, heard } = refusedForNow()
  holds(line("a"))
  const own = writes.handOver("lines")
  assert.deepEqual(await heard(), ["a0"], "the move told while the hand-over is under way")
  await own
  holds(line("b"))
  void writes.heard("lines")
  await writes.heard("lines")
  assert.deepEqual(posted(), ["b0"], "the send after the move waits for its post")
})

test("a line the box refused for now is posted again when the box's side moves, and only then", async () => {
  let posts = 0
  let since = "one"
  let unsent = true
  Object.assign(globalThis, { fetch: async () => (posts++, new Response(JSON.stringify({ error: "not yet" }), { status: 409 })) })
  const store = { ...fake().store, since: () => since, unsent: () => (unsent ? fake().store.unsent() : "[]") } as Written
  const writes = inert(core, lines({ noun: "line", store, stepped: async () => {} }), () => {})
  // What a landing starts has ended once a macrotask has run.
  const heard = async (): Promise<number> => (void writes.heard("lines"), await new Promise(done => setTimeout(done, 5)), posts)
  await writes.handOver("lines")
  assert.equal(await heard(), 1, "the box said nothing new")
  since = "two"
  assert.equal(await heard(), 2, "the box answered something")
  assert.equal(await heard(), 2, "once for each move")
  since = "three"
  unsent = false
  assert.equal(await heard(), 2, "nothing waits")
})
