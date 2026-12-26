// What this tab wrote to the lines, kept by the device until the box serves it back, in a row of the rows' store: a
// snapshot of another build and a reset of the lines drop the lines' log and never an own line. A database upgrade
// (`objects`) empties this store too, so a line the box has not served back is lost with it. Every rule of the
// own rows is the core's: their joins, the told set's keys and the trims.

import type { Rows } from "./objects"
import { alterRow, holdRow, heldRow, heldRows } from "./objects"
import data from "../algebra/data"
import lo from "../algebra/lo"
import idb from "../app/idb"
import d from "../wire/decoder"

export namespace ownlines {
  // The core's record of one own line or signature (`own_row::Record`).
  export type Kept = { readonly literal: string; readonly keys: Readonly<Record<string, string>>; readonly answer: unknown; readonly asked?: Asked | null }
  // What the page asked the tab to seal (the line's JSON, the instant, the actor), kept beside the first line it sealed.
  export type Asked = { readonly line: string; readonly at: string; readonly actor: string }
  // An ask the row keeps, named by the line it sealed.
  export type Ask = Asked & { readonly name: string }
  export type Row = { readonly records: readonly Kept[] }
  // A row that is a set of texts (`literals::Literals`).
  type Texts = { readonly literals: readonly string[] }

  // The core's rules of the rows (`core.ts`), each of a row and a JSON argument; each throws where they do not read.
  type Rule = (a: string, b: string) => string
  export type Rules = { readonly own_lines_join: Rule; readonly own_set_join: Rule; readonly own_seen_trim: Rule; readonly own_lines_let_go: Rule; readonly own_lines_asked: Rule }

  const NAME = "own/lines"

  const AskedOf = d.obj<Asked>({ line: d.str, at: d.str, actor: d.str })
  const RecordOf = d.obj<Kept>({ literal: d.str, keys: d.rec(d.str), answer: d.unknown, asked: d.optional(AskedOf) })
  const PLAIN: Pick<Rows<Row>, "parse" | "print"> = { parse: d.obj<Row>({ records: d.arr(RecordOf) }), print: r => r }
  const TEXTS: Pick<Rows<Texts>, "parse" | "print"> = { parse: d.obj<Texts>({ literals: d.arr(d.str) }), print: r => r }

  // The core's `f` of a row and an argument, read back as a row.
  const through = <A>(rows: Pick<Rows<A>, "parse">, f: Rule) => {
    const answer = d.json(rows.parse)
    return (a: A, b: unknown): A => {
      const read = answer(f(JSON.stringify(a), JSON.stringify(b)))
      if (read.type === "Error") throw new Error(`the core's answer of an own row: unexpected shape (${read.e})`)
      return read.v
    }
  }
  const joined = <A>(rows: Pick<Rows<A>, "parse" | "print">, join: Rule, nothing: A): Rows<A> => ({ ...rows, join: through(rows, join), nothing })

  const NOTHING: Row = { records: [] }
  const rowsOf = (rules: Rules): Rows<Row> => joined(PLAIN, rules.own_lines_join, NOTHING)
  const textsOf = (rules: Rules): Rows<Texts> => joined(TEXTS, rules.own_set_join, { literals: [] })

  // Every other tab of the device is told the row moved, never what moved: it reads the row itself, so a line sealed in a
  // tab closed before its hand-over is still handed over by another. A device that keeps nothing has no row to wake for.
  let made: BroadcastChannel | null | undefined
  const channel = (): BroadcastChannel | null => {
    if (made !== undefined) return made
    made = typeof BroadcastChannel === "undefined" || !idb.available() ? null : new BroadcastChannel(`rows/${NAME}`)
    // Node keeps a process alive while a channel is open; a page has no such thing to release.
    if (made !== null && "unref" in made && typeof made.unref === "function") made.unref()
    return made
  }

  // The records joined in, and the other tabs woken where the join moved the row: a record kept
  // again as it stood wakes nobody, so two tabs never wake each other over one line for ever.
  export const keep = async (rules: Rules, records: readonly Kept[]): Promise<lo.Settled<Row>> => {
    const rows = rowsOf(rules)
    const before = await heldRow(rows, NAME)
    const kept = await holdRow(rows, NAME, { records })
    if (kept.type === "Val" && !data.same(kept.v, before.type === "Held" ? rows.join(before.v, NOTHING) : NOTHING)) channel()?.postMessage(null)
    return kept
  }

  // `wake` run each time another tab keeps a line in the row.
  export const heard = (wake: () => void): void => {
    const heard = channel()
    if (heard !== null) heard.onmessage = () => wake()
  }

  export const kept = async (): Promise<lo.Settled<readonly Kept[]>> => {
    const row = await heldRow(PLAIN, NAME)
    return row.type === "Held" ? lo.val(row.v.records) : row.type === "Absent" ? lo.val([]) : lo.error(row.why)
  }

  // The told set (`told::Told`): the refusals and waits the person was told of, a row of its own beside the records, so
  // two tabs telling the same refusal keep it once.
  const SEEN = "own/seen"

  export const seen = async (rules: Rules, keys: readonly string[]): Promise<void> => {
    if (keys.length > 0) await holdRow(textsOf(rules), SEEN, { literals: keys })
  }

  export const told = async (): Promise<ReadonlySet<string>> => {
    const row = await heldRow(TEXTS, SEEN)
    return new Set(row.type === "Held" ? row.v.literals : [])
  }

  // The names of the refused lines whose words the person acted on: dismissed, or taken back into the composer. A row
  // of its own, a set as `own/seen` is; telling a refusal is one view of it and acting is what lets it go.
  const ACTED = "own/acted"

  // The person acted on the refusals of the own lines `names`: a join of names, which wakes the other tabs as a keep
  // does. It is never trimmed: a tab still holding a record another tab let go reads its name to hide it.
  export const acted = async (rules: Rules, names: readonly string[]): Promise<lo.Settled<null>> => {
    const done = await actedOn()
    if (names.every(n => done.has(n))) return lo.val(null)
    const kept = await holdRow(textsOf(rules), ACTED, { literals: names })
    if (kept.type === "Error") return kept
    channel()?.postMessage(null)
    return lo.val(null)
  }

  // How long a tab waits for the device's lock before it goes on alone: a holder frozen (a tab put to sleep mid-seal)
  // never lets it go, and a Send must not wait for it.
  export const LOCK_MS = 2000

  // `f` under the device's lock `name` where the browser has Web Locks (they reach workers). Where it has none, or the
  // lock is not granted within `ms`, `f` runs alone, and what it orders is this tab's alone: two tabs may seal two lines
  // that rest on nothing of each other. `f` waits for nothing but the device's rows, so the lock is never held across
  // the network.
  export const device = async <A>(name: string, f: () => Promise<A>, ms: number = LOCK_MS): Promise<A> => {
    if (typeof navigator === "undefined" || !("locks" in navigator)) return f()
    let ran = false
    const run = (): Promise<A> => ((ran = true), f())
    try {
      return await navigator.locks.request(`suzatary/${name}`, { signal: AbortSignal.timeout(ms) }, run)
    } catch (x: unknown) {
      if (ran) throw x
      return run()
    }
  }

  export const actedOn = async (): Promise<ReadonlySet<string>> => {
    const row = await heldRow(TEXTS, ACTED)
    return new Set(row.type === "Held" ? row.v.literals : [])
  }

  // What a tab's core is to the row: it takes the records and the acts the row holds, in that order and in one turn,
  // answering what to publish (`R`), and it alone says which records may go (`Lines.releasable`), since it alone knows
  // what rests on what: their prints, and the names of the refused ones among them, joined to the acted ones.
  export type Released = { readonly free: ReadonlySet<string>; readonly refused: readonly string[] }
  export type Core<R> = {
    readonly take: (records: readonly Kept[], acted: ReadonlySet<string>) => R
    readonly releasable: (told: ReadonlySet<string>) => Released
  }

  // The lock every read, decision and write of the row is made under.
  export const LOCK = NAME

  // A reading: what `core.take` answered, and why the acts' row does not read, if it does not (then no act is read).
  export type Reading<R> = { readonly taken: R; readonly acts: string | null }

  // READING: the row read into `core`, its records then the acts, or why the records do not read. The caller holds
  // the lock: a seal reads under its own, and `settle` under its. Both rows in one transaction, so an act kept between
  // two reads is never read without the records it was kept beside.
  export const read = async <R>(core: Core<R>): Promise<lo.Settled<Reading<R>>> => {
    const t0 = performance.now()
    const [records, done] = await heldRows({ rows: PLAIN, name: NAME }, { rows: TEXTS, name: ACTED })
    if (records.type === "Unreadable") return lo.error(records.why)
    const t1 = performance.now()
    const taken = core.take(records.type === "Held" ? records.v.records : [], new Set(done.type === "Held" ? done.v.literals : []))
    performance.measure("row:read", { start: t0, end: t1 })
    performance.measure("row:take", { start: t1, end: performance.now() })
    return lo.val({ taken, acts: done.type === "Unreadable" ? done.why : null })
  }

  // A settle: its reading, published whatever the cleanup did, and why the cleanup failed, if it did; what it did not let
  // go is let go at the next settle.
  export type Settling<R> = { readonly reading: lo.Settled<Reading<R>>; readonly cleanup: string | null }

  // SETTLING, whole under the device's lock: the row read into `core`, then the cleanup: `before` (the taken lines'
  // prints kept for reading), the refused names it lets go joined to the acted ones, and the records the core names let go. A
  // record another tab kept is in the core before it decides, so nothing a kept line rests on goes. The told set is
  // read beside the row, so the two device reads share one wait.
  export const settle = <R>(rules: Rules, core: Core<R>, before: () => Promise<void>): Promise<Settling<R>> =>
    device(LOCK, async () => {
      const [reading, seen] = await Promise.all([read(core), told()])
      if (reading.type === "Error") return { reading, cleanup: null }
      const cleanup = await letGo(rules, core, before, seen).catch((e: unknown) => lo.reason(e))
      return { reading, cleanup }
    })

  const letGo = async <R>(rules: Rules, core: Core<R>, before: () => Promise<void>, seen: ReadonlySet<string>): Promise<string | null> => {
    await before()
    const released = core.releasable(seen)
    if (released.refused.length > 0) {
      const kept = await holdRow(textsOf(rules), ACTED, { literals: released.refused })
      // Not let go unless joined to the acted ones: a tab still holding one unsent would post it again.
      if (kept.type === "Error") return `the refusals it lets go were not joined to the acted ones (${kept.e})`
    }
    const gone = await settled(rules, released.free)
    return gone.type === "Error" ? gone.e : null
  }

  // The records `free` names let go, and the told keys of records let go, which are read by nothing; nothing written
  // when it names none.
  export const settled = async (rules: Rules, free: ReadonlySet<string>): Promise<lo.Settled<null>> => {
    if (free.size === 0) return lo.val(null)
    const letGo = through(PLAIN, rules.own_lines_let_go)
    const trimmed = await alterRow(PLAIN, NAME, row => letGo(row, [...free]))
    const held = await kept()
    const trim = through(TEXTS, rules.own_seen_trim)
    if (held.type === "Val") await alterRow(TEXTS, SEEN, row => trim(row, { records: held.v }))
    return trimmed
  }

  // The asks the row keeps beside the lines `names`: each ask whose first line is one of them, read by the core, which
  // alone reads a record's print into its name.
  export const askedOf = (rules: Rules, records: readonly Kept[], names: readonly string[]): readonly Ask[] => {
    const read = d.json(d.arr(d.obj<Ask>({ name: d.str, line: d.str, at: d.str, actor: d.str })))(rules.own_lines_asked(JSON.stringify({ records }), JSON.stringify(names)))
    if (read.type === "Error") throw new Error(`the core's answer of the asks of an own row: unexpected shape (${read.e})`)
    return read.v
  }

  // The records a move of the own lines answered (its `delta`, UTF-8 JSON).
  const Moved = d.json(d.arr(RecordOf))
  export const ofDelta = (delta: Uint8Array): lo.Settled<readonly Kept[]> => Moved(new TextDecoder().decode(delta))
}
export default ownlines
