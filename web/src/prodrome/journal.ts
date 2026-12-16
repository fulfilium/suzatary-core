// The device's journal of decisions: what a person decided is kept in a database of its own before any store is read, and
// one idempotent settling of a store spells each kept decision into it. The database is not a replica's: no reset, epoch
// change or compaction of a store touches it, so a decision outlives anything that happens to a store.
//
// A row holds the decision, the store it is for and whether a try to spell it failed; where a decision stands is read off
// the store (`Seen`) by the core's `journal::reading`, never kept in the row. The journal knows no schema: a decision is
// the print the caller made, and the reason a try failed is the caller's own sum `W`.

import type replicasync from "./replicasync"
import { sha256Hex } from "./hash"
import idb from "../app/idb"
import d from "../wire/decoder"

export namespace journal {
  // Whether a try to spell the decision failed: since when (epoch milliseconds, of the first failure since the last
  // success) and how often.
  export type Tried<W> = { readonly type: "Untried" } | { readonly type: "Failed"; readonly why: W; readonly since: number; readonly tries: number }
  export type Row<S extends string, W> = { readonly store: S; readonly decision: string; readonly tried: Tried<W> }
  // A row with its key, the hash of the decision's print, so keeping a decision twice keeps it once.
  export type Entry<S extends string, W> = Row<S, W> & { readonly id: string }

  // What a store says of the object that spells a decision's event (`Objects::seen`).
  export type Seen =
    | { readonly type: "Nowhere" }
    | { readonly type: "Unsent"; readonly standing: replicasync.Standing }
    | { readonly type: "Taken" }
    | { readonly type: "Landed" }

  // Where a decision stands, as the core reads it from its row and `Seen` (`journal::reading`).
  export type Standing<W> =
    | { readonly type: "Kept" }
    | { readonly type: "Unmade"; readonly why: W; readonly since: number; readonly tries: number }
    | { readonly type: "Sending" }
    | { readonly type: "AwaitingTrust" }
    | { readonly type: "Refused"; readonly why: string }
    | { readonly type: "Taken" }
  export type Settling = "Spell" | "Wait" | "Drop"
  export type Reading<W> = { readonly standing: Standing<W>; readonly settling: Settling }

  export const tried = <W>(why: d.Decoder<W>): d.Decoder<Tried<W>> =>
    d.sum<Tried<W>, "type">("type", { Untried: {}, Failed: { why, since: d.num, tries: d.num } })

  export const reading = <W>(why: d.Decoder<W>): d.Decoder<Reading<W>> =>
    d.obj<Reading<W>>({
      standing: d.sum<Standing<W>, "type">("type", {
        Kept: {},
        Unmade: { why, since: d.num, tries: d.num },
        Sending: {},
        AwaitingTrust: {},
        Refused: { why: d.str },
        Taken: {},
      }),
      settling: d.oneOf<Settling>({ Spell: null, Wait: null, Drop: null }),
    })

  export const seen = (standing: d.Decoder<replicasync.Standing>): d.Decoder<Seen> =>
    d.sum<Seen, "type">("type", { Nowhere: {}, Unsent: { standing }, Taken: {}, Landed: {} })

  export type T<S extends string, W> = {
    // The decision kept for `store`, once: answers when the device holds it, throws where it could not keep it.
    readonly keep: (store: S, decision: string) => Promise<void>
    // Every row for `store`, in the order of their keys.
    readonly rows: (store: S) => Promise<readonly Entry<S, W>[]>
    readonly all: () => Promise<readonly Entry<S, W>[]>
    // The row `id` let go: the box holds it, the box refused it, or the person let it go.
    readonly drop: (id: string) => Promise<void>
    // The row `id` marked as failed to spell for `why`, at `now`; its first failure's `since` stays.
    readonly failed: (id: string, why: W, now: number) => Promise<void>
    // The row `id` marked as untried again: its decision was spelled, so an earlier failure is no longer what stands.
    readonly mended: (id: string) => Promise<void>
    // `f` is called after every change of the journal and every settling, so a report counts what stands now.
    readonly changed: (f: () => void) => void
    readonly notify: () => void
  }

  const Row = <S extends string, W>(store: d.Decoder<S>, why: d.Decoder<W>): d.Decoder<Row<S, W>> => d.obj<Row<S, W>>({ store, decision: d.str, tried: tried(why) })

  // Read whole or not at all: a row that does not read is said, never dropped here.
  const readRows = async <S extends string, W>(db: idb.Db, store: d.Decoder<S>, why: d.Decoder<W>, only: S | null): Promise<readonly Entry<S, W>[]> =>
    idb.within(db, "readonly", async s => {
      const keys = await idb.done(s.getAllKeys())
      const values = await idb.done(s.getAll())
      const decoded = values.map((v, i) => ({ id: String(keys[i]), row: Row(store, why)(v) }))
      const bad = decoded.find(r => r.row.type === "Error")
      if (bad !== undefined && bad.row.type === "Error") throw new Error(`the journal of decisions has a row that does not read (${bad.row.e})`)
      return decoded.flatMap(r => (r.row.type === "Val" && (only === null || r.row.v.store === only) ? [{ id: r.id, ...r.row.v }] : []))
    })

  // The journal in the database `db`, one object store of rows keyed by the hash of the decision's print.
  export const of = <S extends string, W>(db: idb.Db, store: d.Decoder<S>, why: d.Decoder<W>): T<S, W> => {
    const heard: (() => void)[] = []
    const notify = (): void => heard.forEach(f => f())
    return {
      keep: async (name, decision) => {
        const id = await sha256Hex(decision)
        const row: Row<S, W> = { store: name, decision, tried: { type: "Untried" } }
        // Added only where absent: a decision kept twice keeps its first try's failure.
        await idb.within(db, "readwrite", async s => {
          if ((await idb.done(s.count(id))) === 0) await idb.done(s.put(row, id))
        })
        notify()
      },
      rows: only => readRows(db, store, why, only),
      all: () => readRows(db, store, why, null),
      drop: async id => {
        await idb.within(db, "readwrite", s => idb.done(s.delete(id)))
        notify()
      },
      failed: async (id, reason, now) => {
        await idb.within(db, "readwrite", async s => {
          const row = Row(store, why)(await idb.done(s.get(id)))
          if (row.type === "Error") return
          const since = row.v.tried.type === "Failed" ? row.v.tried.since : now
          const tries = row.v.tried.type === "Failed" ? row.v.tried.tries + 1 : 1
          await idb.done(s.put({ ...row.v, tried: { type: "Failed", why: reason, since, tries } }, id))
        })
        notify()
      },
      mended: async id => {
        await idb.within(db, "readwrite", async s => {
          const row = Row(store, why)(await idb.done(s.get(id)))
          if (row.type === "Val") await idb.done(s.put({ ...row.v, tried: { type: "Untried" } }, id))
        })
        notify()
      },
      changed: f => void heard.push(f),
      notify,
    }
  }

  // What spelling a decision into its store came to: it is spelled, or why it could not be.
  export type Spelling<W> = { readonly type: "Spelled" } | { readonly type: "Failed"; readonly why: W }
  export type Observed<W> = { readonly type: "Seen"; readonly seen: Seen } | { readonly type: "Failed"; readonly why: W }

  // What a store lends its settling.
  export type Effects<S extends string, W> = {
    // `f` alone among the store's steps, so the reading it plans from is the one written over; none where the store has
    // not heard the box since it started over, which a settling waits for.
    readonly turn: <R>(f: () => Promise<R>) => Promise<R | null>
    readonly observe: (e: Entry<S, W>) => Observed<W>
    readonly reading: (tried: Tried<W>, seen: Seen) => Reading<W>
    // Never throws: a failure is the reason it came to.
    readonly spell: (e: Entry<S, W>) => Promise<Spelling<W>>
    readonly now: () => number
  }

  // Each decision kept for `store` read in the store's turn: one whose box copy landed or whose write the box refused is
  // let go, one no object spells is spelled, and a try that failed is marked so and tried again at the next settling.
  // Answers how many it spelled and how many still could not be made. Idempotent: an object that spells a decision is never
  // spelled again.
  export type Settled = { readonly spelled: number; readonly unmade: number }
  export const settle = async <S extends string, W>(j: T<S, W>, store: S, fx: Effects<S, W>): Promise<Settled> => {
    const entries = await j.rows(store)
    if (entries.length === 0) return { spelled: 0, unmade: 0 }
    let spelled = 0
    let unmade = 0
    await fx.turn(async () => {
      for (const e of entries) {
        const seen = fx.observe(e)
        if (seen.type === "Failed") {
          await j.failed(e.id, seen.why, fx.now())
          unmade += 1
          continue
        }
        switch (fx.reading(e.tried, seen.seen).settling) {
          case "Drop":
            await j.drop(e.id)
            break
          case "Wait":
            break
          case "Spell": {
            const made = await fx.spell(e)
            if (made.type === "Failed") {
              await j.failed(e.id, made.why, fx.now())
              unmade += 1
            } else {
              spelled += 1
              if (e.tried.type === "Failed") await j.mended(e.id)
            }
            break
          }
        }
      }
    })
    j.notify()
    return { spelled, unmade }
  }
}
export default journal
