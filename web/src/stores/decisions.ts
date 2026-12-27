// What a person decided on this device (a card's answer or vouch, an ask of the box, a line of a conversation, a
// change of a topic or a todo), kept in the journal before any store is read and spelled into its store by `settle`: the
// core makes the decision, and each store lends its turn, its word and its append.

import { type Core, type Setting, wordedOf } from "./core"
import type { Worded } from "../wire/generated/core"
import type { Seen as WriteSeen } from "../wire/generated/machines"
import spoken from "../wire/generated/spoken"
import type { Holding, UnmadeEntry } from "../wire/generated/wire"
import type { Held, HeldAct, HeldStore, Sealing, TodoWrite, TopicWrite } from "../wire/generated/pages"
import type acts from "./acts"
import type stores from "./stores"
import type written from "./written"
import journal from "../prodrome/journal"
import ownlines from "./ownlines"
import idb from "../app/idb"
import { DECISIONS_DB } from "./objects"
import report from "./report"
import data from "../algebra/data"
import lo from "../algebra/lo"
import replicasync from "../prodrome/replicasync"
import d from "../wire/decoder"
import type storeset from "./storeset"
import type once from "../algebra/once"

export namespace decisions {
  // Why a decision could not be made into an object. A decision the device could not keep has no row: the keep throws. A
  // missing signing key leaves the object unsigned for the hand-over, so no row waits for a key.
  type Why =
    // The store did not read, or a key did not sign: the error, which names objects by hash. The next settling tries again.
    | { readonly type: "Unreadable"; readonly error: string }
    // The core would not spell the decision as an event: this is a bug, and says so.
    | { readonly type: "Spelling"; readonly why: string }

  export const DB = DECISIONS_DB
  export const STORE = "decisions"
  // The store a decision is for: what its row is kept under.
  export type Lone = { readonly type: "Inbox" } | { readonly type: "Asks" } | { readonly type: "Topics" } | { readonly type: "TopicAliases" } | { readonly type: "Lines" }
  export type Place = Lone | { readonly type: "Chain"; readonly chain: string }
  export const Place = d.sum<Place, "type">("type", { Inbox: {}, Asks: {}, Topics: {}, TopicAliases: {}, Lines: {}, Chain: { chain: d.str } })
  export const NAME: { readonly [T in Lone["type"]]: stores.Written } = { Inbox: "inbox", Asks: "asks", Topics: "topics", TopicAliases: "topic-aliases", Lines: "lines" }

  // What a person chose, as the core's `decide` reads it. A card's answer has its own door, `answer`.
  export type Chosen =
    | { readonly type: "Ask"; readonly ask: acts.Boxed }
    | { readonly type: "Topic"; readonly write: TopicWrite }
    | { readonly type: "Write"; readonly to: Setting; readonly write: TodoWrite }
    | { readonly type: "Line"; readonly line: Sealing }
  // A form holds words the person typed and closes once they are spelled or kept; every other choice is a tap.
  export const isForm = (chosen: Chosen): boolean => chosen.type === "Topic" || (chosen.type === "Write" && chosen.write.type !== "Lifecycle" && chosen.write.type !== "Revise")
  const placeOf = (chosen: Chosen): Place => {
    switch (chosen.type) {
      case "Ask":
        return { type: "Asks" }
      case "Topic":
        return chosen.write.type === "Rename" ? { type: "TopicAliases" } : { type: "Topics" }
      case "Write":
        return { type: "Chain", chain: chosen.to.chain }
      case "Line":
        return { type: "Lines" }
    }
  }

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

  const Why = d.sum<Why, "type">("type", {
    Unreadable: { error: d.str },
    Spelling: { why: d.str },
  })
  const Seen = d.arr(spoken.Seen)
  const Reading = journal.reading(Why)

  // The exchange key a value tap draws for its seal.
  const ENTROPY = 32

  type Alone<R> = Exclude<journal.Turn<R>, { readonly type: "Absent" }>

  // What a decision is written as: the event of each object, and the one append of them, kept in the device's log once
  // `named` took the names of their objects; a signature that failed is the hand-over's.
  type Plan = { readonly events: readonly string[]; readonly own: (named: written.Named) => Promise<void> }
  // The planner whose events are appended by `own`, whichever decision they are of.
  export const planned =
    (own: (events: readonly string[], named: written.Named) => Promise<void>, events: (decision: string) => Promise<(lost: readonly string[]) => readonly string[]>): Lends["planner"] =>
    async decision => {
      const of = await events(decision)
      return lost => {
        const made = of(lost)
        return { events: made, own: named => own(made, named) }
      }
    }

  // A store a decision is spelled into, as the store set holds it.
  export type Lends = {
    // `f` alone on this device, over all it keeps of the store.
    readonly turn: <R>(f: () => Promise<R>) => Promise<Alone<R>>
    readonly restored: Pick<once.T<void>, "get">
    // Whether the store has heard the box since it started over.
    readonly landed: () => boolean
    // `[Seen]` as JSON: what the store says of each object of `names`, a JSON array, which reads none of its registers.
    readonly seen: (names: string) => string
    // Hears the objects that spell a decision made in this tab, whichever tab spelled it.
    readonly mine?: (names: readonly string[]) => void
    // What to append for a decision: over the store as it reads now where it is a change of the reading, and none where
    // the reading holds it already. `lost` is each event it was spelled as whose object is gone. The outer call opens the
    // reading and fails where the store does not read; the inner one throws where the core would not spell the decision.
    readonly planner: (decision: string) => Promise<(lost: readonly string[]) => Plan>
    // Where a decision is spelled whole or not at all: its objects `names` let go, for one of them is gone and the
    // others rest on it. It is then spelled as if none of it stood.
    readonly whole?: (names: readonly string[]) => Promise<void>
    // Where the box already holds what the decision says, though no object of this replica spells its event.
    readonly waits?: (decision: string) => boolean
    // Where the card an answer is to no longer asks, or is gone: the box's refusal of it is of no use to the card. Throws where the store does not read.
    readonly ended?: (decision: string) => boolean
  }

  // What a store's reading lacks: fetched before the store's turn, and a plan or an append that finds some still lacking
  // throws the fetch's words.
  export type Fetches = { readonly fetched: () => Promise<boolean>; readonly lacking: () => number; readonly readsWhole: () => void }
  export const fetches = (whole: () => Promise<void>, lacking: () => number): Fetches => {
    let why = ""
    return {
      fetched: () => whole().then(() => true, (x: unknown) => ((why = lo.reason(x)), false)),
      lacking,
      readsWhole: () => {
        if (lacking() > 0) throw new Error(why)
      },
    }
  }
  export const NOTHING: Fetches = fetches(() => Promise.resolve(), () => 0)

  // `f` alone on this device over all it keeps of `name`: under the device's lock, in the store's turn, after the frames
  // other tabs kept are read, so what another tab spelled is seen. Only work on the device is done under the lock: what
  // the reading lacks is fetched before it, and where more is lacking once the frames are read the lock is let go first.
  export const alone = (name: string, sync: replicasync.T, { fetched, lacking }: Fetches = NOTHING): Lends["turn"] => async f => {
    for (;;) {
      const whole = await fetched()
      const turn = await ownlines.granted(`settle/${name}`, () =>
        sync.exclusive(async () => {
          await sync.read()
          return whole && lacking() > 0 ? null : { did: await f() }
        }),
      )
      if (turn === null) return { type: "Busy" }
      if (turn.ran !== null) return { type: "Ran", did: turn.ran.did }
    }
  }

  // A row this tab spelled, or saw spelled, stays `Spelled` once it is let go: the landing's settling may spell it, the box take it and the
  // row go before the form asks. `Gone` is a row this tab never saw spelled and no longer holds: another tab saw to it.
  export type Formed =
    | { readonly type: "Spelled"; readonly names: readonly [string, ...string[]] }
    | { readonly type: "Unspelled" }
    | { readonly type: "Gone" }

  const spelledNames = ([first, ...rest]: readonly string[]): Formed =>
    first === undefined ? { type: "Unspelled" } : { type: "Spelled", names: [first, ...rest] }

  export type T = {
    // The card `proposal` answered with `tap`, kept before any store is read; throws, nothing kept, in the card's words.
    // Answers the kept row's id; null where the card already stands answered.
    readonly answer: (proposal: string, tap: storeset.Tap, at: string, actor: string, holdMs: number) => Promise<string | null>
    // What a person chose, kept the same way.
    readonly decide: (chosen: Chosen, at: string, actor: string, holdMs: number) => Promise<{ readonly place: Place; readonly id: string }>
    // The first settling of a form's row `id`, awaited: throws the core's words, the row let go, where the core would not
    // spell it, so the form keeps what was typed. Whatever else fails, the row is kept and the form is done: words the form
    // gave back too would be written twice.
    // Answers where the row stands then (`Formed`).
    readonly formed: (place: Place, id: string) => Promise<Formed>
    // Each kept decision for `place` that no object spells, spelled; how many were, and how many could not be made. Rows
    // the box took are let go; one the box refused stays, with the box's words, until the card is answered again.
    readonly settle: (place: Place) => Promise<journal.Settled>
    // The decisions that an object of `names` spells let go, as a person lets those objects go; asked in the store's turn.
    readonly forgo: (place: Place, names: readonly string[]) => Promise<void>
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
    // The acts on todos of `chain` that Undo can still drop, by todo.
    readonly undoable: (chain: string) => Promise<Readonly<Record<string, HeldAct>>>
    // The ids of the rows kept here that stand and are not refused, and the names said for them whose objects the store does
    // not hold yet: what this tab wrote and no reading has behind it.
    readonly unsettled: () => readonly string[]
    // The names of the objects the decisions of `place` were spelled as.
    readonly names: (place: Place) => Promise<ReadonlySet<string>>
    // Every hold ended at once, as when the page is hidden.
    readonly release: () => Promise<readonly Place[]>
    // `f` is called when the earliest hold ends.
    readonly due: (f: (place: Place) => void) => void
    readonly changed: (f: () => void) => void
  }

  // What a decision of each store is called where the device did not keep it, and what does it again.
  const ANSWER = { what: "answer", again: "Tap" }
  const CHANGE = { what: "change", again: "Save it" }
  const KEEPS: { readonly [T in Place["type"]]: { readonly what: string; readonly again: string } } =
    { Inbox: ANSWER, Asks: ANSWER, Topics: CHANGE, TopicAliases: CHANGE, Chain: CHANGE, Lines: { what: "line", again: "Send it" } }

  const Answered = d.json(d.obj<{ proposal: string }>({ proposal: d.str }))
  const answered = (decision: string): string | null => {
    const read = Answered(decision)
    return read.type === "Val" ? read.v.proposal : null
  }
  export const chose = (decision: string): string => d.orThrow("a kept decision", decision, d.obj<{ type: string }>({ type: d.str })).type

  export const of = (core: Core, places: (at: Place) => Lends, now: () => number): T => {
    const j = journal.of<Place, Why>(DATABASE, Place, Why, now)

    // The decisions made in this tab whose rows stand and are not refused. A reading shows what a row says until the row goes, so
    // one made before that waits under the row's id, also once the store holds the objects. The names of the objects are said
    // before the store holds them, so each waits here until it does: a reading made between the two would find it nowhere.
    type Unsettled = { readonly store: Place; readonly unkept: readonly string[] }
    const unsettled = new Map<string, Unsettled>()
    // What this tab saw each of its rows spelled as, kept past the row.
    const spelledAs = new Map<string, readonly string[]>()
    // A name leaves after its row has: a reading made between the two still waits under it.
    const drop = (id: string): Promise<void> => j.drop(id).then(() => void unsettled.delete(id))

    // A store that started over is read again whole first: the objects the box holds are then seen, and no decision is spelled
    // a second time over the new heads. Asked inside the turn, since another tab may have started the store over.
    const turnOf = (store: Place) => {
      const place = places(store)
      return async <R>(f: () => Promise<R>): Promise<journal.Turn<R>> => {
        await place.restored.get()
        const turn = await place.turn(async () => (place.landed() ? { did: await f() } : null))
        if (turn.type === "Busy") return turn
        return turn.did === null ? { type: "Absent" } : { type: "Ran", did: turn.did.did }
      }
    }

    // What the store says of the objects the decision was spelled as.
    const observe = (e: journal.Entry<Place, Why>): journal.Observed<Why> => {
      try {
        const place = places(e.store)
        const seen = d.orThrow("what a store says of its objects", place.seen(JSON.stringify(e.spelled.map(s => s.name))), Seen)
        return { type: "Seen", seen: seen.every(s => s.type === "Nowhere") && place.waits?.(e.decision) === true ? [{ type: "Landed" }] : seen }
      } catch (x: unknown) {
        return { type: "Failed", why: { type: "Unreadable", error: lo.reason(x) } }
      }
    }

    // Only a card has a place for the box's words: a refused answer keeps its row while its card asks, and any other refused row
    // goes at once.
    const cardEnded = (e: journal.Entry<Place, Why>): boolean => {
      try {
        return places(e.store).ended?.(e.decision) === true
      } catch {
        return false
      }
    }

    const reading = (e: journal.Entry<Place, Why>, seen: readonly WriteSeen[]): journal.Reading<Why> => {
      const read = Reading(JSON.parse(core.decision_reading(JSON.stringify(e.tried), JSON.stringify(seen), JSON.stringify(e.hold), now())))
      if (read.type === "Error") throw new Error(`where a decision stands: unexpected shape (${read.e})`)
      return read.v.standing.type === "Refused" && (e.store.type !== "Inbox" || cardEnded(e)) ? { ...read.v, settling: "Drop" } : read.v
    }

    // What to append for `e`.
    const plan = async (e: journal.Entry<Place, Why>, seen: readonly WriteSeen[]): Promise<Plan | Why> => {
      let planner: Awaited<ReturnType<Lends["planner"]>>
      try {
        planner = await places(e.store).planner(e.decision)
      } catch (x: unknown) {
        return { type: "Unreadable", error: lo.reason(x) }
      }
      try {
        return planner(e.spelled.flatMap((s, i) => (seen[i]?.type === "Nowhere" ? [s.event] : [])))
      } catch (x: unknown) {
        return { type: "Spelling", why: lo.reason(x) }
      }
    }

    // A decision whose subject does not read holds back no other.
    const subject = (e: journal.Entry<Place, Why>): string => {
      try {
        return core.decision_subject(e.decision)
      } catch {
        return e.id
      }
    }

    const worded = (e: journal.Entry<Place, Why>): Worded => {
      try {
        return wordedOf(core, e.decision)
      } catch {
        return { about: { type: "Store" }, typed: [] }
      }
    }
    const heldIn = (e: journal.Entry<Place, Why>, { about }: Worded): HeldStore => {
      switch (about.type) {
        case "Todo":
          return e.store.type === "Chain" ? { type: "Chain", chain: e.store.chain, todo: about.todo } : e.store
        case "NewTodo":
          return about
        case "Store":
          return e.store.type === "Chain" ? { type: "Chain", chain: e.store.chain, todo: e.id } : e.store
      }
    }
    const heldAs = (e: journal.Entry<Place, Why>, standing: (words: Worded) => Held["standing"]): readonly Held[] => {
      const words = worded(e)
      return [{ store: heldIn(e, words), name: e.id, standing: standing(words) }]
    }

    const keeping = (e: journal.Entry<Place, Why>, unkept: readonly string[]): void => {
      if (unsettled.has(e.id)) unsettled.set(e.id, { store: e.store, unkept })
    }
    // The objects that spell a row of this tab, said to be made here; the store does not hold those of `unkept` yet.
    const spelt = (e: journal.Entry<Place, Why>, names: readonly string[], unkept: readonly string[]): void => {
      if (!unsettled.has(e.id)) return
      keeping(e, unkept)
      spelledAs.set(e.id, names)
      places(e.store).mine?.(names)
    }

    const refusedWhole = (seen: readonly WriteSeen[]): boolean =>
      seen.every(s => s.type !== "Nowhere") && seen.some(s => s.type === "Unsent" && s.standing.type === "Refused")

    // Another tab may have let go a row made here.
    const cleared = async (store: Place): Promise<void> => {
      const here = [...unsettled].flatMap(([id, u]) => (data.same(u.store, store) ? [id] : []))
      if (here.length === 0) return
      const rows = new Set((await j.rows(store)).map(e => e.id))
      for (const id of here) if (!rows.has(id)) unsettled.delete(id)
    }

    const settle = async (store: Place): Promise<journal.Settled> => {
      await cleared(store)
      return journal.settle({ ...j, drop }, store, {
        turn: turnOf(store),
        observe: e => {
          const seen = observe(e)
          if (e.spelled.length === 0) return seen
          const names = e.spelled.map(s => s.name)
          // A store that does not read may hold none of them.
          spelt(e, names, seen.type === "Seen" ? names.filter((_, i) => seen.seen[i]?.type === "Nowhere") : names)
          if (seen.type === "Seen" && refusedWhole(seen.seen)) unsettled.delete(e.id)
          return seen
        },
        reading,
        subject,
        spell: async (e, seen): Promise<journal.Spelling<Why>> => {
          try {
            const { whole } = places(e.store)
            const left = e.spelled.filter((_, i) => seen[i]?.type !== "Nowhere")
            // Let go before the plan is made, which would rest on them, and before the row stops naming them.
            if (whole !== undefined && left.length > 0) await whole(left.map(s => s.name))
            const standing = whole === undefined ? left : []
            const made = await plan(e, whole === undefined ? seen : e.spelled.map(() => ({ type: "Nowhere" })))
            if ("type" in made) return { type: "Failed", why: made }
            if (made.events.length === 0 && standing.length === 0) return { type: "Nothing" }
            const beside = (names: readonly string[]): readonly journal.Spelt[] =>
              made.events.flatMap((event, i) => {
                const name = names[i]
                return name === undefined ? [] : [{ event, name }]
              })
            await made.own(async names => {
              const stands = await j.named(e.id, [...standing, ...beside(names)])
              if (stands) spelt(e, names, names)
              return stands
            })
            keeping(e, [])
            return { type: "Spelled" }
          } catch (x: unknown) {
            return { type: "Failed", why: { type: "Unreadable", error: lo.reason(x) } }
          }
        },
        now,
      })
    }

    const holdOf = (ms: number): journal.Hold => (ms === 0 ? { type: "Free" } : { type: "Until", at: now() + ms })

    // Kept, or the words of why not: a decision the device did not keep is one the person makes again.
    const kept = async (store: Place, decision: string, hold: journal.Hold): Promise<string> => {
      try {
        const id = await j.keep(store, decision, hold)
        unsettled.set(id, { store, unkept: [] })
        return id
      } catch (x: unknown) {
        const { what, again } = KEEPS[store.type]
        throw new Error(`This phone did not keep your ${what} (${lo.reason(x)}). ${again} again.`)
      }
    }

    const standingOf = (e: journal.Entry<Place, Why>): journal.Standing<Why> => {
      const observed = observe(e)
      return reading(e, observed.type === "Seen" ? observed.seen : []).standing
    }
    const unsent = (e: journal.Entry<Place, Why>): boolean => {
      switch (standingOf(e).type) {
        case "Held":
        case "Kept":
        case "Unmade":
          return true
        case "Sending":
        case "AwaitingTrust":
        case "Refused":
        case "Taken":
          return false
      }
    }
    // A row that names no object goes at once; one that names some goes in the store's turn, where the tab has read what
    // the others kept and no settling is half way. Where that turn cannot be had the row stays, and is drawn as it stands.
    const letGo = async (e: journal.Entry<Place, Why>): Promise<void> => {
      if (!unsent(e)) return
      if (await j.letGo(e.id)) return void unsettled.delete(e.id)
      await turnOf(e.store)(async () => {
        for (const now of await j.rows(e.store)) if (now.id === e.id && unsent(now)) await drop(e.id)
      })
    }
    const standings = async (): Promise<readonly journal.Standing<Why>[]> => (await j.all()).map(standingOf)

    // Whether the card `proposal` may be answered: one answered stands as it was answered, in this tab or another of the same
    // browser, and an answer the box refused goes for the new one.
    const unanswered = async (proposal: string): Promise<boolean> => {
      const before = (await j.rows({ type: "Inbox" })).filter(e => answered(e.decision) === proposal)
      const refused = before.filter(e => standingOf(e).type === "Refused")
      if (refused.length < before.length) return false
      for (const e of refused) await drop(e.id)
      return true
    }

    return {
      answer: async (proposal, tap, at, actor, holdMs) => {
        if (!(await unanswered(proposal))) return null
        const decision =
          tap.type === "Vouch"
            ? core.decide(JSON.stringify({ ...tap, proposal }), at, actor)
            : core.decide_answer(proposal, at, actor, JSON.stringify(tap), crypto.getRandomValues(new Uint8Array(ENTROPY)))
        return kept({ type: "Inbox" }, decision, holdOf(holdMs))
      },
      decide: async (chosen, at, actor, holdMs) => {
        const place = placeOf(chosen)
        const decision = core.decide(JSON.stringify(chosen), at, actor)
        // A later act on what a held one is about ends its hold, so the two are written in the order they were made.
        const about = core.decision_subject(decision)
        await j.release(e => data.same(e.store, place) && subject(e) === about)
        return { place, id: await kept(place, decision, holdOf(holdMs)) }
      },
      names: async place => new Set((await j.rows(place)).flatMap(e => e.spelled.map(s => s.name))),
      formed: async (place, id) => {
        const rows = await settle(place)
          .then(() => j.rows(place))
          .catch(() => undefined)
        const row = rows?.find(e => e.id === id)
        if (row === undefined) {
          const names = spelledAs.get(id)
          if (names !== undefined) return spelledNames(names)
          return rows === undefined ? { type: "Unspelled" } : { type: "Gone" }
        }
        if (row.tried.type !== "Failed" || row.tried.why.type !== "Spelling")
          return spelledNames(row.spelled.map(s => s.name))
        if (!(await j.letGo(id).catch(() => false))) return { type: "Unspelled" }
        unsettled.delete(id)
        throw new Error(row.tried.why.why)
      },
      settle,
      forgo: async (place, names) => {
        const gone = new Set(names)
        for (const e of await j.rows(place)) if (e.spelled.some(s => gone.has(s.name))) await drop(e.id)
      },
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
      unsettled: () => [...unsettled].flatMap(([id, u]) => [id, ...u.unkept]),
      undoable: async chain =>
        Object.fromEntries(
          (await j.rows({ type: "Chain", chain })).flatMap((e): readonly (readonly [string, HeldAct])[] => {
            const standing = standingOf(e)
            const { about } = worded(e)
            return standing.type === "Held" && about.type === "Todo" ? [[about.todo, { until: standing.until, row: e.id }]] : []
          }),
        ),
      held: async () =>
        (await j.all()).flatMap((e): readonly Held[] => {
          const s = standingOf(e)
          switch (s.type) {
            case "Held":
              return []
            case "Kept":
              return heldAs(e, () => ({ type: places(e.store).landed() ? "Kept" : "AwaitingCopy" }))
            case "Unmade":
              return heldAs(e, ({ typed }) => (s.why.type === "Spelling" ? { type: "Unwritable", why: s.why.why, typed } : { type: "Unmade" }))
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
        (await j.all())
          .flatMap(e => {
            const s = standingOf(e)
            return s.type === "Unmade" ? [{ ...s, store: e.store.type === "Chain" ? { chain: e.store.chain } : NAME[e.store.type] }] : []
          })
          .sort((a, b) => a.since - b.since)
          .map(({ why, store, since, tries }): UnmadeEntry =>
            why.type === "Unreadable"
              ? { class: "unreadable", store, since: report.naive(since), tries, error: why.error }
              : { class: "spelling", store, since: report.naive(since), tries, error: why.why },
          ),
      release: () => j.release(() => true),
      due: j.due,
      changed: j.changed,
    }
  }
}
export default decisions
