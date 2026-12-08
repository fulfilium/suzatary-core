// A store's content on this device: each object's literal by its name, taken only when its bytes hash to that name,
// kept in the device's store and handed to the core's worker, which reads it. Which prints are held is the reader's to
// answer (`lacking`): nothing here records what was handed over.

import d from "../wire/decoder"
import idb from "../app/idb"
import lo from "../algebra/lo"
import phases from "./phases"
import { measure } from "../prosopon/measure"
import { sha256Hex } from "./hash"

// A store's content fetch, decided by the core's machine (`replica::fetch`, `app/wasm/src/fetches.rs`): each event a
// method, each answering its effects as JSON; `atOnce` is how many answers may be out.
export interface Fetches {
  readonly most_names: number
  readonly most_bytes: number
  begin: (lane: string, nodes: string, lacking: string, atOnce: number) => string
  read: (read: number, held: string, atOnce: number) => string
  read_failed: (read: number, atOnce: number) => string
  answered: (ask: number, atOnce: number) => string
  failed: (ask: number, atOnce: number) => string
  shown: (on: boolean, atOnce: number) => string
  free: () => void
}

export namespace content {
  // Who asks, first to last: a conversation a page opens, the whole store behind it, or a prefetch ahead of any page.
  export type Lane = "First" | "Behind" | "Ahead"

  // The box's answer to an ask: one object per name asked, in the order asked, its literal or, for an object no key the
  // reader holds opens, its husk.
  export type Object = { readonly held: "literal"; readonly hash: string; readonly literal: string } | { readonly held: "husk"; readonly hash: string; readonly husk: string }
  export type Answered = { readonly objects: readonly Object[] }

  // What the fetch reads of a node: its name and the size the box answers it in.
  export type Named = { readonly hash: string; readonly size: number }

  export type Effects = {
    readonly ask: (hashes: readonly string[]) => Promise<Answered>
    // The bytes a page's fetch will ask the box for, said once as it starts; then each batch's bytes as it comes or is
    // lost. A prefetch says none of them.
    readonly asked: (bytes: number) => void
    readonly came: (bytes: number) => void
    readonly lost: (bytes: number) => void
    // How many answers may be out at once, asked as each goes out.
    readonly atOnce: () => number
    // Those of `names` whose print the reader does not hold.
    readonly lacking: (names: readonly string[]) => ReadonlySet<string>
    // Literals the reader lacks, handed to it; it settles once the reader has them.
    readonly held: (rows: readonly Admitted[]) => Promise<void>
    // The husks the box answered for lines no key the reader holds opens, handed to it to check and keep in their place.
    readonly husked: (husks: readonly Husk[]) => Promise<void>
  }

  export type Fetcher<N extends Named> = {
    // The content of `nodes` held; rejects when an answer their names were in did not come or was not kept.
    readonly fetch: (lane: Lane, nodes: readonly N[]) => Promise<void>
    // The same fetch begun; settles once what the device keeps of the names it began reading is held, the rest coming
    // from the box behind it.
    readonly local: (lane: Lane, nodes: readonly N[]) => Promise<void>
    // The page was shown or hidden: a prefetch sends nothing while it is hidden, and what it held back goes once shown.
    readonly shown: (on: boolean) => void
  }

  export type Row = { readonly hash: string; readonly literal: string }
  // Not checked against its name, which it does not hash to: the reader checks it against the line's node.
  export type Husk = { readonly hash: string; readonly husk: string }

  // A literal known to hash to its name: `admit` checked it, or the device's store held it, which keeps only what `admit`
  // took. Only this module holds the symbol, so nothing else makes one, and a reader may hold it without hashing again.
  const ADMITTED: unique symbol = Symbol("admitted")
  export type Admitted = { readonly [ADMITTED]: Row }
  const admitted = (r: Row): Admitted => ({ [ADMITTED]: r })
  export const rowOf = (a: Admitted): Row => a[ADMITTED]

  // An answer's objects, each for the name asked for in the same place: a literal checked against it, a husk left to the
  // reader; one that is not refuses the answer.
  export type Answer = { readonly literals: readonly Admitted[]; readonly husks: readonly Husk[] }
  export const admit = async (asked: readonly string[], answer: Answered): Promise<lo.Settled<Answer>> => {
    if (answer.objects.length !== asked.length) return lo.error(`the box answered ${answer.objects.length} objects for ${asked.length} names`)
    const hashed = await Promise.all(answer.objects.map(o => (o.held === "literal" ? sha256Hex(o.literal) : Promise.resolve(o.hash))))
    const wrong = asked.filter((name, i) => hashed[i] !== name || answer.objects[i]?.hash !== name)
    if (wrong.length > 0) return lo.error(`the box's bytes for ${wrong.join(", ")} are not what those names hash to`)
    return lo.val({
      literals: answer.objects.flatMap(o => (o.held === "literal" ? [admitted({ hash: o.hash, literal: o.literal })] : [])),
      husks: answer.objects.flatMap(o => (o.held === "husk" ? [{ hash: o.hash, husk: o.husk }] : [])),
    })
  }

  // The rows the reader lacks handed to it in runs of at most an answer's bytes, so no one message holds the thread long.
  const take = async (fx: Effects, bounds: Fetches, rows: readonly Admitted[]): Promise<void> => {
    const lacking = fx.lacking(rows.map(r => rowOf(r).hash))
    let run: Admitted[] = []
    let bytes = 0
    for (const r of rows.filter(r => lacking.has(rowOf(r).hash))) {
      const size = rowOf(r).literal.length
      if (run.length > 0 && (run.length === bounds.most_names || bytes + size > bounds.most_bytes)) {
        await fx.held(run)
        run = []
        bytes = 0
      }
      run.push(r)
      bytes += size
    }
    if (run.length > 0) await fx.held(run)
  }

  // What the device's store holds of `names`, read in one transaction over one opened database, as the lane asks: a
  // prefetch (`Ahead`) the names present, from the keys of the range they span, and no rows; the rest of the store
  // (`Behind`) the rows of that range, which holds most of the store; a conversation's or the stream's lines
  // (`First`) each row by name, since a scan of the range costs the store's size (0.2 s of keys for 61 names among
  // 17,396) where a read by name costs the names'. A row is a literal, or `{husk}` for a line the box answered as its
  // husk. A store that does not open holds nothing.
  type Stored = { readonly present: readonly string[]; readonly answer: Answer }
  const NONE: Stored = { present: [], answer: { literals: [], husks: [] } }
  const stored = async (at: idb.Db, lane: Lane, names: readonly string[]): Promise<Stored> => {
    const wanted = [...new Set(names)].sort()
    const [first, last] = [wanted[0], wanted[wanted.length - 1]]
    if (first === undefined || last === undefined || !idb.available()) return NONE
    const spelled = new Set(wanted)
    const rows = (hashes: readonly IDBValidKey[], values: readonly unknown[]): Stored => {
      const literals: Admitted[] = []
      const husks: Husk[] = []
      hashes.forEach((hash, i) => {
        const v = values[i]
        if (typeof hash !== "string" || !spelled.has(hash)) return
        if (typeof v === "string") literals.push(admitted({ hash, literal: v }))
        else if (typeof v === "object" && v !== null && "husk" in v && typeof v.husk === "string") husks.push({ hash, husk: v.husk })
      })
      return { present: [...literals.map(r => rowOf(r).hash), ...husks.map(h => h.hash)], answer: { literals, husks } }
    }
    const range = IDBKeyRange.bound(first, last)
    return idb
      .within(at, "readonly", async (s): Promise<Stored> => {
        switch (lane) {
          case "Ahead":
            return { ...NONE, present: (await idb.done(s.getAllKeys(range))).filter((k): k is string => typeof k === "string" && spelled.has(k)) }
          case "Behind":
            return rows(...(await Promise.all([idb.done(s.getAllKeys(range)), idb.done(s.getAll(range))])))
          case "First":
            return rows(wanted, await Promise.all(wanted.map(k => idb.done(s.get(k)))))
        }
      })
      .catch(() => NONE)
  }

  // What an answer brought, kept in the device's store; a prefetch's goes there alone, so the reader holds only what a
  // reading loaded, its husks as its literals.
  const keep = async (at: idb.Db, fx: Effects, bounds: Fetches, lane: Lane, answer: Answer): Promise<void> => {
    if (idb.available() && answer.literals.length + answer.husks.length > 0)
      await idb.within(at, "readwrite", s =>
        Promise.all([
          ...answer.literals.map(rowOf).map(r => idb.done(s.put(r.literal, r.hash))),
          ...answer.husks.map(h => idb.done(s.put({ husk: h.husk }, h.hash))),
        ]),
      )
    if (lane !== "Ahead") await taken(fx, bounds, answer)
  }

  const taken = async (fx: Effects, bounds: Fetches, answer: Answer): Promise<void> => {
    await take(fx, bounds, answer.literals)
    if (answer.husks.length > 0) await fx.husked(answer.husks)
  }

  // The machine's effects (`fetches.rs`).
  type Effect =
    | { readonly type: "Read"; readonly read: number; readonly lane: Lane; readonly names: readonly string[] }
    | { readonly type: "Ask"; readonly ask: number; readonly lane: Lane; readonly names: readonly string[] }
    | { readonly type: "Bar"; readonly bar: "Asked" | "Came" | "Lost"; readonly bytes: number }
    | { readonly type: "Settle"; readonly names: readonly string[]; readonly came: boolean }
  const LANE = d.oneOf<Lane>({ First: null, Behind: null, Ahead: null })
  const NAMES = d.arr(d.str)
  const EffectsOf = d.json(
    d.arr(
      d.sum<Effect, "type">("type", {
        Read: { read: d.num, lane: LANE, names: NAMES },
        Ask: { ask: d.num, lane: LANE, names: NAMES },
        Bar: { bar: d.oneOf({ Asked: null, Came: null, Lost: null }), bytes: d.num },
        Settle: { names: NAMES, came: d.bool },
      }),
    ),
  )

  // One name a fetch waits on, until the machine settles it.
  type Wait = { readonly done: Promise<void>; readonly come: () => void; readonly fail: (e: unknown) => void }

  const wait = (): Wait => {
    let come = (): void => {}
    let fail = (_: unknown): void => {}
    const done = new Promise<void>((ok, no) => ((come = ok), (fail = no)))
    // Its failure is each fetch's that waits on it; one already failed by another name is not a second failure.
    done.catch(() => {})
    return { done, come, fail }
  }

  // The content of the nodes it is given held, what the device keeps read first and the rest asked of the box. Which
  // name is read, asked, sent in which answer and settled when is the core's machine's (`replica::fetch`); this performs
  // its effects and reports how each ended. A read or an answer that failed fails the names it settles with its error.
  // The content is kept in `at`; `written` is when a node's object was written, or null for structure, which the whole
  // store fetches first.
  export const fetcher = <N extends Named>(machine: Fetches, at: idb.Db, fx: Effects, written: (n: N) => string | null): Fetcher<N> => {
    const waits = new Map<string, Wait>()
    // Each read out, settled once its end is stepped.
    const reads = new Map<number, () => void>()

    const step = (said: string, e?: unknown): void => {
      const effects = EffectsOf(said)
      if (effects.type === "Error") throw new Error(`the content fetch's effects: ${effects.e}`)
      for (const f of effects.v) perform(f, e)
    }

    const perform = (f: Effect, e: unknown): void => {
      switch (f.type) {
        case "Read":
          return void read(f.read, f.lane, f.names)
        case "Ask":
          return void send(f.ask, f.lane, f.names)
        case "Bar":
          return (f.bar === "Asked" ? fx.asked : f.bar === "Came" ? fx.came : fx.lost)(f.bytes)
        case "Settle":
          for (const n of f.names) {
            if (f.came) waits.get(n)?.come()
            else waits.get(n)?.fail(e)
            waits.delete(n)
          }
          return
      }
    }

    const send = async (ask: number, lane: Lane, names: readonly string[]): Promise<void> => {
      try {
        const answer = await fx.ask(names)
        const start = performance.now()
        const rows = await admit(names, answer)
        measure("content:admit", start, { lane, names: names.length })
        if (rows.type === "Error") throw new Error(rows.e)
        const kept = performance.now()
        await keep(at, fx, machine, lane, rows.v)
        measure("content:kept", kept, { lane })
      } catch (e: unknown) {
        return step(machine.failed(ask, fx.atOnce()), e)
      }
      step(machine.answered(ask, fx.atOnce()))
    }

    // What the device holds of `names` taken in (a prefetch's only counted), then the read's end stepped.
    const read = async (id: number, lane: Lane, names: readonly string[]): Promise<void> => {
      try {
        const found = await stored(at, lane, names)
        phases.mark(`content ${lane} read`)
        await taken(fx, machine, found.answer)
        phases.mark(`content ${lane} held`)
        step(machine.read(id, JSON.stringify(found.present), fx.atOnce()))
      } catch (e: unknown) {
        step(machine.read_failed(id, fx.atOnce()), e)
      } finally {
        reads.get(id)?.()
        reads.delete(id)
      }
    }

    const begin = (lane: Lane, nodes: readonly N[]): { readonly device: Promise<void>; readonly all: Promise<void> } => {
      const missing = fx.lacking(nodes.map(n => n.hash))
      const lacking = nodes.filter(n => missing.has(n.hash))
      for (const n of lacking) if (!waits.has(n.hash)) waits.set(n.hash, wait())
      const all = Promise.all(lacking.flatMap(n => waits.get(n.hash)?.done ?? [])).then(() => undefined)
      const given = nodes.map(n => ({ name: n.hash, size: n.size, at: written(n) }))
      const said = EffectsOf(machine.begin(lane, JSON.stringify(given), JSON.stringify([...missing]), fx.atOnce()))
      if (said.type === "Error") throw new Error(`the content fetch's effects: ${said.e}`)
      const reading = said.v.flatMap(f => (f.type === "Read" ? [f.read] : []))
      const device = Promise.all(reading.map(id => new Promise<void>(done => reads.set(id, done)))).then(() => undefined)
      for (const f of said.v) perform(f, undefined)
      return { device, all }
    }

    const local = (lane: Lane, nodes: readonly N[]): Promise<void> => {
      const begun = begin(lane, nodes)
      begun.all.catch(() => {})
      return begun.device
    }

    return { fetch: (lane, nodes) => begin(lane, nodes).all, local, shown: on => step(machine.shown(on, fx.atOnce())) }
  }

  // The nodes a reading lacks, each lane's own: what a fetch asks for.
  export type Lacks<N extends Named> = readonly (readonly [Lane, readonly N[]])[]

  // `then` run once `lacking` names nothing, in the same turn as the check that found it so. Until then each round
  // fetches what it names, every lane at once, and asks again. Rejects as a fetch does: the caller says what it lacks.
  export const until = async <N extends Named, A>(fetcher: Fetcher<N>, lacking: () => Lacks<N>, then: () => A): Promise<A> => {
    for (;;) {
      const asks = lacking().filter(([, nodes]) => nodes.length > 0)
      if (asks.length === 0) return then()
      await Promise.all(asks.map(([lane, nodes]) => fetcher.fetch(lane, nodes)))
    }
  }

  // The prints of lines this device wrote and the box took, kept as a fetch of them would have kept them: the device
  // holds them already, so nothing fetches them, and a later load reads them from here once its own record is let go.
  export const keepOwn = async (at: idb.Db, rows: readonly { readonly hash: string; readonly literal: string }[]): Promise<void> => {
    if (!idb.available() || rows.length === 0) return
    await idb.within(at, "readwrite", s => Promise.all(rows.map(r => idb.done(s.put(r.literal, r.hash)))))
  }

  // A store's claim on the device's content rows: the names it keeps, and the prints its reader holds.
  export type Owner = {
    // Whether the store's skeleton is heard, so that the names it keeps are the whole of what it keeps.
    readonly heard: () => boolean
    readonly names: () => Promise<ReadonlySet<string>>
    readonly held: () => readonly string[]
    readonly letGo: (names: readonly string[]) => Promise<void>
  }

  // Every row no owner keeps dropped, on the device and from each reader: content of an object no skeleton names is read
  // by nothing. Nothing is dropped until every owner has heard the box, since one that has not names nothing and its
  // rows are not garbage.
  export const keepOnly = async (at: idb.Db, owners: readonly Owner[]): Promise<lo.Settled<null>> => {
    if (!owners.every(o => o.heard())) return lo.val(null)
    const named = new Set((await Promise.all(owners.map(o => o.names()))).flatMap(n => [...n]))
    for (const o of owners) {
      const gone = o.held().filter(n => !named.has(n))
      if (gone.length > 0) await o.letGo(gone)
    }
    if (!idb.available()) return lo.val(null)
    return idb
      .within(at, "readwrite", async s => {
        const keys = await idb.done(s.getAllKeys())
        await Promise.all(keys.flatMap(k => (typeof k === "string" && !named.has(k) ? [idb.done(s.delete(k))] : [])))
        return lo.val(null)
      })
      .catch((e: unknown) => lo.error(lo.reason(e)))
  }
}
export default content
