// Typst's HTML on this device, the box's tabulation synced by union under keys the core names. The core's `Blocks`
// (`app/wasm/src/memo.rs`) decides what is kept: which key the table lets go, which key the box answered twice differently
// (a finding, told to the box and dropped), and which row a write or a sweep touches. This file reads and writes the
// device's rows as it is told, and asks the box.

import type table from "../algebra/table"
import idb from "./idb"
import http from "../wire/http"
import { BLOCKS, REPLICA } from "../stores/objects"
import type { Core } from "../stores/core"
import type { Recorded } from "../stores/core"
import { answeredBy, askedOf, heldBy, loadedInto, sweptBy } from "../stores/core"
import type { OnTable, Blocks } from "../stores/core"
import type { BlockCopied, BlockRender } from "../wire/generated/wire"

export namespace rendered {
  export type Pair = readonly [table.Key, string]
  // A block's HTML and the slots whose words it copies, as the box answered them.
  export type Copy = readonly [table.Key, string, BlockCopied]
  export type Row = { key: string; html: string; bytes: number; used: number; seals: readonly string[] }

  // A todo's markup: it copies no slot's words, and the core keeps a block of any template but the answer's whatever a
  // purge forgets.
  export const unslotted = (ps: readonly Pair[]): Copy[] => ps.map(([k, html]): Copy => [k, html, { type: "NoSlot" }])
  export type Usage = { count: number; bytes: number }

  export const BUDGET = 20 * 1024 * 1024

  // A monoid under combine; none is its identity.
  export const none: Usage = { count: 0, bytes: 0 }
  export const combine = (...us: Usage[]): Usage =>
    us.reduce((a, b) => ({ count: a.count + b.count, bytes: a.bytes + b.bytes }), none)
  export const usageOf = (ms: readonly Pick<Row, "bytes">[]): Usage => combine(...ms.map(m => ({ count: 1, bytes: m.bytes })))

  // A key holding one value answers it; a miss or a finding answers null. A join answers the findings it made.
  export type Store = {
    get: (ks: readonly table.Key[]) => Promise<(string | null)[]>
    join: (copies: readonly Copy[]) => Promise<table.Key[]>
    usage: () => Promise<Usage>
  }

  // The worker's store: also what a compaction sweeps of the rows in `s`, those of another build's function and those
  // whose record the core no longer keeps, let go from the table too.
  export type Device = Store & { readonly swept: (s: IDBObjectStore) => Promise<table.Key[]> }

  // Of the copies asked, those the core keeps, with their records, asked in the join's transaction with the replicas'
  // store `s`; or `Behind`, where another tab wrote what this tab's core has not taken, which `behind` takes. `kept`: of
  // the rows' records, the keys the core keeps.
  export type Admit = {
    readonly copies: (cs: readonly { readonly key: table.Key; readonly copied: BlockCopied }[], s: IDBObjectStore) => Promise<readonly Recorded[] | "Behind">
    readonly kept: (rows: readonly Recorded[]) => readonly table.Key[]
    readonly behind: () => Promise<void>
  }

  // The value kept under `k`, or the box's answer, joined under the key the box names it by.
  export const through = async (store: Store, k: table.Key | null, ask: () => Promise<BlockRender>): Promise<string> => {
    const [kept] = k === null ? [null] : await store.get([k])
    if (kept !== null && kept !== undefined) return kept
    const answered = await ask()
    await store.join([[answered.key, answered.html, answered.copied]])
    return answered.html
  }

  // How many of the box's answers `throughAll` waits on at once: as many as a browser asks one host over HTTP/1.1, and
  // over HTTP/2 a first screen's blocks in two or three rounds of the network's latency.
  const ASKING: http.AtOnce = { h1: 6, multiplexed: 32 }

  // What the box said of a block: its HTML, a final refusal (a 4xx), or nothing decided (no answer, or a 5xx).
  export type Asked = { readonly type: "Drawn"; readonly html: string } | { readonly type: "Refused" } | { readonly type: "Unanswered" }

  type Answered = { readonly asked: Asked; readonly join: Copy | null }

  // The asks of the box on their way, by key, until the batch that made each has written its answers to the device. A
  // second batch asking for a key meets the first's ask and makes none, so a block is asked of the box once however many
  // readings of the page want it at once.
  const flying = new Map<table.Key, Promise<Answered>>()

  // `through` for many at once, in one read and one write of the device.
  export const throughAll = async (
    store: Store,
    asks: readonly { readonly k: table.Key | null; readonly ask: () => Promise<BlockRender> }[],
  ): Promise<Asked[]> => {
    const keyed = asks.flatMap(a => (a.k === null ? [] : [a.k]))
    const read = await store.get(keyed)
    const held = new Map(keyed.map((k, i) => [k, read[i] ?? null]))
    const answered: Answered[] = asks.map(a => {
      const was = a.k === null ? null : (held.get(a.k) ?? null)
      return { asked: was === null ? { type: "Unanswered" } : { type: "Drawn", html: was }, join: null }
    })
    const misses = asks.flatMap((_, i) => (answered[i]!.asked.type === "Unanswered" ? [i] : []))
    const mine: table.Key[] = []
    const asking = (a: (typeof asks)[number]): Promise<Answered> => {
      const flown = a.k === null ? undefined : flying.get(a.k)
      if (flown !== undefined) return flown
      const made = a.ask().then(
        (r): Answered => ({ asked: { type: "Drawn", html: r.html }, join: [r.key, r.html, r.copied] }),
        (e): Answered => ({ asked: { type: http.unanswered(e) ? "Unanswered" : "Refused" }, join: null }),
      )
      if (a.k !== null) (flying.set(a.k, made), mine.push(a.k))
      return made
    }
    const next = async (): Promise<void> => {
      for (let i = misses.shift(); i !== undefined; i = misses.shift()) answered[i] = await asking(asks[i]!)
    }
    try {
      await Promise.all(Array.from({ length: Math.min(http.atOnce(ASKING), misses.length) }, next))
      const joins = answered.flatMap(a => (a.join === null ? [] : [a.join]))
      if (joins.length > 0) await store.join(joins)
    } finally {
      mine.forEach(k => flying.delete(k))
    }
    return answered.map(a => a.asked)
  }

  // The database earlier builds kept blocks in: nothing opens it, and a wipe deletes it.
  export const DB = "suzatary-rendered"

  // A stored row, read once here. A row a build before records kept has no `seals`: it records no key, so the next
  // sweep lets its answer block go.
  const rowOf = (v: unknown): Row | null =>
    typeof v === "object" &&
    v !== null &&
    "key" in v &&
    "html" in v &&
    "bytes" in v &&
    "used" in v &&
    typeof v.key === "string" &&
    typeof v.html === "string" &&
    typeof v.bytes === "number" &&
    typeof v.used === "number"
      ? {
          key: v.key,
          html: v.html,
          bytes: v.bytes,
          used: v.used,
          seals: "seals" in v && Array.isArray(v.seals) ? v.seals.filter((x): x is string => typeof x === "string") : [],
        }
      : null

  // Any failure (no IndexedDB, a private window, an evicted store) is a miss.
  const within = <T>(mode: IDBTransactionMode, work: (s: IDBObjectStore) => Promise<T>, miss: T): Promise<T> =>
    idb.within(BLOCKS, mode, work).catch(() => miss)

  const rows = (s: IDBObjectStore): Promise<Row[]> =>
    new Promise((ok, no) => {
      const out: Row[] = []
      const r = s.openCursor()
      r.onsuccess = () => {
        const c = r.result
        if (c === null) return ok(out)
        const row = rowOf(c.value)
        if (row !== null) out.push(row)
        c.continue()
      }
      r.onerror = () => no(new Error(String(r.error)))
    })

  export type Effects = {
    readonly budget: number
    readonly now: () => number
    readonly blocks: Blocks
    readonly admit: Admit
  }

  // What each key answers, once the device's rows have answered the table's gaps.
  const answerOf = (a: OnTable, read: ReadonlyMap<string, string | null>): string | null => {
    switch (a.type) {
      case "Held":
        return a.html
      case "Gap":
        return read.get(a.key) ?? null
      case "Disputed":
        return null
    }
  }

  const indexed = (fx: Effects): Device => {
    // The rows of `ks`: a miss, or a store that does not answer, is null.
    const read = (ks: readonly table.Key[]): Promise<(string | null)[]> =>
      within("readonly", s => Promise.all(ks.map(async k => rowOf(await idb.done(s.get(k)))?.html ?? null)), ks.map(() => null))
    // The rows of `ks` marked used: the stamp a join's plan reads, which no answer waits for.
    const touch = (ks: readonly table.Key[]): Promise<void> =>
      within(
        "readwrite",
        async s => {
          const at = fx.now()
          await Promise.all(
            ks.map(async k => {
              const row = rowOf(await idb.done(s.get(k)))
              if (row !== null) await idb.done(s.put({ ...row, used: at }))
            }),
          )
        },
        undefined,
      )
    // `cs` joined into the rows in one transaction with the replicas, so the core decides it against every frame on the
    // device; `Behind` where another tab wrote one this tab has not taken. A device that keeps nothing answers `null`.
    const joinOnce = (cs: readonly Copy[]): Promise<table.Key[] | "Behind" | null> =>
      idb
        .withBeside(BLOCKS, [REPLICA], "readwrite", async (s, [replica]): Promise<table.Key[] | "Behind"> => {
          if (replica === undefined) throw new Error("a join spans the blocks and the replicas")
          const recorded = await fx.admit.copies(cs.map(([key, , copied]) => ({ key, copied })), replica)
          if (recorded === "Behind") return "Behind"
          const held = await rows(s)
          const named = new Set(cs.map(([k]) => k))
          const plan = answeredBy(fx.blocks, {
            answers: cs.map(([key, html]) => ({ key, html })),
            recorded,
            rows: held.map(({ key, bytes, used, seals }) => ({ key, bytes, used, seals })),
            stored: held.filter(r => named.has(r.key)).map(({ key, html }) => ({ key, html })),
            now: fx.now(),
            budget: fx.budget,
          })
          await Promise.all(
            plan.does.map(x =>
              x.type === "Put"
                ? idb.done(s.put({ key: x.key, html: x.html, bytes: x.bytes, used: x.used, seals: x.seals } satisfies Row))
                : idb.done(s.delete(x.key)),
            ),
          )
          return plan.found
        })
        .catch(() => null)
    return {
      get: async ks => {
        const asked = askedOf(fx.blocks, ks)
        const gaps = asked.flatMap(a => (a.type === "Gap" ? [a.key] : []))
        const found = gaps.length === 0 ? [] : await read(gaps)
        const seen = gaps.filter((_, i) => found[i] !== null)
        if (seen.length > 0) void touch(seen)
        const byKey = new Map(gaps.map((k, i) => [k, found[i] ?? null]))
        loadedInto(fx.blocks, [...byKey].flatMap(([key, html]) => (html === null ? [] : [{ key, html }])))
        return asked.map(a => answerOf(a, byKey))
      },
      join: async cs => {
        if (cs.length === 0) return []
        const first = await joinOnce(cs)
        const done = first === "Behind" ? await fx.admit.behind().then(() => joinOnce(cs)) : first
        // A device that keeps nothing: the table is the only copy.
        return done === "Behind" ? [] : (done ?? heldBy(fx.blocks, cs.map(([key, html]) => ({ key, html }))))
      },
      swept: async s => {
        const held = (await rows(s)).map(({ key, seals }) => ({ key, seals }))
        return sweptBy(fx.blocks, held.map(r => r.key), fx.admit.kept(held))
      },
      usage: () => within("readonly", async s => usageOf(await rows(s)), none),
    }
  }

  let found: (k: table.Key) => void = k => console.warn(`rendered: the box answered ${k} twice, differently`)
  // Who hears a finding: the beacon, once it is installed.
  export const hear = (f: (k: table.Key) => void): void => void (found = f)

  // The device's rows, made once by each tab's worker (`questions.serve`), of the functions its core keeps blocks of.
  export const device = (core: Core, admit: Admit): Device =>
    indexed({ budget: BUDGET, now: Date.now, blocks: new core.Blocks(), admit })

  export type Asking = {
    readonly get: (ks: readonly table.Key[]) => Promise<(string | null)[]>
    readonly join: (copies: readonly Copy[]) => Promise<table.Key[]>
    readonly usage: () => Promise<Usage>
  }

  // The page's blocks: the worker's, asked for each draw. The page keeps none, so an erasure the worker swept is gone
  // from every page at its next draw.
  export const viaWorker = (ask: Asking): Store => ({
    get: ks => ask.get(ks).catch(() => ks.map(() => null)),
    join: async cs => {
      const findings = await ask.join(cs).catch(() => [])
      findings.forEach(found)
      return findings
    },
    usage: () => ask.usage().catch(() => none),
  })

}
export default rendered
