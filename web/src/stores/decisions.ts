// What a person decided on this device (a card's answer, an ask of the box), kept in the journal before any store is read and
// spelled into its store by `settle`: the core makes the decision, and each store lends its turn, its word and its append.

import type { Core } from "./core"
import type { Holding, StoreName, UnmadeEntry } from "../wire/generated/wire"
import type { Held } from "../wire/generated/pages"
import type written from "./written"
import journal from "../prodrome/journal"
import idb from "../app/idb"
import replicasync from "../prodrome/replicasync"
import report from "./report"
import lo from "../algebra/lo"
import d from "../wire/decoder"
import type storeset from "./storeset"
import type once from "../algebra/once"

export namespace decisions {
  // Why a decision could not be made into an object. A decision the device could not keep has no row: the keep throws. A
  // missing signing key leaves the object unsigned for the hand-over, so no row waits for a key.
  type Why =
    // The store's reading failed: the store, and the core's error, which names objects by hash.
    | { readonly type: "Unreadable"; readonly store: StoreName; readonly error: string }
    // The core would not spell the decision as an event: this is a bug, and says so.
    | { readonly type: "Spelling"; readonly store: StoreName; readonly why: string }

  // The device's journal of decisions, a database of its own beside the keys: no replica's reset touches it.
  export const DB = "suzatary-decisions"
  export const STORE = "decisions"
  // The store a decision is for: what its row is kept under.
  export type Place = { readonly type: "Inbox" } | { readonly type: "Asks" }
  export const Place = d.sum<Place, "type">("type", { Inbox: {}, Asks: {} })
  export const NAME: { readonly [T in Place["type"]]: "inbox" | "asks" } = { Inbox: "inbox", Asks: "asks" }

  // Version 2 gave each row a hold, and a row kept before it was kept free. Version 3 gave each row its serial, its store
  // as a sum and the names of what it was spelled as: the rows kept before it are of different cards and asks, so any order
  // of them is right, and as they name no object each is spelled once more.
  export const DATABASE: idb.Db = {
    name: DB,
    version: 3,
    store: STORE,
    upgrade: (s, tx, from) => {
      if (from === 0) return void s.createObjectStore(STORE)
      const rows = tx.objectStore(STORE)
      const cursor = rows.openCursor()
      let serial = 0
      cursor.onsuccess = () => {
        const at = cursor.result
        if (at === null) return
        serial += 1
        rows.put({ hold: { type: "Free" }, ...at.value, store: { type: at.value.store === "asks" ? "Asks" : "Inbox" }, serial, spelled: [] }, at.key)
        at.continue()
      }
    },
  }

  const STORES: { readonly [N in StoreName]: null } = { inbox: null, lines: null, topics: null, "topic-aliases": null, asks: null }
  const Why = d.sum<Why, "type">("type", {
    Unreadable: { store: d.oneOf<StoreName>(STORES), error: d.str },
    Spelling: { store: d.oneOf<StoreName>(STORES), why: d.str },
  })
  const Seen = d.arr(journal.seen(replicasync.standing))
  const Reading = journal.reading(Why)

  // The exchange key a value tap draws for its seal.
  const ENTROPY = 32

  // A store a decision is spelled into, as the store set holds it.
  export type Lends = {
    // `f` alone on this device, over all it keeps of the store; none where another tab keeps the device's lock.
    readonly turn: <R>(f: () => Promise<R>) => Promise<R | null>
    readonly restored: once.T<void>
    // Whether the store has heard the box since it started over.
    readonly landed: () => boolean
    // `[Seen]` as JSON: what the store says of each object of `names`, a JSON array, which reads none of its registers.
    readonly seen: (names: string) => string
    // The one append of events into the store, kept in the device's log once `named` took the names of their objects; a
    // signature that failed is the hand-over's.
    readonly own: (events: readonly string[], named: (names: readonly string[]) => Promise<boolean>) => Promise<written.Signed<string>>
    // Where the box already holds what the decision says, though no object of this replica spells its event.
    readonly waits?: (decision: string) => boolean
    // Where the card an answer is to no longer asks, or is gone: the box's refusal of it is of no use to the card. Throws where the store does not read.
    readonly ended?: (decision: string) => boolean
  }

  export type T = {
    // The card `proposal` answered with `tap`, kept before any store is read; throws, nothing kept, in the card's words.
    // Answers the kept row's id; null where the card already stands answered.
    readonly answer: (proposal: string, tap: storeset.Tap, at: string, actor: string, holdMs: number) => Promise<string | null>
    // The ask `ask` (a page's act of the box, as JSON), kept the same way.
    readonly ask: (ask: string, at: string, actor: string) => Promise<string>
    // Each kept decision for `place` that no object spells, spelled; how many were, and how many could not be made. Rows
    // the box took are let go; one the box refused stays, with the box's words, until the card is answered again.
    readonly settle: (place: Place) => Promise<journal.Settled>
    // How many decisions stand in each place now, and the oldest that could not be made.
    readonly counts: () => Promise<Holding>
    readonly unmade: () => Promise<readonly UnmadeEntry[]>
    // Where each card this device holds a decision on stands, by proposal: what the cards draw from.
    readonly standings: () => Promise<{ readonly [proposal: string]: journal.Standing<Why> }>
    // The decisions the device holds and has not sent let go: the answer to the card `proposal`, or the row `id` the mark names.
    // A decision some object spells is the box's to take, and no one lets it go.
    readonly letGo: (proposal: string) => Promise<void>
    readonly letGoRow: (id: string) => Promise<void>
    // The decisions no object spells yet, for the mark: a kept one waits for the box, an unmade one says why.
    readonly held: () => Promise<readonly Held[]>
    // The ids of the rows kept here that no object spells yet: what this tab wrote and no reading has behind it.
    readonly unspelled: () => readonly string[]
    // Every hold ended at once, as when the page is hidden.
    readonly release: () => Promise<void>
    // `f` is called when the earliest hold ends.
    readonly due: (f: () => void) => void
    readonly changed: (f: () => void) => void
  }

  const Answered = d.json(d.obj<{ proposal: string }>({ proposal: d.str }))
  const answered = (decision: string): string | null => {
    const read = Answered(decision)
    return read.type === "Val" ? read.v.proposal : null
  }

  export const of = (core: Core, places: { readonly [T in Place["type"]]: Lends }, now: () => number): T => {
    const j = journal.of<Place, Why>(DATABASE, Place, Why, now)

    const unspelled = new Set<string>()
    // A name leaves after its row has: a reading made between the two still waits under it.
    const drop = (id: string): Promise<void> => j.drop(id).then(() => void unspelled.delete(id))

    // A store that started over is read again whole first: the objects the box holds are then seen, and no decision is spelled
    // a second time over the new heads.
    const turnOf = (store: Place): Lends["turn"] => {
      const place = places[store.type]
      return async f => {
        await place.restored.get()
        return place.landed() ? place.turn(f) : null
      }
    }

    // What the store says of the objects the decision was spelled as.
    const observe = (e: journal.Entry<Place, Why>): journal.Observed<Why> => {
      try {
        const place = places[e.store.type]
        const seen = d.orThrow("what a store says of its objects", place.seen(JSON.stringify(e.spelled.map(s => s.name))), Seen)
        return { type: "Seen", seen: seen.every(s => s.type === "Nowhere") && place.waits?.(e.decision) === true ? [{ type: "Landed" }] : seen }
      } catch (x: unknown) {
        return { type: "Failed", why: { type: "Unreadable", store: NAME[e.store.type], error: lo.reason(x) } }
      }
    }

    // A refused ask has no card to keep the box's words on, so its row goes at once; a refused card answer keeps them while its card asks.
    const cardEnded = (e: journal.Entry<Place, Why>): boolean => {
      try {
        return places[e.store.type].ended?.(e.decision) === true
      } catch {
        return false
      }
    }

    const reading = (e: journal.Entry<Place, Why>, seen: readonly journal.Seen[]): journal.Reading<Why> => {
      const read = Reading(JSON.parse(core.decision_reading(JSON.stringify(e.tried), JSON.stringify(seen), JSON.stringify(e.hold), now())))
      if (read.type === "Error") throw new Error(`where a decision stands: unexpected shape (${read.e})`)
      return read.v.standing.type === "Refused" && (e.store.type === "Asks" || cardEnded(e)) ? { ...read.v, settling: "Drop" } : read.v
    }

    // The events of `e` that no object holds: all the decision makes where it was never spelled.
    const missing = (e: journal.Entry<Place, Why>, seen: readonly journal.Seen[]): readonly string[] | Why => {
      if (e.spelled.length > 0) return e.spelled.flatMap((s, i) => (seen[i]?.type === "Nowhere" ? [s.event] : []))
      try {
        return [core.decision_event(e.decision)]
      } catch (x: unknown) {
        return { type: "Spelling", store: NAME[e.store.type], why: lo.reason(x) }
      }
    }

    const settle = (store: Place): Promise<journal.Settled> =>
      journal.settle({ ...j, drop }, store, {
        turn: turnOf(store),
        observe,
        reading,
        spell: async (e, seen): Promise<journal.Spelling<Why>> => {
          const events = missing(e, seen)
          if ("type" in events) return { type: "Failed", why: events }
          const standing = e.spelled.filter((_, i) => seen[i]?.type !== "Nowhere")
          const beside = (names: readonly string[]): readonly journal.Spelt[] =>
            events.flatMap((event, i) => {
              const name = names[i]
              return name === undefined ? [] : [{ event, name }]
            })
          try {
            await places[store.type].own(events, names => j.named(e.id, [...standing, ...beside(names)]))
            unspelled.delete(e.id)
            return { type: "Spelled" }
          } catch (x: unknown) {
            return { type: "Failed", why: { type: "Unreadable", store: NAME[store.type], error: lo.reason(x) } }
          }
        },
        now,
      })

    // Kept, or the words of why not: a decision the device did not keep is one the person taps again.
    const kept = async (store: Place, decision: string, hold: journal.Hold): Promise<string> => {
      try {
        const id = await j.keep(store, decision, hold)
        unspelled.add(id)
        return id
      } catch (x: unknown) {
        throw new Error(`This phone did not keep your answer (${lo.reason(x)}). Tap again.`)
      }
    }

    const standingOf = (e: journal.Entry<Place, Why>): journal.Standing<Why> => {
      const observed = observe(e)
      return reading(e, observed.type === "Seen" ? observed.seen : []).standing
    }
    const unsent = (e: journal.Entry<Place, Why>): boolean => ((t: string) => t === "Held" || t === "Kept" || t === "Unmade")(standingOf(e).type)
    // A row that names no object goes at once; one that names some goes in the store's turn, where the tab has read what
    // the others kept and no settling is half way.
    const letGo = async (e: journal.Entry<Place, Why>): Promise<void> => {
      if (!unsent(e)) return
      if (await j.letGo(e.id)) return void unspelled.delete(e.id)
      await turnOf(e.store)(async () => {
        for (const now of await j.rows(e.store)) if (now.id === e.id && unsent(now)) await drop(e.id)
      })
    }
    const standings = async (): Promise<readonly journal.Standing<Why>[]> => (await j.all()).map(standingOf)

    return {
      // A card answered stands as it was answered, in this tab or another of the same browser; an answer the box refused is
      // replaced by this one.
      answer: async (proposal, tap, at, actor, holdMs) => {
        const before = (await j.rows({ type: "Inbox" })).filter(e => answered(e.decision) === proposal)
        const refused = before.filter(e => standingOf(e).type === "Refused")
        if (refused.length < before.length) return null
        for (const e of refused) await drop(e.id)
        return kept({ type: "Inbox" }, core.decide_answer(proposal, at, actor, JSON.stringify(tap), crypto.getRandomValues(new Uint8Array(ENTROPY))), holdMs === 0 ? { type: "Free" } : { type: "Until", at: now() + holdMs })
      },
      ask: (ask, at, actor) => kept({ type: "Asks" }, core.decide_ask(ask, at, actor), { type: "Free" }),
      settle,
      standings: async () => {
        const own: { [proposal: string]: journal.Standing<Why> } = {}
        for (const e of await j.rows({ type: "Inbox" })) {
          const proposal = answered(e.decision)
          if (proposal !== null) own[proposal] = standingOf(e)
        }
        return own
      },
      letGo: async proposal => {
        for (const e of await j.rows({ type: "Inbox" })) if (answered(e.decision) === proposal) await letGo(e)
      },
      letGoRow: async id => {
        for (const e of await j.all()) if (e.id === id) await letGo(e)
      },
      unspelled: () => [...unspelled],
      held: async () =>
        (await j.all()).flatMap((e): readonly Held[] => {
          const s = standingOf(e)
          switch (s.type) {
            case "Held":
              return []
            case "Kept":
              return [{ store: e.store, name: e.id, standing: { type: "Kept" } }]
            case "Unmade":
              return [{ store: e.store, name: e.id, standing: { type: "Unmade" } }]
            case "Sending":
            case "AwaitingTrust":
            case "Refused":
            case "Taken":
              return []
          }
        }),
      counts: async () => {
        const held = { ...report.ZEROS }
        for (const standing of await standings()) {
          switch (standing.type) {
            case "Held":
              break
            case "Kept":
              held.kept += 1
              break
            case "Unmade":
              held.unmade += 1
              break
            // A write the box has not taken: the device holds it and the box is asked.
            case "Sending":
              held.signed += 1
              break
            case "AwaitingTrust":
              held.awaiting_trust += 1
              break
            case "Refused":
            case "Taken":
              break
          }
        }
        return held
      },
      unmade: async () =>
        (await standings())
          .flatMap(s => (s.type === "Unmade" ? [s] : []))
          .sort((a, b) => a.since - b.since)
          .map(({ why, since, tries }): UnmadeEntry =>
            why.type === "Unreadable"
              ? { class: "unreadable", store: why.store, since: report.naive(since), tries, error: why.error }
              : { class: "spelling", store: why.store, since: report.naive(since), tries, error: why.why },
          ),
      release: j.release,
      due: j.due,
      changed: j.changed,
    }
  }
}
export default decisions
