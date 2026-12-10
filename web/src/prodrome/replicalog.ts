// A store's replica on the device: the core's snapshot and the frames appended since, in the core's own bytes. Each
// write of a frame is an append and each frame a join, so two tabs lose nothing. A compaction and a reset are the only
// ways bytes leave, each in one transaction, so neither deletes a frame its snapshot does not hold. An append wakes the
// other tabs on a `BroadcastChannel`, never carrying the data, and a compaction or a reset runs under a Web Lock, both
// named for the store.
//
// THE LOG HAS AN IDENTITY, kept with its floor (the last place given): a place is never given twice while the log is
// kept, and a reset writes a new identity. This tab's place in it is held here, not by its caller: how far it read, the
// identity it read, and the frames it appended itself, which the core holds already. A log of another identity than the
// one this tab read, or whose last place is below what this tab read, began again (a reset in another tab, or the
// device's data cleared under the page): it is read whole, from its start, and never as a continuation.
//
// What does not read is never deleted unread. A snapshot or a frame of an earlier build's form is that build's copy: of
// a store the box alone writes it holds nothing the box cannot give again and goes without a word; of a store this
// device writes it may hold a write not yet sent and is kept aside, one copy from before the last change of form. A part
// that does not read in this build's form, or a row that is no part, is kept aside and named. Each part set aside has a
// key of its own under `aside/<store>/`, and the floor is raised first, so no place is ever given again. A part is moved
// or deleted only where its row still holds what was read, so a row another tab replaced since is left where it is.
// Each load reads the parts set aside as unread again (`reread`): one that now reads is folded in and deleted by the
// compaction that keeps it (a frame only: a snapshot's load may replace the core), one of an earlier form, which no later build reads, is deleted, and the rest stays until
// the owner's reset of the store removes what is aside.

import idb from "../app/idb"
import data from "../algebra/data"
import lo from "../algebra/lo"
import d from "../wire/decoder"

export namespace replicalog {
  // Where a store's replica lives on the device: its log, the content kept by name beside it, and a store whose keys a
  // compaction may let go of in the same transaction. All three are stores of one database.
  export type Device = { readonly log: idb.Db; readonly prints: idb.Db; readonly beside: idb.Db }

  // Frames, each after its length as four little-endian bytes: the form the core loads a log in.
  export const framed = (frames: readonly Uint8Array[]): Uint8Array => {
    const out = new Uint8Array(frames.reduce((k, f) => k + 4 + f.length, 0))
    const view = new DataView(out.buffer)
    let at = 0
    for (const f of frames) {
      view.setUint32(at, f.length, true)
      out.set(f, at + 4)
      at += 4 + f.length
    }
    return out
  }

  // One frame, by the place it was appended at.
  export type Frame = { readonly at: number; readonly bytes: Uint8Array }

  type Snapshot = { readonly through: number; readonly bytes: Uint8Array }
  const Snapshot = d.obj<Snapshot>({ through: d.num, bytes: d.bytes })

  // A row that is no frame, with the value read at its place.
  export type Stray = { readonly at: number; readonly value: unknown }

  // The snapshot row: none, a snapshot, or a row that is no snapshot, with the value read.
  type SnapshotRow = { readonly type: "None" } | { readonly type: "Read"; readonly snapshot: Snapshot } | { readonly type: "Stray"; readonly value: unknown }

  // What this tab reads of the log: the whole of it, its snapshot if any and every frame after it, which the tab loads;
  // or the frames another tab appended after this tab's place, in order.
  export type Kept =
    | { readonly from: "Start"; readonly snapshot: SnapshotRow; readonly frames: readonly Frame[]; readonly strays: readonly Stray[] }
    | { readonly from: "After"; readonly frames: readonly Frame[]; readonly strays: readonly Stray[] }

  // A row of the replica's store as it was read: where it is and what it held. A move or a deletion of a part is made
  // only where the row still holds what was read.
  export type Part = { readonly key: string; readonly value: unknown }

  // Whether some bytes, a snapshot or a frame, are of the form this build reads, of an earlier build's, or of none.
  export type Form = "This" | "Other" | "None"
  // The core's answer for a form; any other answer reads None.
  export const formOf = (said: string): Form => (said === "This" || said === "Other" ? said : "None")
  // What a store's copy can hold that the box cannot give again: nothing (`BoxAlone`, a store the box alone writes), or
  // this device's writes not yet sent (`OwnWrites`).
  export type Holds = "BoxAlone" | "OwnWrites"
  // The core a log is read into: the whole log loaded, one frame taken, and the form of some bytes. `load` and `apply`
  // throw, the core unmoved, where the bytes do not read.
  export type Reader = {
    readonly load: (snapshot: Uint8Array | undefined, frames: Uint8Array) => void
    readonly apply: (bytes: Uint8Array) => void
    readonly form: (bytes: Uint8Array) => Form
  }
  // What a read took: whether anything was read into the core, and, where a part did not read in this build's form,
  // what was set aside, for the store's row to name.
  export type Taken = { readonly taken: boolean; readonly unread: string | null }
  export type Aside = { readonly earlier: boolean; readonly unread: boolean }
  // What a load read again of the parts earlier loads set aside as unread: those that read, folded into the core, and how
  // many of an earlier form were dropped.
  export type Reread = { readonly folded: readonly Part[]; readonly dropped: number }
  // The copy an earlier build's form left aside, as that build's core reads it: its snapshot, if any, and its frames, in
  // no order, each a join of the earlier form's.
  export type Earlier = { readonly snapshot: Uint8Array | undefined; readonly frames: readonly Uint8Array[] }

  // How an append ended: the log goes on from what this tab read, or it began again and is to be read whole.
  export type Appended = "Kept" | "BeganAgain"

  // How a compaction or a reset ended: done, or this tab is behind another's writes and reads them first.
  export type Folded = "Done" | "Behind"

  export type T = {
    // The snapshot and every frame after it, in one transaction: this tab's place is where they end. The read `ahead`
    // began, if there is one, is the one it answers.
    readonly read: () => Promise<lo.Settled<Extract<Kept, { from: "Start" }>>>
    // Begins the read that `read` answers next.
    readonly ahead: () => void
    // What this tab lacks: the frames after its place that it did not append, or the whole log where a snapshot folded
    // some of them or the log began again.
    readonly since: () => Promise<lo.Settled<Kept>>
    // `bytes` appended after the last place given.
    readonly append: (bytes: Uint8Array) => Promise<lo.Settled<Appended>>
    // In one transaction: the frames after this tab's place handed to `take`, `print`'s snapshot kept, every frame up to
    // it, each print `husked` names and each key of the store beside it that `swept`, reading that store, names deleted,
    // and each part of `folded`, which the snapshot now holds.
    readonly compact: (
      take: (frames: readonly Frame[]) => void,
      print: () => Uint8Array,
      husked: () => readonly string[],
      swept?: (beside: IDBObjectStore) => Promise<readonly string[]>,
      folded?: readonly Part[],
    ) => Promise<lo.Settled<Folded>>
    // In one transaction, under a new identity: every frame this tab read or appended and the snapshot deleted, and
    // `print`'s snapshot kept in their place, with what the store holds aside. A frame another tab appended after this
    // tab's place stays, for this tab to read. Nothing a reset keeps lives only in memory between its steps.
    readonly reset: (print: () => Uint8Array) => Promise<lo.Settled<Folded>>
    // `kept` read into `reader`, whole, or part by part where the whole does not read, each part that does not read
    // dropped or set aside by the store's `Holds`, in one transaction.
    readonly take: (kept: Kept, reader: Reader) => Promise<lo.Settled<Taken>>
    // Each part set aside as unread, read again by `reader`: a frame of this build's form that reads is folded into the
    // core and handed back, for the compaction that keeps it to delete; a part of an earlier form, which no later build
    // reads, is deleted; any other, a snapshot among them, stays. Of a box-alone store every part is deleted.
    readonly reread: (reader: Reader) => Promise<lo.Settled<Reread>>
    readonly aside: () => Promise<lo.Settled<Aside>>
    // Whether an earlier load found the box's copy of the store not closed under its parents, and that fact kept.
    readonly heldOpen: () => Promise<lo.Settled<boolean>>
    readonly holdOpen: () => Promise<lo.Settled<null>>
    // The earlier build's copy kept aside, none where there is none.
    readonly earlier: () => Promise<lo.Settled<Earlier | null>>
    // The earlier build's copy let go: the caller holds everything in it that the box has not taken.
    readonly dropEarlier: () => Promise<lo.Settled<null>>
    // Whether, in `s`, the replica's store in a transaction of the caller's, another tab wrote what this tab has not
    // taken.
    readonly behind: (s: IDBObjectStore) => Promise<boolean>
    // `wake` run each time another tab appends to the log.
    readonly heard: (wake: () => void) => void
  }

  const PLACE = 12
  const placed = (at: number): string => String(at).padStart(PLACE, "0")

  // The floor and the identity: the last place a drop or a reset kept, and the log's name since its last reset.
  type Floor = { readonly at: number; readonly id: string | null }
  const FloorRow = d.obj<{ at: number; id: string }>({ at: d.num, id: d.str })
  const fresh = (): string => Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, "0")).join("")

  // The logs `prepare` made, each handed to the first `of` of its store.
  const prepared = new Map<string, T>()

  // The replica of `store`, on `device`.
  export const of = (store: string, device: Device, holds: Holds): T => {
    const log = prepared.get(store)
    prepared.delete(store)
    return log ?? make(store, device, holds)
  }

  // A store's log made and its first read begun, for the `of` that comes later: the read needs no core, which the log
  // is read into, so it runs while the core loads.
  export const prepare = (store: string, device: Device, holds: Holds): void => {
    if (!idb.available()) return
    const log = make(store, device, holds)
    log.ahead()
    prepared.set(store, log)
  }

  const make = (store: string, device: Device, holds: Holds): T => {
    const { log: REPLICA, prints, beside } = device
    const NAME = `replica/${store}`
    // A device that keeps nothing has no log to wake a tab for.
    const channel = typeof BroadcastChannel === "undefined" || !idb.available() ? null : new BroadcastChannel(NAME)
    // `work` alone among every tab's compactions and resets of this store, where the browser keeps locks.
    const alone = <A>(work: () => Promise<A>): Promise<A> => {
      const locks = typeof navigator === "undefined" ? undefined : navigator.locks
      return locks === undefined ? work() : locks.request(NAME, work)
    }
    const SNAPSHOT = `${store}/snapshot`
    // Outside the store's own range, so nothing that reads or deletes the store's snapshot and frames by range meets it.
    const FLOOR = `floor/${store}`
    const LOG = `${store}/log/`
    const ASIDE = `aside/${store}/`
    const EARLIER = `${ASIDE}earlier/`
    const OPEN = `open/${store}`
    const UNREAD = `${ASIDE}unread/`
    const under = (prefix: string): IDBKeyRange => IDBKeyRange.bound(prefix, `${prefix}￿`)
    const log = (after: number): IDBKeyRange => IDBKeyRange.bound(`${LOG}${placed(after)}`, `${LOG}￿`, true)
    const upTo = (through: number): IDBKeyRange => IDBKeyRange.bound(LOG, `${LOG}${placed(through)}`)
    const atOf = (key: IDBValidKey): number => Number(String(key).slice(LOG.length))

    // This tab's place: every frame through `after` taken, of the log named `id`; and the frames it appended itself.
    let after = 0
    let id: string | null = null
    const mine = new Set<number>()

    const framesIn = async (s: IDBObjectStore, from: number): Promise<{ readonly frames: Frame[]; readonly strays: Stray[] }> => {
      const [keys, values] = await Promise.all([idb.done(s.getAllKeys(log(from))), idb.done(s.getAll(log(from)))])
      const frames: Frame[] = []
      const strays: Stray[] = []
      keys.forEach((k, i) => {
        const v: unknown = values[i]
        if (v instanceof Uint8Array) frames.push({ at: atOf(k), bytes: v })
        else strays.push({ at: atOf(k), value: v })
      })
      return { frames, strays }
    }
    const frames = async (s: IDBObjectStore, from: number): Promise<Frame[]> => (await framesIn(s, from)).frames
    // A snapshot whose row is not one reads like none, and is said to be a stray: the frames after it are read whole.
    const snapshotRow = async (s: IDBObjectStore): Promise<SnapshotRow> => {
      const raw: unknown = await idb.done(s.get(SNAPSHOT))
      if (raw === undefined) return { type: "None" }
      const read = Snapshot(raw)
      return read.type === "Val" ? { type: "Read", snapshot: read.v } : { type: "Stray", value: raw }
    }
    const snapshotIn = async (s: IDBObjectStore): Promise<Snapshot | null> => {
      const row = await snapshotRow(s)
      return row.type === "Read" ? row.snapshot : null
    }
    const floorIn = async (s: IDBObjectStore): Promise<Floor> => {
      const raw: unknown = await idb.done(s.get(FLOOR))
      const read = FloorRow(raw)
      return read.type === "Val" ? read.v : { at: typeof raw === "number" ? raw : 0, id: null }
    }
    type Parts = { snapshot: Part | null; frames: Part[] }
    const frameAt = (at: number, value: unknown): Part => ({ key: `${LOG}${placed(at)}`, value })
    const any = (p: Parts): boolean => p.snapshot !== null || p.frames.length > 0
    const partsOf = (p: Parts): Part[] => [...(p.snapshot === null ? [] : [p.snapshot]), ...p.frames]
    const described = (p: Parts): string | null =>
      !any(p) ? null : [p.snapshot === null ? "" : "its snapshot", p.frames.length === 0 ? "" : `${p.frames.length} of its frames`].filter(w => w !== "").join(" and ")
    // The parts of `parts` that `s` still holds as they were read.
    const unchanged = async (s: IDBObjectStore, parts: readonly Part[]): Promise<Part[]> => {
      const held: Part[] = []
      for (const part of parts) if (data.same(await idb.done(s.get(part.key)), part.value)) held.push(part)
      return held
    }
    // Each part still as read moved under `prefix`, each to a key of its own; one that changed since is left where it is.
    const moveAside = async (s: IDBObjectStore, parts: readonly Part[], prefix: string): Promise<void> => {
      for (const part of await unchanged(s, parts)) {
        await idb.done(s.put(part.value, `${prefix}${fresh()}`))
        await idb.done(s.delete(part.key))
      }
    }
    // Each part still as read deleted: how many.
    const forget = async (s: IDBObjectStore, parts: readonly Part[]): Promise<number> => {
      const held = await unchanged(s, parts)
      await Promise.all(held.map(part => idb.done(s.delete(part.key))))
      return held.length
    }
    // The bytes of a part set aside, of a frame or of a snapshot; none where it is neither.
    const heldBytes = (value: unknown): { readonly type: "Frame" | "Snapshot"; readonly bytes: Uint8Array } | null => {
      if (value instanceof Uint8Array) return { type: "Frame", bytes: value }
      const read = Snapshot(value)
      return read.type === "Val" ? { type: "Snapshot", bytes: read.v.bytes } : null
    }
    const settled = <A>(p: Promise<A>): Promise<lo.Settled<A>> => p.then(lo.val, (e: unknown) => lo.error(lo.reason(e)))
    // The last place given: of a frame, the snapshot, or the floor.
    const top = async (s: IDBObjectStore, snapshot: Snapshot | null, floor: Floor): Promise<number> => {
      const base = Math.max(snapshot?.through ?? 0, floor.at)
      const keys = await idb.done(s.getAllKeys(log(base)))
      const at = keys.at(-1)
      return at === undefined ? base : atOf(at)
    }
    // Whether the log this tab read goes on in `s`: the same identity, nothing it took folded away, and no place below its.
    const goesOn = async (s: IDBObjectStore, snapshot: Snapshot | null, floor: Floor): Promise<boolean> =>
      floor.id === id && (snapshot === null || snapshot.through <= after) && (await top(s, snapshot, floor)) >= after

    const whole = async (s: IDBObjectStore, floor: Floor): Promise<Extract<Kept, { from: "Start" }>> => {
      const row = await snapshotRow(s)
      const snapshot = row.type === "Read" ? row.snapshot : null
      const kept: Extract<Kept, { from: "Start" }> = { from: "Start", snapshot: row, ...(await framesIn(s, snapshot?.through ?? 0)) }
      after = await top(s, snapshot, floor)
      id = floor.id
      mine.clear()
      return kept
    }

    const readNow = (): Promise<lo.Settled<Extract<Kept, { from: "Start" }>>> => settled(idb.within(REPLICA, "readonly", async s => whole(s, await floorIn(s))))
    let began: Promise<lo.Settled<Extract<Kept, { from: "Start" }>>> | null = null

    return {
      read: () => {
        const read = began ?? readNow()
        began = null
        return read
      },
      ahead: () => void (began = readNow()),
      since: () =>
        settled(
          idb.within(REPLICA, "readonly", async (s): Promise<Kept> => {
            const snapshot = await snapshotIn(s)
            const floor = await floorIn(s)
            if (!(await goesOn(s, snapshot, floor))) return whole(s, floor)
            const later = await framesIn(s, after)
            after = Math.max(after, later.frames.at(-1)?.at ?? after, later.strays.at(-1)?.at ?? after)
            return { from: "After", frames: later.frames.filter(f => !mine.has(f.at)), strays: later.strays }
          }),
        ),
      append: bytes =>
        settled(
          idb.within(REPLICA, "readwrite", async (s): Promise<Appended> => {
            const floor = await floorIn(s)
            const named = floor.id ?? fresh()
            if (floor.id === null) await idb.done(s.put({ at: floor.at, id: named }, FLOOR))
            const at = (await top(s, await snapshotIn(s), floor)) + 1
            await idb.done(s.put(bytes, `${LOG}${placed(at)}`))
            // A log named otherwise than the one this tab read, or a place at or below its: the log began again. A log
            // named for the first time by this append is the one this tab read.
            const again = (floor.id !== null && floor.id !== id) || at <= after
            if (!again) {
              id = named
              mine.add(at)
            }
            return again ? "BeganAgain" : "Kept"
          }),
        ).then(appended => {
          if (appended.type === "Val") channel?.postMessage(null)
          return appended
        }),
      behind: async s => {
        const snapshot = await snapshotIn(s)
        if (!(await goesOn(s, snapshot, await floorIn(s)))) return true
        return (await idb.done(s.getAllKeys(log(after)))).some(k => !mine.has(atOf(k)))
      },
      heard: wake => {
        if (channel !== null) channel.onmessage = () => wake()
      },
      compact: (take, print, husked, swept = () => Promise.resolve([]), folded = []) =>
        alone(() =>
          settled(
            idb.withBeside(REPLICA, [prints, beside], "readwrite", async (s, [content, blocks]): Promise<Folded> => {
              if (content === undefined || blocks === undefined) throw new Error("a compaction spans the replica, its prints and the store beside them")
              const snapshot = await snapshotIn(s)
              if (!(await goesOn(s, snapshot, await floorIn(s)))) return "Behind"
              const later = await frames(s, after)
              take(later.filter(f => !mine.has(f.at)))
              const through = later.at(-1)?.at ?? after
              const gone = await swept(blocks)
              await Promise.all([
                idb.done(s.put({ through, bytes: print() }, SNAPSHOT)),
                idb.done(s.delete(upTo(through))),
                ...husked().map(name => idb.done(content.delete(name))),
                ...gone.map(key => idb.done(blocks.delete(key))),
                forget(s, folded),
              ])
              after = through
              mine.clear()
              return "Done"
            }),
          ),
        ),
      reset: print =>
        alone(() =>
          settled(
            idb.within(REPLICA, "readwrite", async (s): Promise<Folded> => {
              const snapshot = await snapshotIn(s)
              const floor = await floorIn(s)
              const last = await top(s, snapshot, floor)
              // A log another tab reset, or one cleared under the page, holds frames this tab never read: they are read
              // first, and the reset made again over them.
              if (!(await goesOn(s, snapshot, floor))) return "Behind"
              // Printed before anything is deleted: a print that throws deletes nothing.
              const bytes = print()
              const named = fresh()
              const own = [...mine].filter(at => at > after)
              await Promise.all([
                idb.done(s.put({ at: last, id: named }, FLOOR)),
                idb.done(s.delete(upTo(after))),
                ...own.map(at => idb.done(s.delete(`${LOG}${placed(at)}`))),
                idb.done(s.delete(under(ASIDE))),
              ])
              await idb.done(s.put({ through: after, bytes }, SNAPSHOT))
              id = named
              mine.clear()
              return "Done"
            }),
          ),
        ),
      take: async (kept, reader) => {
        // Each part that does not read, by what it is: an earlier build's, or no part of any build.
        const earlier: Parts = { snapshot: null, frames: [] }
        const unread: Parts = {
          snapshot: kept.from === "Start" && kept.snapshot.type === "Stray" ? { key: SNAPSHOT, value: kept.snapshot.value } : null,
          frames: kept.strays.map(x => frameAt(x.at, x.value)),
        }
        const sort = (bytes: Uint8Array): Parts => (reader.form(bytes) === "Other" ? earlier : unread)
        const each = (frames: readonly Frame[]): void => {
          for (const f of frames) {
            try {
              reader.apply(f.bytes)
            } catch {
              sort(f.bytes).frames.push(frameAt(f.at, f.bytes))
            }
          }
        }
        if (kept.from === "After") each(kept.frames)
        else {
          const snapshot = kept.snapshot.type === "Read" ? kept.snapshot.snapshot : null
          try {
            reader.load(snapshot?.bytes, framed(kept.frames.map(f => f.bytes)))
          } catch {
            if (snapshot !== null) {
              try {
                reader.load(snapshot.bytes, framed([]))
              } catch {
                sort(snapshot.bytes).snapshot = { key: SNAPSHOT, value: snapshot }
              }
            }
            each(kept.frames)
          }
        }
        const taken = kept.from === "Start" || kept.frames.length > 0
        // The box gives again what a box-alone store cannot read: nothing of it is set aside or named.
        const what = holds === "BoxAlone" ? null : described(unread)
        if (!any(earlier) && !any(unread)) return lo.val({ taken, unread: null })
        const moved = await settled(
          idb.within(REPLICA, "readwrite", async s => {
            // The floor raised first: a place a part set aside held is never given again.
            const floor = await floorIn(s)
            const last = await top(s, await snapshotIn(s), floor)
            await idb.done(s.put(floor.id === null ? last : { at: Math.max(floor.at, last), id: floor.id }, FLOOR))
            if (holds === "BoxAlone") await forget(s, [...partsOf(earlier), ...partsOf(unread)])
            else {
              if (any(earlier)) {
                // One copy from before the last change of form: an older one goes when this one is kept.
                await idb.done(s.delete(under(EARLIER)))
                await moveAside(s, partsOf(earlier), EARLIER)
              }
              await moveAside(s, partsOf(unread), UNREAD)
            }
            return null
          }),
        )
        if (moved.type === "Error") return lo.error(`${what ?? "an earlier build's copy"} could not be set aside (${moved.e})`)
        return lo.val({ taken, unread: what })
      },
      reread: reader =>
        settled(
          (async (): Promise<Reread> => {
            const parts = await idb.within(REPLICA, "readonly", async (s): Promise<Part[]> => {
              const [keys, values] = await Promise.all([idb.done(s.getAllKeys(under(UNREAD))), idb.done(s.getAll(under(UNREAD)))])
              return keys.map((k, i) => ({ key: String(k), value: values[i] }))
            })
            // A box-alone store has nothing to fold back: the box gives it again.
            if (holds === "BoxAlone") return { folded: [], dropped: await idb.within(REPLICA, "readwrite", s => forget(s, parts)).then(() => 0) }
            const folded: Part[] = []
            const stale: Part[] = []
            for (const part of parts) {
              const held = heldBytes(part.value)
              if (held === null) continue
              const form = reader.form(held.bytes)
              if (form === "Other") stale.push(part)
              // A snapshot part stays: `load` replaces the core in some stores, so only a frame, which joins, is folded.
              else if (form === "This" && held.type === "Frame") {
                try {
                  reader.apply(held.bytes)
                  folded.push(part)
                } catch {
                  // A later build of this form may read it.
                }
              }
            }
            const dropped = stale.length === 0 ? 0 : await idb.within(REPLICA, "readwrite", s => forget(s, stale))
            return { folded, dropped }
          })(),
        ),
      heldOpen: () => settled(idb.within(REPLICA, "readonly", async s => (await idb.done(s.get(OPEN))) === true)),
      holdOpen: () => settled(idb.within(REPLICA, "readwrite", s => idb.done(s.put(true, OPEN))).then(() => null)),
      aside: () =>
        settled(
          idb.within(REPLICA, "readonly", async s => ({
            earlier: (await idb.done(s.count(under(EARLIER)))) > 0,
            unread: (await idb.done(s.count(under(UNREAD)))) > 0,
          })),
        ),
      earlier: () =>
        settled(
          idb.within(REPLICA, "readonly", async (s): Promise<Earlier | null> => {
            const rows = await idb.done(s.getAll(under(EARLIER)))
            const snapshots = rows.flatMap(row => {
              const read = Snapshot(row)
              return read.type === "Val" ? [read.v] : []
            })
            const latest = snapshots.reduce<Snapshot | undefined>((a, b) => (a === undefined || b.through > a.through ? b : a), undefined)
            const frames = rows.filter((row): row is Uint8Array => row instanceof Uint8Array)
            return latest === undefined && frames.length === 0 ? null : { snapshot: latest?.bytes, frames }
          }),
        ),
      dropEarlier: () => settled(idb.within(REPLICA, "readwrite", s => idb.done(s.delete(under(EARLIER)))).then(() => null)),
    }
  }
}
export default replicalog
