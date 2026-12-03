// Typst's HTML on this device, the box's tabulation synced by union: each key the box's own, named by the core both run
// (a function's name and its source's `memo::name`), so a kept copy is never stale. The worker's table and the device's
// rows may each drop any entry, least recently used first; a key the box answers twice, differently, is a finding,
// told to the box and dropped. ⚠️ Each row of an answer block records the keys whose words it copies (`Lines.copies`),
// and the device keeps it only while the core still holds one of them with its line (`Lines.kept`), and only of this
// build's functions: a block of erased or resealed words is written by no join and swept by the compaction after the
// purge.

import table from "../algebra/table"
import idb from "./idb"
import http from "../wire/http"
import { BLOCKS, REPLICA } from "../stores/objects"
import type { Core } from "../stores/core"
import type { Recorded } from "../stores/core"
import { evictedBy, functionsOf } from "../stores/core"
import type { BlockCopied, BlockRender } from "../wire/generated/wire"

export namespace rendered {
  export type Pair = readonly [table.Key, string]
  // A block's HTML and the slots whose words it copies, as the box answered them.
  export type Copy = readonly [table.Key, string, BlockCopied]
  export type Row = { key: string; html: string; bytes: number; used: number; seals: readonly string[] }

  // A todo's markup: it copies no slot's words, and the core keeps a block of any template but the answer's whatever a
  // purge forgets.
  export const unslotted = (ps: readonly Pair[]): Copy[] => ps.map(([k, html]): Copy => [k, html, { type: "NoSlot" }])
  export type Meta = Omit<Row, "html" | "seals">
  export type Usage = { count: number; bytes: number }

  export const BUDGET = 20 * 1024 * 1024
  const KEPT = 2048

  const ours = (fs: ReadonlySet<string>) => (k: table.Key): boolean => fs.has(table.fnOf(k))

  // A monoid under combine; none is its identity.
  export const none: Usage = { count: 0, bytes: 0 }
  export const combine = (...us: Usage[]): Usage =>
    us.reduce((a, b) => ({ count: a.count + b.count, bytes: a.bytes + b.bytes }), none)
  export const usageOf = (ms: readonly Meta[]): Usage => combine(...ms.map(m => ({ count: 1, bytes: m.bytes })))

  // UTF-16 code units, twice over: what the string costs in memory, near enough to what the store charges.
  const bytesOf = (html: string) => html.length * 2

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

  export const memory = (fs: ReadonlySet<string>, t: table.Table<string> = table.of(table.lru(KEPT))): Store => ({
    get: ks => Promise.resolve(ks.map(k => table.hit(t.get(k)) ?? null)),
    join: cs => Promise.resolve(t.join(cs.filter(([k]) => ours(fs)(k)).map(([k, html]): Pair => [k, html]))),
    usage: () => Promise.resolve(usageOf(t.pairs().map(([key, html]) => ({ key, bytes: bytesOf(html), used: 0 })))),
  })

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

  // `through` for many at once, in one read and one write of the device. A failed ask is null.
  export const throughAll = async (
    store: Store,
    asks: readonly { readonly k: table.Key | null; readonly ask: () => Promise<BlockRender> }[],
  ): Promise<(string | null)[]> => {
    const keyed = asks.flatMap(a => (a.k === null ? [] : [a.k]))
    const read = await store.get(keyed)
    const held = new Map(keyed.map((k, i) => [k, read[i] ?? null]))
    type Answered = { readonly html: string; readonly join: Copy | null } | null
    const answered: Answered[] = asks.map(a => {
      const was = a.k === null ? null : (held.get(a.k) ?? null)
      return was === null ? null : { html: was, join: null }
    })
    const misses = asks.flatMap((_, i) => (answered[i] === null ? [i] : []))
    const next = async (): Promise<void> => {
      for (let i = misses.shift(); i !== undefined; i = misses.shift()) {
        answered[i] = await asks[i]!.ask().then(
          (r): Answered => ({ html: r.html, join: [r.key, r.html, r.copied] }),
          () => null,
        )
      }
    }
    await Promise.all(Array.from({ length: Math.min(http.atOnce(ASKING), misses.length) }, next))
    const joins = answered.flatMap(a => (a === null || a.join === null ? [] : [a.join]))
    if (joins.length > 0) await store.join(joins)
    return answered.map(a => a?.html ?? null)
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
  const metas = async (s: IDBObjectStore): Promise<Meta[]> => (await rows(s)).map(({ key, bytes, used }) => ({ key, bytes, used }))

  export type Effects = {
    readonly budget: number
    readonly now: () => number
    readonly own: ReadonlySet<string>
    readonly admit: Admit
    // The keys to let go so the rest fit the budget, by the core's order (`blocks_evicted`).
    readonly evicted: (ms: readonly Meta[], budget: number) => readonly string[]
  }

  // The worker's table over the device's rows. A row and a joined value that differ are a finding: the row goes and the
  // table holds both, answering neither.
  const indexed = (fx: Effects, t: table.Table<string> = table.of(table.lru(KEPT))): Device => {
    const mine = ours(fx.own)
    // The rows of `ks`, read and marked used in one transaction: a miss, or a store that does not answer, is null.
    const read = (ks: readonly table.Key[]): Promise<(string | null)[]> =>
      within(
        "readwrite",
        s => {
          const at = fx.now()
          return Promise.all(
            ks.map(async k => {
              const row = rowOf(await idb.done(s.get(k)))
              if (row === null) return null
              await idb.done(s.put({ ...row, used: at }))
              return row.html
            }),
          )
        },
        ks.map(() => null),
      )
    // `cs` the core keeps joined into the rows with their records, in one transaction with the replicas, so it is decided
    // against every frame on the device; `Behind` where another tab wrote one this tab has not taken. A row joined again
    // records the union: the same HTML copies the words of every slot that landed or drew it. A device that keeps nothing
    // answers `null`.
    const joinOnce = (cs: readonly Copy[]): Promise<table.Key[] | "Behind" | null> =>
      idb
        .withBeside(BLOCKS, [REPLICA], "readwrite", async (s, [replica]): Promise<table.Key[] | "Behind"> => {
          if (replica === undefined) throw new Error("a join spans the blocks and the replicas")
          const recorded = await fx.admit.copies(cs.map(([key, , copied]) => ({ key, copied })), replica)
          if (recorded === "Behind") return "Behind"
          const seals = new Map(recorded.map(r => [r.key, r.seals]))
          const live = cs.flatMap(([k, html]): Pair[] => (seals.has(k) ? [[k, html]] : []))
          const at = fx.now()
          const inTab = t.join(live)
          const rows = await Promise.all(live.map(async ([k]) => rowOf(await idb.done(s.get(k)))))
          const disagree = live.flatMap(([k, html], i) => {
            const row = rows[i]
            return row !== null && row !== undefined && row.html !== html ? [((): Pair => [k, row.html])()] : []
          })
          t.join(disagree)
          const found = new Set([...inTab, ...disagree.map(([k]) => k)])
          const same = (i: number, html: string, record: readonly string[]): boolean => {
            const row = rows[i]
            return row !== null && row !== undefined && row.html === html && row.seals.length === record.length && row.seals.every(x => record.includes(x))
          }
          await Promise.all(
            live.flatMap(([k, html], i): Promise<unknown>[] => {
              if (found.has(k)) return [idb.done(s.delete(k))]
              const record = [...new Set([...(rows[i]?.seals ?? []), ...(seals.get(k) ?? [])])].sort()
              return same(i, html, record) ? [] : [idb.done(s.put({ key: k, html, bytes: bytesOf(html), used: at, seals: record } satisfies Row))]
            }),
          )
          await Promise.all(fx.evicted(await metas(s), fx.budget).map(key => idb.done(s.delete(key))))
          return [...found]
        })
        .catch(() => null)
    return {
      get: async ks => {
        const held = ks.map(k => t.get(k))
        const misses = ks.filter((_, i) => held[i]!.type === "Miss")
        const found = misses.length === 0 ? [] : await read(misses)
        const byKey = new Map(misses.map((k, i) => [k, found[i] ?? null]))
        return ks.map((k, i) => {
          const l = held[i]!
          if (l.type !== "Miss") return table.hit(l) ?? null
          const html = byKey.get(k) ?? null
          if (html !== null) t.insert(k, html)
          return html
        })
      },
      join: async given => {
        const cs = given.filter(([k]) => mine(k))
        if (cs.length === 0) return []
        const first = await joinOnce(cs)
        const done = first === "Behind" ? await fx.admit.behind().then(() => joinOnce(cs)) : first
        // A device that keeps nothing: the table is the only copy.
        return done === "Behind" ? [] : (done ?? t.join(cs.map(([k, html]): Pair => [k, html])))
      },
      swept: async s => {
        const held = (await rows(s)).map(({ key, seals }) => ({ key, seals }))
        const keep = new Set(fx.admit.kept(held.filter(r => mine(r.key))))
        const gone = held.map(r => r.key).filter(k => !keep.has(k))
        gone.forEach(k => t.remove(k))
        return gone
      },
      usage: () => within("readonly", async s => usageOf(await metas(s)), none),
    }
  }

  let found: (k: table.Key) => void = k => console.warn(`rendered: the box answered ${k} twice, differently`)
  // Who hears a finding: the beacon, once it is installed.
  export const hear = (f: (k: table.Key) => void): void => void (found = f)

  // The device's rows, made once by each tab's worker (`questions.serve`), of the functions its core keeps blocks of.
  export const device = (core: Core, admit: Admit): Device =>
    indexed({ budget: BUDGET, now: Date.now, own: functionsOf(core), admit, evicted: (ms, budget) => evictedBy(core, ms, budget) })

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
