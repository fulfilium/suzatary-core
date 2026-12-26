// Every store the tab holds, in the core's worker: their pulls, the hand-over of what this tab wrote, its refusals,
// and what moved. The page holds none of it.

import { CoreError, unansweredOf } from "./core"
import type { AskStore, Core, Lines, ObjectStore, Proposals, Sealed, TopicReading, TopicStore } from "./core"
import type { BarLine, SyncEvent, SyncTold } from "../wire/generated/core"
import type excluded from "./excluded"
import type heads from "../prodrome/heads"
import ownlines from "./ownlines"
import linesync from "./linesync"
import inboxsync from "./inboxsync"
import content from "../prodrome/content"
import replicalog from "../prodrome/replicalog"
import replicasync from "../prodrome/replicasync"
import stores from "./stores"
import topics from "./topics"
import uploads from "./uploads"
import written from "./written"
import last from "../algebra/last"
import lo from "../algebra/lo"
import once from "../algebra/once"
import serial from "../algebra/serial"
import type rendered from "../app/rendered"
import storereads from "../wire/storereads"
import type { Held, HeldStore, Sealing } from "../wire/generated/pages"
import { measure } from "../prosopon/measure"
import d from "../wire/decoder"
import time from "../app/time"
import copies from "./copies"
import decisions from "./decisions"
import { CONTENT, DEVICE } from "./objects"

export namespace storeset {
  export type Said =
    | { readonly type: "Bars"; readonly lines: readonly BarLine[] }
    | { readonly type: "Moved"; readonly conversations: linesync.Moved }
    // Words of these conversations came to the core: no line moved, so only a reading that answers before its words are
    // held reads again.
    | { readonly type: "Came"; readonly conversations: readonly string[]; readonly whole: readonly string[] }
    | { readonly type: "Refused"; readonly why: string }
    | { readonly type: "Wrote"; readonly names: readonly string[] }

  export type Scope = "Inbox" | "Asks" | "Stream" | "All"

  // A line this tab seals, as a page asks it.
  export type Line = Sealing
  // What a seal tells the page of it: its name, and its conversation, a new one's the id of its opening line.
  export type Told = Pick<Sealed, "name" | "conversation">
  // What the owner asked of a card by tapping it, as the core's `TapAnswer` spells it.
  // A typed value is sealed to the card's key `to` when the tap is made, so no object holds it in the clear.
  export type Tap =
    | { readonly type: "Perform"; readonly note: string; readonly always: boolean }
    | { readonly type: "Value"; readonly note: string; readonly to: string; readonly value: string }
    | { readonly type: "Endorse"; readonly note: string; readonly key: string; readonly signature: string }
    | { readonly type: "Fix" }
    | { readonly type: "Dismiss"; readonly reason: string }
    | { readonly type: "Drop"; readonly reason: string }
  // The stream reads the lines and the topics, never the inbox or the asks, so it does not wait for their restore.
  const SCOPES: { readonly [S in Scope]: readonly stores.Name[] } = { Inbox: ["inbox"], Asks: ["asks"], Stream: ["lines", "topics", "topic-aliases"], All: stores.NAMES }
  const SCOPE_NAMES: readonly Scope[] = ["Inbox", "Asks", "Stream", "All"]

  // A topic write and the names of the objects its events made, kept while the box has not taken them.
  type Kept = { readonly write: topics.Write; readonly at: string; readonly actor: string; readonly names: readonly string[] }
  const Unsent = d.json(d.arr(d.arr(d.obj<{ hash: string; literal: string; keys: readonly string[] }>({ hash: d.str, literal: d.str, keys: d.arr(d.str) }))))


  // The core's two topic stores and their one reading, made once per move of either.
  type Topics = { readonly replicas: { readonly [N in topics.Store]: TopicStore }; readonly reading: TopicReading }

  type T = {
    readonly lines: linesync.T
    readonly inbox: inboxsync.T
    // The device's content rows no store keeps dropped, once every store has heard the box.
    readonly sweep: () => ReturnType<typeof content.keepOnly>
    readonly proposals: () => Proposals
    readonly topics: () => Topics
    // Local-first: a store this device has landed answers at once; one it never landed is waited for until whole.
    readonly ready: (scope: Scope) => Promise<void>
    // Every store pulled, what this tab wrote handed over first; whether every pull ended whole.
    readonly pull: () => Promise<boolean>
    readonly heard: (store: stores.Name, box: heads.Heads) => void
    readonly opened: () => void
    // Whether a page is shown, as the page says: a hidden page may be closed, so every store's log is compacted.
    readonly shown: (on: boolean) => Promise<void>
    // A store dropped and taken again; what the reset could not do.
    readonly reset: (store: stores.Name) => Promise<readonly string[]>
    // `w` written into its store as `actor` and signed, settled before the box hears of it; a refusal arrives as a move.
    readonly write: (w: topics.Write, at: string, actor: string) => Promise<void>
    // `line` sealed as `actor`'s and signed, kept and read at once, handed over behind the answer.
    readonly seal: (line: Line, at: string, actor: string) => Promise<Told>
    // The owner's `tap` of the proposal `proposal`, kept in the journal before any store is read, spelled into the inbox and
    // handed over behind the answer. The card's outcome is the box's, never this tab's.
    readonly tap: (proposal: string, tap: Tap, at: string, actor: string, holdMs: number) => Promise<void>
    // The ask `ask` (a page's `Act` of the box, as JSON), kept the same way; the box performs it once, so an ask whose
    // latest asking still waits for the box is no new ask.
    readonly ask: (ask: string, at: string, actor: string) => Promise<void>
    // The decisions the device keeps: what the report counts of them.
    readonly decisions: decisions.T
    // Every ask a page draws, as JSON: each as its latest asking stands in this tab's asks store.
    readonly asked: () => Promise<string>
    // The names of this device's writes the box has still to answer at `at`: an ask, a tap, a question. None is done with
    // when the box takes it, so the reading that carries its answer is still the person's own.
    readonly unanswered: (at: string) => readonly string[]
    // The person acted on the refusals of the own lines named `lines`: the device lets their words go.
    readonly acted: (lines: readonly string[]) => Promise<void>
    // How many objects the topic stores and the own lines hold that the box has not taken, each restored first.
    readonly owed: () => Promise<number>
    // Every write of these stores the box has not taken or has refused, as the replicas hold them now.
    readonly held: () => readonly Held[]
  }

  const LINE = "line"
  // What the owner reads where a line sealed under older rules is refused, or one the box did not answer: the words stay
  // where they were typed.
  const OUTDATED = "This page is older than the box: reload to send it. Your words stay here."
  const UNANSWERED = "The box did not answer: your words stay here, and the line goes with the next sync."
  type Kind = "Trust" | "Later" | "Final" | "Outdated"
  type Refused = { Refused: { kind: Kind; reason: string } }
  const Answered = d.json(
    d.alt(
      d.alt(d.lit("Unsent"), d.lit("Taken")),
      d.obj<Refused>({ Refused: d.obj<Refused["Refused"]>({ kind: d.oneOf<Kind>({ Trust: null, Later: null, Final: null, Outdated: null }), reason: d.str }) }),
    ),
  )
  // The bytes a seal draws its keys from: one key of 32 for each slot. A line this tab writes holds one, and a seal
  // makes at most two lines (a begun topic's opening and question, an edit's `Again` and question).
  const ENTROPY = 64
  // The topic stores this tab writes, each with the noun a refusal names.
  const NOUNS: { readonly [N in topics.Store]: string } = { topics: "topic", "topic-aliases": "topic's new name" }
  const TAP = "tap"
  const ASK = "ask"
  const listed = <const L extends readonly topics.Store[]>(names: L): L => names
  const WRITTEN = listed(["topics", "topic-aliases"])
  // Every topic store is in the list: a name left out fails to compile here.
  const everyWritten: [Exclude<topics.Store, (typeof WRITTEN)[number]>] extends [never] ? true : never = true
  void everyWritten
  const PLACE: { readonly [N in stores.Written]: HeldStore } = {
    topics: { type: "Topics" },
    "topic-aliases": { type: "TopicAliases" },
    lines: { type: "Lines" },
    inbox: { type: "Inbox" },
    asks: { type: "Asks" },
  }
  const EVERY: readonly stores.Written[] = [...WRITTEN, "asks", "lines", "inbox"]

  export const of = (
    core: Core,
    held: Lines,
    say: (s: Said) => void,
    told: (reader: string, left: excluded.Told) => void,
    blocks: rendered.Device,
    chains: () => readonly content.Owner[] | null,
    synced: (told: SyncTold) => void,
  ): T => {
    const bars = (name: stores.Name, event: SyncEvent): void => synced({ of: "Store", name, event })
    // A store a later epoch started over no longer holds what a reading was ready over, so every reading of it waits
    // again, as for a store never landed, until a pull of it ends whole.
    const replaced = (name: stores.Name) => (): void => {
      for (const s of SCOPE_NAMES) if (SCOPES[s].includes(name)) readies[s].forget()
      const written = WRITTEN.find(w => w === name)
      if (written !== undefined) void rebase(written).catch(failed(written))
      if (name === "inbox" || name === "asks") void restart(name).catch(failed(name))
    }
    const objectStore = <S extends ObjectStore>(name: Exclude<stores.Name, "lines">, store: S, after: () => void = () => {}): { readonly store: S; readonly sync: replicasync.T } => ({
      store,
      sync: replicasync.of(
        {
          name,
          held: store,
          ask: since => storereads.objectsText(name, since),
          form: bytes => replicalog.formOf(core.objects_form(bytes)),
          // A store this tab writes may hold a write not yet sent; the box alone writes the rest.
          holds: name === "asks" || WRITTEN.some(w => w === name) ? "OwnWrites" : "BoxAlone",
          now: time.now,
          device: DEVICE,
        },
        { ...copies.words(name, told), bars: e => bars(name, e), moved: said => (said === "[]" ? undefined : (say({ type: "Moved", conversations: "All" }), after())), replaced: replaced(name) },
      ),
    })

    // Every store's claim on the content rows, so that no store drops what another keeps. The chains' too, once they are
    // named: until then a sweep would drop what a chain keeps.
    const sweep = (): ReturnType<typeof content.keepOnly> => {
      const beside = chains()
      return beside === null ? Promise.resolve(lo.val(null)) : content.keepOnly(CONTENT, [lines.owner, inbox.owner, ...beside])
    }

    const lines = linesync.of(
      held,
      {
        told,
        bars,
        moved: conversations => {
          say({ type: "Moved", conversations })
          writes.heard("lines")
          void reseal().catch(failed("lines"))
        },
        came: (conversations, whole) => say({ type: "Came", conversations, whole }),
        replaced: replaced("lines"),
        sweep,
      },
      blocks,
      bytes => replicalog.formOf(core.lines_form(bytes)),
      core,
      new core.Fetches(),
    )
    const proposals = new core.Proposals()
    const inbox = inboxsync.of(
      proposals,
      { told, bars, moved: () => (say({ type: "Moved", conversations: "All" }), settling({ type: "Inbox" })), replaced: replaced("inbox"), sweep },
      bytes => replicalog.formOf(core.inbox_form(bytes)),
      new core.Fetches(),
    )
    const topicStores: { readonly [N in topics.Store]: { readonly store: TopicStore; readonly sync: replicasync.T } } = {
      topics: objectStore("topics", new core.Memberships()),
      "topic-aliases": objectStore("topic-aliases", new core.TopicAliases()),
    }
    // Read again whenever the asks move: each store this tab writes holds what the asks record as refused.
    const refusedIn = async (asks: ObjectStore): Promise<void> => {
      for (const name of WRITTEN) await writes.settled(name, () => topicStores[name].store.refused_in(asks))
      await writes.settled("lines", () => held.refused_in(asks))
    }
    const asks: { readonly store: AskStore; readonly sync: replicasync.T } = objectStore("asks", new core.Asks(), () => (void refusedIn(asks.store), settling({ type: "Asks" })))
    const engines: { readonly [N in stores.Name]: replicasync.Store } = { lines: lines.engine, inbox: inbox.engine, topics: topicStores.topics.sync, "topic-aliases": topicStores["topic-aliases"].sync, asks: asks.sync }

    const reading = last.of<string, TopicReading>(
      (a, b) => a === b,
      r => r.free(),
    )
    const topicsNow = (): Topics => {
      const replicas = { topics: topicStores.topics.store, "topic-aliases": topicStores["topic-aliases"].store }
      return { replicas, reading: reading(`${replicas.topics.version()}/${replicas["topic-aliases"].version()}`, () => new core.TopicReading(replicas.topics, replicas["topic-aliases"])) }
    }

    const post = (name: stores.Written): written.Entry["post"] => (literals, since, keys) => storereads.post(name, literals, since, keys)
    const entry = (name: topics.Store): written.Entry => ({
      noun: NOUNS[name],
      store: topicStores[name].store,
      exclusive: topicStores[name].sync.exclusive,
      stepped: step => topicStores[name].sync.stepped(step),
      post: post(name),
      signs: () => "Signs",
    })
    const entries: { readonly [N in stores.Written]: written.Entry } = {
      topics: entry("topics"),
      "topic-aliases": entry("topic-aliases"),
      // The lines take their turns in their own engine and under the device's lock (`ownlines`).
      lines: { noun: LINE, store: held, exclusive: f => f(), stepped: lines.ownStepped, post: post("lines"), ready: uploads.ready, signs: () => "Signs", told: { seen: keys => ownlines.seen(core, keys), told: ownlines.told } },
      inbox: { noun: TAP, store: proposals, exclusive: inbox.engine.exclusive, stepped: step => inbox.engine.stepped(step), post: post("inbox"), signs: () => "Signs", settle: () => decided.settle({ type: "Inbox" }).then(s => s.unmade) },
      asks: { noun: ASK, store: asks.store, exclusive: asks.sync.exclusive, stepped: step => asks.sync.stepped(step), post: post("asks"), signs: () => "Signs", settle: () => decided.settle({ type: "Asks" }).then(s => s.unmade) },
    }
    const writes = written.of<stores.Written>(core, name => entries[name], why => say({ type: "Refused", why }), names => say({ type: "Wrote", names }))
    // `f` alone on this device over all it keeps of `name`: under the device's lock, in the store's turn, after the frames
    // other tabs kept are read, so what another tab spelled is seen. Only work on the device is done under the lock: what
    // the reading lacks is fetched before it, and where more is lacking once the frames are read the lock is let go first.
    const alone = (name: stores.Written, sync: replicasync.T, fetched: () => Promise<boolean>, lacking: () => number): decisions.Lends["turn"] => async f => {
      for (;;) {
        const whole = await fetched()
        const turn = await ownlines.granted(`settle/${name}`, () =>
          sync.exclusive(async () => {
            await sync.read()
            return whole && lacking() > 0 ? null : { did: await f() }
          }),
        )
        if (turn === null) return null
        if (turn.ran !== null) return turn.ran.did
      }
    }
    // Why the inbox's lacking objects could not be fetched, for the decision that needs them.
    let unfetched = ""
    // What a person decided, kept before any store is read; each store settles its kept decisions before every hand-over,
    // and again whenever it hears the box, so a decision no object spells yet is spelled as soon as its store reads.
    const decided = decisions.of(
      core,
      {
        Inbox: {
          turn: alone("inbox", inbox.engine, () => inbox.whole().then(() => true, (x: unknown) => ((unfetched = lo.reason(x)), false)), inbox.lacking),
          restored: inbox.engine.sync.restored,
          landed: inbox.engine.sync.landed,
          seen: names => proposals.seen(names),
          own: async (events, named) => {
            if (inbox.lacking() > 0) throw new Error(unfetched)
            return writes.own("inbox", proposals, events, named, frame => inbox.engine.kept(frame))
          },
          ended: decision => proposals.card_ended(decision),
        },
        Asks: {
          turn: alone("asks", asks.sync, () => Promise.resolve(true), () => 0),
          restored: asks.sync.sync.restored,
          landed: asks.sync.sync.landed,
          seen: names => asks.store.seen(names),
          own: (events, named) => writes.own("asks", asks.store, events, named, frame => asks.sync.kept(frame)),
          waits: decision => asks.store.waits_for(decision),
        },
      },
      time.now,
    )
    // The cards draw from where each decision stands, so a decision kept, spelled or let go moves them.
    decided.changed(() => say({ type: "Moved", conversations: "All" }))
    // A hand-over that failed is said, and the next sync tries it again.
    const failed = (name: stores.Written) => (e: unknown): void =>
      say({ type: "Refused", why: `This tab's ${name === "lines" ? LINE : name === "inbox" ? TAP : name === "asks" ? ASK : NOUNS[name]} writes were not handed over (${lo.reason(e)}); the next sync tries again.` })
    // A store that heard the box settles its kept decisions: those the box took are let go, and those a reset undid
    // are spelled again and handed over.
    const settling = (at: decisions.Place): void => {
      const name = decisions.NAME[at.type]
      void decided.settle(at).then(s => (s.spelled > 0 ? void writes.handOver(name).catch(() => {}) : undefined)).catch(failed(name))
    }
    // The hold on an answer ends when it runs out, and at once when the page is hidden: a hidden page may be closed.
    decided.due(() => settling({ type: "Inbox" }))
    const released = (): Promise<void> => decided.release().then(() => settling({ type: "Inbox" }))
    // A line another tab kept is handed over here too (the box answers `already` to the second), only when the row
    // brought something new.
    ownlines.heard(() => void lines.ownHeard().then(fresh => (fresh ? writes.handOver("lines") : undefined)).catch(failed("lines")))
    // Every other hand-over of the lines reads the device's row first, so a missed wake waits for no load.
    const handOverLines = (): Promise<void> => lines.ownHeard().then(() => writes.handOver("lines"))

    // Which stores a reading has asked for so far: a reconnect pulls those alone.
    const wanted = new Set<"Inbox" | "Asks" | "All">()

    // The inbox beside the lines, and again once the lines are pulled, since the box files a proposal before the line
    // naming it. The topic stores beside them after their hand-over, and the asks after those posts.
    const all = (): Promise<boolean> => {
      wanted.add("All")
      const topicPulls = Promise.all(
        WRITTEN.map(name =>
          topicStores[name].sync.sync.restored
            .get()
            .then(() => writes.handOver(name))
            .catch(failed(name))
            .then(() => topicStores[name].sync.want()),
        ),
      )
      const asked = topicPulls.then(ts => asksPulled().then(a => ts.every(t => t) && a))
      // A refusal the load found that the person was not told of yet is said once the lines are pulled, their words with it.
      const linesPulled = lines.engine.sync.restored
        .get()
        .then(() => writes.handOver("lines"))
        .catch(failed("lines"))
        .then(() => lines.engine.want())
        .then(pulled => {
          void writes.said("lines").catch(failed("lines"))
          return pulled
        })
      const inboxBeside = inboxHandedOver().then(() => inbox.engine.want())
      return Promise.all([linesPulled, inboxBeside]).then(([l]) => inbox.engine.want().then(i => asked.then(t => l && i && t)))
    }
    // The taps this device kept are handed over before the inbox is pulled again, so the pull holds them as the box's.
    const inboxHandedOver = (): Promise<void> => inbox.engine.sync.restored.get().then(() => writes.handOver("inbox")).catch(failed("inbox"))
    // The asks after what this tab asked is handed over, so the pull holds it as the box's.
    const asksPulled = (): Promise<boolean> =>
      asks.sync.sync.restored
        .get()
        .then(() => writes.handOver("asks"))
        .catch(failed("asks"))
        .then(() => asks.sync.want())
    // The asks alone, for a page that draws the box's answers to asks: the box's answer comes only by a pull.
    const asksOnly = (): Promise<boolean> => {
      wanted.add("Asks")
      return asksPulled()
    }
    // The inbox alone; a move pulls the rest too once a reading asked for all.
    const inboxOnly = (): Promise<boolean> => {
      wanted.add("Inbox")
      return inboxHandedOver().then(() => inbox.engine.want())
    }

    const pulls: { readonly [W in "Inbox" | "Asks" | "All"]: () => Promise<boolean> } = { Inbox: inboxOnly, Asks: asksOnly, All: all }

    // A store is ready once it is restored, and, where it never landed, once a pull of it ended whole.
    const readyOf = (names: readonly stores.Name[], pulling: () => Promise<boolean>): once.T<void> =>
      once.of(() =>
        Promise.all(
          names.map(name => {
            const sync = engines[name].sync
            return sync.restored.get().then(() => (sync.landed() ? [] : [name]))
          }),
        ).then(unlanded => {
          void pulling()
          return Promise.all(unlanded.flat().map(name => engines[name].sync.whole())).then(() => undefined)
        }),
      )
    const readies: { readonly [S in Scope]: once.T<void> } = { Inbox: readyOf(SCOPES.Inbox, inboxOnly), Asks: readyOf(SCOPES.Asks, asksOnly), Stream: readyOf(SCOPES.Stream, all), All: readyOf(SCOPES.All, all) }

    // The writes of each topic store whose events the box has not taken: one a later epoch of the store strands is planned
    // again over the new epoch's reading (`rebase`).
    const unsentWrites: { [N in topics.Store]: Kept[] } = { topics: [], "topic-aliases": [] }
    const unsentNames = (store: { readonly unsent: () => string }): ReadonlySet<string> => {
      const posts = Unsent(store.unsent())
      if (posts.type === "Error") throw new CoreError(`a topic store's unsent objects: unexpected shape (${posts.e})`)
      return new Set(posts.v.flatMap(piece => piece.map(o => o.hash)))
    }

    // The writes that wait on what the box no longer holds, read from the store as it stands. A write that is only unsent is
    // left alone: once let go it is sent only if it is written again.
    const Stranded = d.json(d.arr(d.str))
    const strandedIn = (store: { readonly stranded: () => string }): readonly string[] => {
      const stranded = Stranded(store.stranded())
      if (stranded.type === "Error") throw new CoreError(`a store's stranded writes: unexpected shape (${stranded.e})`)
      return stranded.v
    }
    const strandedUnsent = (store: { readonly unsent: () => string; readonly stranded: () => string }): ReadonlySet<string> => {
      const unsent = unsentNames(store)
      return new Set(strandedIn(store).filter(n => unsent.has(n)))
    }

    // Once the store's new epoch is whole, each stranded write is let go and written again, in order; the rest is handed over.
    const rebase = async (name: topics.Store): Promise<void> => {
      await readies.All.get()
      const { store, sync } = topicStores[name]
      const again = await sync.exclusive(async () => {
        const unsent = unsentNames(store)
        const stranded = strandedUnsent(store)
        const gone = (k: Kept): boolean => k.names.some(n => stranded.has(n))
        const live = unsentWrites[name].filter(gone)
        unsentWrites[name] = unsentWrites[name].filter(k => !gone(k) && k.names.some(n => unsent.has(n)))
        if (live.length > 0) await sync.kept(store.let_go(JSON.stringify(live.flatMap(k => k.names.filter(n => stranded.has(n))))))
        return live
      })
      for (const k of again) await write(k.write, k.at, k.actor)
      await writes.handOver(name)
    }

    // The decisions of the inbox and the asks are kept in the journal, which spells each into its store. Once the store's new
    // epoch is whole, the stranded objects are let go, and the journal spells their decisions again over the new reading; a
    // decision whose target the new epoch no longer holds is refused with the box's sentence (`decisions`).
    const restart = async (name: (typeof decisions.NAME)[decisions.Place["type"]]): Promise<void> => {
      await readies.All.get()
      const { store, exclusive, kept } = name === "inbox" ? { store: proposals, exclusive: inbox.engine.exclusive, kept: inbox.engine.kept } : { store: asks.store, exclusive: asks.sync.exclusive, kept: asks.sync.kept }
      await exclusive(async () => {
        const stranded = strandedUnsent(store)
        if (stranded.size > 0) await kept(store.let_go(JSON.stringify([...stranded])))
      })
      // A hand-over settles the kept decisions first, so what was let go is spelled again and posted with the rest.
      await writes.handOver(name)
    }

    // The lines this tab sealed and the box has not taken, as they were asked, are kept in the device's row beside their
    // records. A later epoch of the lines holds none of what they rest on, so each stranded one is let go, as a line the box
    // refused for good is, and sealed again over the new reading, in order. Only a line that rests on a line the box no
    // longer holds is sealed again: one whose parents stayed may be on its way, and no question is asked twice.
    // Read from the state at every move of the lines, so it holds whichever of the epoch and the device's records comes last,
    // one run at a time, so two moves in a row claim no ask twice where the device's lock is not had.
    const reseal = serial.of(async (): Promise<void> => {
      if (strandedIn(held).length === 0) return
      await readies.All.get()
      // Claimed under the device's lock, over the row as it stands: an ask another tab claimed is let go here already.
      const live = await ownlines.device(ownlines.LOCK, async () => {
        await lines.ownNow()
        const records = await ownlines.kept()
        if (records.type === "Error") throw new CoreError(`the device's own lines do not read: ${records.e}`)
        const live = ownlines.askedOf(core, records.v, strandedIn(held))
        if (live.length === 0) return live
        const claimed = await ownlines.acted(core, live.map(k => k.name))
        if (claimed.type === "Error") throw new CoreError(`the stranded asks were not marked acted on: ${claimed.e}`)
        await lines.ownNow()
        return live
      })
      if (live.length === 0) return
      await lines.ownHeard()
      for (const k of live) {
        await sealAsked(k.line, false, k.at, k.actor).catch((e: unknown) =>
          say({ type: "Refused", why: `A line asked before the box rewrote its stores was not sealed again (${lo.reason(e)}); ask it again.` }))
      }
    })

    // Each event planned for `w`, sealed, signed and kept in one move; handed over behind the answer.
    const write = async (w: topics.Write, at: string, actor: string): Promise<void> => {
      const name = topics.store(w)
      const measured = async <A>(step: string, f: () => A | Promise<A>): Promise<A> => {
        const start = performance.now()
        const a = await f()
        measure(`write:${step}`, start, { store: name })
        return a
      }
      await measured("ready", () => readies.All.get())
      const { store, sync } = topicStores[name]
      // Planned, sealed, signed and kept in the store's turn, so the reading planned from is the one written over.
      const signed = await sync.exclusive(async () => {
        const events = await measured("plan", () => topics.plan(topicsNow().reading, w, at, actor))
        const before = unsentNames(store)
        const kept = await measured("keep", () => writes.own(name, store, events, async () => true, frame => sync.kept(frame)))
        const names = [...unsentNames(store)].filter(n => !before.has(n))
        if (names.length > 0) unsentWrites[name].push({ write: w, at, actor, names })
        return kept
      })
      if (signed.type === "Partly") say({ type: "Refused", why: `This tab's ${NOUNS[name]} was kept unsigned (${signed.why}); the next sync signs it.` })
      void writes.handOver(name).catch(failed(name))
    }

    // Sealed in the worker, so the first seal's compiling of the scrub's patterns is off the page's thread. A rename, a
    // question, a stop, an `Again` and a topic begun with its question are answered at once and handed over behind the
    // answer. A setup is answered once the box holds it, since what a page does next (the setup's note) is the box's.
    const seal = (line: Line, at: string, actor: string): Promise<Told> => sealAsked(JSON.stringify(line), line.type === "SetUp", at, actor)
    // `text` is a line's JSON as the device's row keeps it; a setup is answered once the box holds it.
    const sealAsked = async (text: string, setUp: boolean, at: string, actor: string): Promise<Told> => {
      const start = performance.now()
      const part = async <A>(name: string, f: () => Promise<A>): Promise<A> => {
        const begun = performance.now()
        const a = await f()
        measure(`seal:${name}`, begun, { store: "lines" })
        return a
      }
      await part("ready", () => readies.All.get())
      // A SEAL, one step under the device's lock: the device's row read into the core, the core's seal (which asks
      // whether the conversation is held with no wait before it, so a reset that lands meanwhile is seen), the new lines
      // signed, and lines and signatures kept in one write of the row, which publishes their move. The seal answers once
      // that write is done: no draw sees a line kept and not signed. A line rests on every other tab's lines, the
      // device's lines being one chain. Without the lock (no Web Locks, or a holder frozen past `ownlines.LOCK_MS`)
      // this is per tab: two tabs sealing at once write two lines resting on nothing of each other.
      //
      // A seal answers which: sealed, or not sealed for a cause a pull may cure (a conversation the tab does not hold:
      // opened a moment ago, by another device, or a reset that landed meanwhile; one resting on a line the tab does not
      // hold; or no pull landed since a reset, which a topic begun or a setup needs). That one is pulled and the seal tried
      // again, once, outside the lock. Anything else is the seal's own failure, never tried again: after the core sealed,
      // a second try would seal a second line. A signature that fails is no failure of the seal: the line is kept
      // unsigned, and the hand-over signs it.
      type Attempt = { readonly type: "Sealed"; readonly sealed: Told } | { readonly type: "Unheld"; readonly why: string }
      const sealOnce = (): Promise<Attempt> => {
        const asked = performance.now()
        return ownlines.device(ownlines.LOCK, async (): Promise<Attempt> => {
          measure("seal:lock", asked, { store: "lines" })
          await part("row", () => lines.ownNow())
          // Its keys drawn here; kept on the device and read at once, a begun topic's two lines and an edit's in one move.
          const sealing = performance.now()
          const sealed = held.seal(text, at, actor, crypto.getRandomValues(new Uint8Array(ENTROPY)))
          measure("seal:core", sealing, { store: "lines" })
          switch (sealed.type) {
            case "Unheld": {
              const why = sealed.why
              sealed.free()
              return { type: "Unheld", why }
            }
            case "Sealed": {
              const kept = { name: sealed.name, conversation: sealed.conversation }
              const signed = await part("sign", () => writes.signatures("lines"))
              if (signed.type === "Partly") say({ type: "Refused", why: `This tab's ${LINE} was kept unsigned (${signed.why}); the next sync signs it.` })
              await part("keep", () => lines.ownKeep([sealed, ...signed.made]))
              return { type: "Sealed", sealed: kept }
            }
          }
        })
      }
      const first = await sealOnce()
      // A pull that fails (offline) is no answer of its own: the second try says what the seal lacks.
      const attempt = first.type === "Sealed" ? first : await part("pull", () => lines.engine.want().catch(() => false)).then(sealOnce)
      if (attempt.type === "Unheld") throw new Error(attempt.why)
      const answer = attempt.sealed
      measure("write:seal", start, { store: "lines" })
      if (!setUp) {
        void handOverLines().catch(failed("lines"))
        return answer
      }
      await handOverLines()
      const said = Answered(held.answer(answer.name))
      if (said.type === "Error") throw new Error(`the box's answer to a line: ${said.e}`)
      const v = said.v
      if (v === "Taken") return answer
      throw new Error(v === "Unsent" ? UNANSWERED : v.Refused.kind === "Outdated" ? OUTDATED : v.Refused.reason)
    }

    // The owner's tap, kept in the journal before any store is read: it answers once the device holds it. The inbox then
    // spells it over the heads of the proposal's register, signs it and hands it over, as it does every decision it holds. A
    // hand-over that fails is tried again by the pacer, and the shell's mark says so once it is late: no toast speaks for it.
    const tap = async (proposal: string, answer: Tap, at: string, actor: string, holdMs: number): Promise<void> => {
      const row = await decided.answer(proposal, answer, at, actor, holdMs)
      if (row !== null) say({ type: "Wrote", names: [row] })
      void writes.handOver("inbox").catch(() => {})
    }

    // An ask kept or read in this tab wants the asks pulled: a tab that wanted the inbox alone (the home page) or nothing
    // (the mail page) would never hear the box's answer.
    const hearsAsks = (): void => void readies.Asks.get().catch(() => {})

    // The ask, kept the same way; the box performs it once and answers it, and the answer is read from the store.
    const ask = async (text: string, at: string, actor: string): Promise<void> => {
      hearsAsks()
      say({ type: "Wrote", names: [await decided.ask(text, at, actor)] })
      void writes.handOver("asks").catch(() => {})
    }

    const asked = async (): Promise<string> => {
      hearsAsks()
      await asks.sync.sync.restored.get()
      return asks.store.asked()
    }

    const acted = async (names: readonly string[]): Promise<void> => {
      const kept = await ownlines.acted(core, names)
      if (kept.type === "Error") say({ type: "Refused", why: `What you did with a refused ${LINE} was not kept on this device (${kept.e}); a reload shows it again.` })
      await lines.ownStepped({ delta: new TextEncoder().encode("[]"), moved: held.acted(JSON.stringify(names)), free: () => {} })
    }

    return {
      lines,
      proposals: () => proposals,
      inbox,
      sweep,
      topics: topicsNow,
      ready: scope => readies[scope].get(),
      pull: all,
      heard: (store, box) => engines[store].heard(box),
      opened: () => void (wanted.has("All") ? all() : Promise.all([...wanted].map(w => pulls[w]()))),
      shown: on => Promise.all([on ? Promise.resolve() : released(), lines.shown(on), inbox.shown(on), asks.sync.shown(on), ...WRITTEN.map(name => topicStores[name].sync.shown(on))]).then(() => undefined),
      reset: store => engines[store].reset(),
      write,
      seal,
      tap,
      ask,
      decisions: decided,
      asked,
      unanswered: at => unansweredOf(core, asks.store, proposals, held, at),
      acted,
      owed: async () => {
        await Promise.all([...WRITTEN.map(name => topicStores[name].sync.sync.restored.get()), asks.sync.sync.restored.get()])
        await lines.ownHeard()
        await inbox.engine.sync.restored.get()
        return EVERY.reduce((n, name) => n + writes.held(name).length, 0)
      },
      held: () => EVERY.flatMap(name => replicasync.held(entries[name].store).map((h): Held => ({ store: PLACE[name], name: h.name, standing: h.standing }))),
    }
  }
}
export default storeset
