// The device's journal of decisions: kept in a database of its own before any store is read, so no reset or compaction of a
// store touches it, and spelled into the store by one idempotent settling. A row holds the decision, its store and whether a
// try to spell it failed; where it stands is read off the store (`Seen`) by the core's `journal::reading`. It knows no
// schema: a decision is the caller's print, and the reason a try failed is the caller's sum `W`.

import type replicasync from "./replicasync"
import { sha256Hex } from "./hash"
import data from "../algebra/data"
import idb from "../app/idb"
import d from "../wire/decoder"

export namespace journal {
  // `since` is the first failure since the last success, in epoch milliseconds.
  type Tried<W> = { readonly type: "Untried" } | { readonly type: "Failed"; readonly why: W; readonly since: number; readonly tries: number }
  // A hold keeps a decision from being spelled until `at`, in epoch milliseconds: the person may still let it go.
  export type Hold = { readonly type: "Free" } | { readonly type: "Until"; readonly at: number }
  // An event a decision was spelled as, beside the name of the object that holds it.
  export type Spelt = { readonly event: string; readonly name: string }
  // `serial` orders the rows as they were kept. `spelled` is written before the objects it names are kept, so a try cut
  // short between the two is seen as `Nowhere` and spelled again.
  type Row<S, W> = { readonly serial: number; readonly store: S; readonly decision: string; readonly tried: Tried<W>; readonly hold: Hold; readonly spelled: readonly Spelt[] }
  // `id` is the hash of the decision's print, so a decision kept twice is kept once.
  export type Entry<S, W> = Row<S, W> & { readonly id: string }

  export type Seen =
    | { readonly type: "Nowhere" }
    | { readonly type: "Unsent"; readonly standing: replicasync.Standing }
    | { readonly type: "Taken" }
    | { readonly type: "Landed" }

  export type Standing<W> =
    | { readonly type: "Held"; readonly until: number }
    | { readonly type: "Kept" }
    | { readonly type: "Unmade"; readonly why: W; readonly since: number; readonly tries: number }
    | { readonly type: "Sending" }
    | { readonly type: "AwaitingTrust" }
    | { readonly type: "Refused"; readonly why: string }
    | { readonly type: "Taken" }
  type Settling = "Spell" | "Wait" | "Drop"
  export type Reading<W> = { readonly standing: Standing<W>; readonly settling: Settling }

  const hold: d.Decoder<Hold> = d.sum<Hold, "type">("type", { Free: {}, Until: { at: d.num } })

  const tried = <W>(why: d.Decoder<W>): d.Decoder<Tried<W>> =>
    d.sum<Tried<W>, "type">("type", { Untried: {}, Failed: { why, since: d.num, tries: d.num } })

  export const reading = <W>(why: d.Decoder<W>): d.Decoder<Reading<W>> =>
    d.obj<Reading<W>>({
      standing: d.sum<Standing<W>, "type">("type", {
        Held: { until: d.num },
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

  type T<S, W> = {
    // The decision kept for `store`, once: answers its row's id when the device holds it, throws where it could not keep it.
    readonly keep: (store: S, decision: string, hold: Hold) => Promise<string>
    // Every row for `store`, in the order they were kept.
    readonly rows: (store: S) => Promise<readonly Entry<S, W>[]>
    readonly all: () => Promise<readonly Entry<S, W>[]>
    // The hold of each row `which` takes ended at once: what was held is spelled at the next settling. Answers the
    // stores that held it.
    readonly release: (which: (e: Entry<S, W>) => boolean) => Promise<readonly S[]>
    // `f` is called with each store whose hold ends, as it ends.
    readonly due: (f: (store: S) => void) => void
    // The row `id` let go: the box holds it, or the person let it go or answered the card again.
    readonly drop: (id: string) => Promise<void>
    // The row `id` let go only while no object of it is named; whether it went.
    readonly letGo: (id: string) => Promise<boolean>
    // What the row `id` is spelled as, written before the objects are kept; whether the row still stands.
    readonly named: (id: string, spelled: readonly Spelt[]) => Promise<boolean>
    // The row `id` marked as failed to spell for `why`, at `now`; its first failure's `since` stays.
    readonly failed: (id: string, why: W, now: number) => Promise<void>
    // The row `id` marked as untried again: its decision was spelled, so an earlier failure is no longer what stands.
    readonly mended: (id: string) => Promise<void>
    // `f` is called after every change of the journal and every settling, so a report counts what stands now.
    readonly changed: (f: () => void) => void
    readonly notify: () => void
  }

  const Row = <S, W>(store: d.Decoder<S>, why: d.Decoder<W>): d.Decoder<Row<S, W>> =>
    d.obj<Row<S, W>>({ serial: d.num, store, decision: d.str, tried: tried(why), hold, spelled: d.arr(d.obj<Spelt>({ event: d.str, name: d.str })) })

  // Read whole or not at all: a row that does not read is said, never dropped here.
  const readRows = async <S, W>(db: idb.Db, store: d.Decoder<S>, why: d.Decoder<W>, only: S | null): Promise<readonly Entry<S, W>[]> =>
    idb.within(db, "readonly", async s => {
      const keys = await idb.done(s.getAllKeys())
      const values = await idb.done(s.getAll())
      const decoded = values.map((v, i) => ({ id: String(keys[i]), row: Row(store, why)(v) }))
      const bad = decoded.find(r => r.row.type === "Error")
      if (bad !== undefined && bad.row.type === "Error") throw new Error(`the journal of decisions has a row that does not read (${bad.row.e})`)
      return decoded
        .flatMap(r => (r.row.type === "Val" && (only === null || data.same(r.row.v.store, only)) ? [{ id: r.id, ...r.row.v }] : []))
        .sort((a, b) => a.serial - b.serial)
    })

  // Each store of `all` once.
  const each = <S>(all: readonly S[]): readonly S[] => all.filter((s, i) => all.findIndex(t => data.same(s, t)) === i)

  // The journal in the database `db`, one object store of rows keyed by the hash of the decision's print.
  export const of = <S, W>(db: idb.Db, store: d.Decoder<S>, why: d.Decoder<W>, now: () => number): T<S, W> => {
    const heard: (() => void)[] = []
    const ended: ((store: S) => void)[] = []
    // One timer, for the earliest hold still to end: every change of the journal sets it again.
    let timer: ReturnType<typeof setTimeout> | null = null
    const arm = (): void => {
      void readRows(db, store, why, null).then(rows => {
        if (timer !== null) clearTimeout(timer)
        timer = null
        const ends = rows.flatMap(e => (e.hold.type === "Until" && e.hold.at > now() ? [{ store: e.store, at: e.hold.at }] : []))
        if (ends.length === 0) return
        const first = Math.min(...ends.map(e => e.at))
        timer = setTimeout(() => {
          for (const s of each(ends.filter(e => e.at === first).map(e => e.store))) ended.forEach(f => f(s))
          arm()
        }, first - now())
      }, () => {})
    }
    const notify = (): void => {
      heard.forEach(f => f())
      arm()
    }
    return {
      keep: async (name, decision, hold) => {
        const id = await sha256Hex(decision)
        // Added only where absent: a decision kept twice keeps its first place and its first try's failure.
        await idb.within(db, "readwrite", async s => {
          if ((await idb.done(s.count(id))) > 0) return
          const last = (await idb.done(s.getAll())).reduce((most: number, v: unknown) => {
            const row = Row(store, why)(v)
            return row.type === "Val" ? Math.max(most, row.v.serial) : most
          }, 0)
          const row: Row<S, W> = { serial: last + 1, store: name, decision, tried: { type: "Untried" }, hold, spelled: [] }
          await idb.done(s.put(row, id))
        })
        notify()
        return id
      },
      rows: only => readRows(db, store, why, only),
      all: () => readRows(db, store, why, null),
      release: async which => {
        const held: S[] = []
        await idb.within(db, "readwrite", async s => {
          const keys = await idb.done(s.getAllKeys())
          const values = await idb.done(s.getAll())
          for (const [i, v] of values.entries()) {
            const row = Row(store, why)(v)
            if (row.type === "Error" || row.v.hold.type === "Free" || !which({ id: String(keys[i]), ...row.v })) continue
            await idb.done(s.put({ ...row.v, hold: { type: "Free" } }, keys[i]))
            held.push(row.v.store)
          }
        })
        if (held.length > 0) notify()
        return each(held)
      },
      due: f => void ended.push(f),
      drop: async id => {
        await idb.within(db, "readwrite", s => idb.done(s.delete(id)))
        notify()
      },
      letGo: async id => {
        const gone = await idb.within(db, "readwrite", async s => {
          const row = Row(store, why)(await idb.done(s.get(id)))
          if (row.type === "Error" || row.v.spelled.length > 0) return false
          await idb.done(s.delete(id))
          return true
        })
        if (gone) notify()
        return gone
      },
      named: (id, spelled) =>
        idb.within(db, "readwrite", async s => {
          const row = Row(store, why)(await idb.done(s.get(id)))
          if (row.type === "Error") return false
          await idb.done(s.put({ ...row.v, spelled }, id))
          return true
        }),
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
  // `Nothing` is a store that already holds what the decision asks for: the decision made no object, and its row goes.
  export type Spelling<W> = { readonly type: "Spelled" } | { readonly type: "Nothing" } | { readonly type: "Failed"; readonly why: W }
  export type Observed<W> = { readonly type: "Seen"; readonly seen: readonly Seen[] } | { readonly type: "Failed"; readonly why: W }

  // What came of asking for a store's turn: `Absent` where the store has not heard the box since it started over, and `Busy`
  // where another tab keeps the device's lock.
  export type Turn<R> = { readonly type: "Ran"; readonly did: R } | { readonly type: "Absent" } | { readonly type: "Busy" }

  // What a store lends its settling.
  type Effects<S, W> = {
    // `f` alone on this device over the store, so the reading it plans from is the one written over.
    readonly turn: <R>(f: () => Promise<R>) => Promise<Turn<R>>
    readonly observe: (e: Entry<S, W>) => Observed<W>
    readonly reading: (e: Entry<S, W>, seen: readonly Seen[]) => Reading<W>
    // What the decision is about.
    readonly subject: (e: Entry<S, W>) => string
    // Never throws: a failure is the reason it came to.
    readonly spell: (e: Entry<S, W>, seen: readonly Seen[]) => Promise<Spelling<W>>
    readonly now: () => number
  }

  // Each decision kept for `store`, read again inside the store's turn since another tab may have settled it: one the box
  // took is let go, one no object spells is spelled, and a try that failed is marked so and tried again at the next settling.
  // One that failed holds back the later ones about its subject that no object spells yet, and no other.
  // Answers how many it spelled, and whether to settle `again` though nothing new is heard: one could not be made, or another
  // tab kept the lock. A store that is `Absent` settles once it hears the box. Idempotent: an object that spells a decision is
  // never spelled again.
  export type Settled = { readonly spelled: number; readonly again: boolean }
  export const settle = async <S, W>(j: T<S, W>, store: S, fx: Effects<S, W>): Promise<Settled> => {
    if ((await j.rows(store)).length === 0) return { spelled: 0, again: false }
    let spelled = 0
    let unmade = false
    const behind = new Set<string>()
    const failed = async (e: Entry<S, W>, why: W): Promise<void> => {
      await j.failed(e.id, why, fx.now())
      behind.add(fx.subject(e))
      unmade = true
    }
    const turn = await fx.turn(async () => {
      for (const e of await j.rows(store)) {
        const seen = fx.observe(e)
        if (seen.type === "Failed") {
          await failed(e, seen.why)
          continue
        }
        switch (fx.reading(e, seen.seen).settling) {
          case "Drop":
            await j.drop(e.id)
            break
          case "Wait":
            break
          case "Spell": {
            if (behind.size > 0 && e.spelled.length === 0 && behind.has(fx.subject(e))) break
            const made = await fx.spell(e, seen.seen)
            if (made.type === "Failed") await failed(e, made.why)
            else if (made.type === "Nothing") await j.drop(e.id)
            else {
              spelled += 1
              if (e.tried.type === "Failed") await j.mended(e.id)
            }
            break
          }
        }
      }
    })
    j.notify()
    return { spelled, again: unmade || turn.type === "Busy" }
  }
}
export default journal
