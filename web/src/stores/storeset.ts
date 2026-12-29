// Every store the tab holds, in the core's worker: their pulls, the hand-over of what this tab wrote, its refusals,
// and what moved. The page holds none of it.

import { unansweredOf } from "./core"
import type { AskStore, Core, Lines, ObjectStore, Proposals, Todos, TopicReading, TopicStore } from "./core"
import type { BarLine, SyncEvent, SyncTold, Told } from "../wire/generated/core"
import type heads from "../prodrome/heads"
import ownlines from "./ownlines"
import linesync from "./linesync"
import inboxsync from "./inboxsync"
import content from "../prodrome/content"
import replicalog from "../prodrome/replicalog"
import replicasync from "../prodrome/replicasync"
import signer from "./signer"
import stores from "./stores"
import uploads from "./uploads"
import written from "./written"
import last from "../algebra/last"
import lo from "../algebra/lo"
import once from "../algebra/once"
import type rendered from "../app/rendered"
import storereads from "../wire/storereads"
import type { Held, Sealing } from "../wire/generated/pages"
import { measure } from "../prosopon/measure"
import d from "../wire/decoder"
import answers from "../wire/generated/answers"
import spoken from "../wire/generated/spoken"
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
  // What a seal tells the page: the conversation the line is of.
  export type LineTold = { readonly conversation: string }
  // The row the journal keeps a decision under, and the todo a change is about once an object spells it: for a new one,
  // the id the core gave it.
  export type Decided = { readonly row: string; readonly todo: string | null }
  // What the owner asked of a card by tapping it, as the core's `TapAnswer` spells it.
  // A typed value is sealed to the card's key `to` when the tap is made, so no object holds it in the clear.
  export type Tap =
    | { readonly type: "Perform"; readonly note: string; readonly always: boolean }
    | { readonly type: "Value"; readonly note: string; readonly to: string; readonly value: string }
    // A card that asks to trust a new device, answered yes: this device's key signs that `key` writes as `writes_as`.
    | { readonly type: "Vouch"; readonly note: string; readonly writes_as: string; readonly key: string }
    | { readonly type: "Fix" }
    | { readonly type: "Dismiss"; readonly reason: string }
    | { readonly type: "Drop"; readonly reason: string }
  // The stream reads the lines and the topics, never the inbox or the asks, so it does not wait for their restore.
  const SCOPES: { readonly [S in Scope]: readonly stores.Name[] } = { Inbox: ["inbox"], Asks: ["asks"], Stream: ["lines", "topics", "topic-aliases"], All: stores.NAMES }
  const SCOPE_NAMES: readonly Scope[] = ["Inbox", "Asks", "Stream", "All"]

  // The topic stores this tab writes.
  const WRITTEN: readonly ["topics", "topic-aliases"] = ["topics", "topic-aliases"]
  type TopicName = (typeof WRITTEN)[number]

  // The core's two topic stores and their one reading, made once per move of either.
  type Topics = { readonly replicas: { readonly [N in TopicName]: TopicStore }; readonly reading: TopicReading }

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
    // `line` sealed as `actor`'s and signed, kept and read at once, handed over behind the answer.
    readonly seal: (line: Line, at: string, actor: string) => Promise<LineTold>
    // The owner's `tap` of the proposal `proposal`, kept in the journal before any store is read, spelled into the inbox and
    // handed over behind the answer. The card's outcome is the box's, never this tab's.
    readonly tap: (proposal: string, tap: Tap, at: string, actor: string, holdMs: number) => Promise<void>
    // What a person chose, kept the same way. The box performs an ask once, so an ask whose latest asking still waits for the
    // box is no new ask. A change a form made is spelled before this answers where its store can be, and rejects in the core's
    // words, nothing kept, where the core refuses it.
    readonly decide: (chosen: decisions.Chosen, at: string, actor: string, holdMs: number) => Promise<Decided>
    // The decisions the device keeps: what the report counts of them.
    readonly decisions: decisions.T
    // One row of the outbox given up by the person: a decision not spelled yet, or a write the box refused.
    readonly letGoRow: (id: string) => Promise<void>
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

  // What the owner reads where a line sealed under older rules is refused, or one the box did not answer: the words stay
  // where they were typed.
  const OUTDATED = "This page is older than the box: reload to send it. Your words stay here."
  const LET_GO = "This line was let go before it was sent."
  const UNANSWERED = "The box did not answer: your words stay here, and the line goes with the next sync."
  const NOT_HELD = "This tab no longer holds this line: look in your list before you try again."
  // The bytes a seal draws its keys from: one key of 32 for each slot. A line this tab writes holds one, and a seal
  // makes at most two lines (a begun topic's opening and question, an edit's `Again` and question).
  const ENTROPY = 64
  // The noun a sentence about a write of each store names.
  const WHAT: { readonly [N in stores.Written]: string } = { topics: "topic", "topic-aliases": "topic's new name", lines: "line", inbox: "tap", asks: "ask" }
  const PLACE: { readonly [N in stores.Written]: decisions.Lone } = {
    topics: { type: "Topics" },
    "topic-aliases": { type: "TopicAliases" },
    lines: { type: "Lines" },
    inbox: { type: "Inbox" },
    asks: { type: "Asks" },
  }
  const EVERY: readonly stores.Written[] = [...WRITTEN, "asks", "lines", "inbox"]

  // The todo chains as the stores beside them need them: what they keep of the device's content, each as a decision is
  // spelled into it, and the reading of the first.
  type Chains = {
    readonly owners: () => readonly content.Owner[] | null
    readonly lends: (chain: string) => decisions.Lends
    readonly handOver: (chain: string) => Promise<void>
    readonly first: () => Promise<Todos>
    // The todo the first of the unsent changes `names` is about.
    readonly todoOf: (chain: string, names: readonly string[]) => string | null
  }

  export const of = (
    core: Core,
    held: Lines,
    say: (s: Said) => void,
    told: (reader: string, left: Told) => void,
    blocks: rendered.Device,
    chains: Chains,
    synced: (told: SyncTold) => void,
  ): T => {
    const bars = (name: stores.Name, event: SyncEvent): void => synced({ of: "Store", name, event })
    // A store a later epoch started over no longer holds what a reading was ready over, so every reading of it waits
    // again, as for a store never landed, until a pull of it ends whole.
    const replaced = (name: stores.Name) => (): void => {
      for (const s of SCOPE_NAMES) if (SCOPES[s].includes(name)) readies[s].forget()
      if (name !== "lines") void restart(name).catch(failed(name))
    }
    const objectStore = <S extends ObjectStore>(name: TopicName | "asks", store: S, after: () => void = () => {}): { readonly store: S; readonly sync: replicasync.T } => ({
      store,
      sync: replicasync.of(
        {
          name,
          held: store,
          ask: since => storereads.objectsText(name, since),
          form: bytes => replicalog.formOf(core.objects_form(bytes)),
          holds: "OwnWrites",
          now: time.now,
          device: DEVICE,
        },
        { ...copies.words(name, told), bars: e => bars(name, e), moved: said => (said === "[]" ? undefined : (say({ type: "Moved", conversations: "All" }), after())), replaced: replaced(name) },
      ),
    })

    // Every store's claim on the content rows, so that no store drops what another keeps. The chains' too, once they are
    // named: until then a sweep would drop what a chain keeps.
    const sweep = (): ReturnType<typeof content.keepOnly> => {
      const beside = chains.owners()
      return beside === null ? Promise.resolve(lo.val(null)) : content.keepOnly(CONTENT, [lines.owner, inbox.owner, ...beside])
    }

    const lines = linesync.of(
      held,
      {
        told,
        bars,
        moved: conversations => {
          say({ type: "Moved", conversations })
          void writes.heard("lines").catch(() => {})
          settling("lines")
          if (strandedIn(held).length > 0) void restart("lines").catch(failed("lines"))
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
      { told, bars, moved: () => (say({ type: "Moved", conversations: "All" }), settling("inbox")), replaced: replaced("inbox"), sweep },
      bytes => replicalog.formOf(core.inbox_form(bytes)),
      new core.Fetches(),
    )
    const topicStores: { readonly [N in TopicName]: { readonly store: TopicStore; readonly sync: replicasync.T } } = {
      topics: objectStore("topics", new core.Memberships(), () => settling("topics")),
      "topic-aliases": objectStore("topic-aliases", new core.TopicAliases(), () => settling("topic-aliases")),
    }
    // Read again whenever the asks move: each store this tab writes holds what the asks record as refused.
    const refusedIn = async (asks: ObjectStore): Promise<void> => {
      for (const name of WRITTEN) await writes.settled(name, () => topicStores[name].store.refused_in(asks))
      await writes.settled("lines", () => held.refused_in(asks))
    }
    const asks: { readonly store: AskStore; readonly sync: replicasync.T } = objectStore("asks", new core.Asks(), () => (void refusedIn(asks.store), settling("asks")))
    // The stores one engine writes whole. The lines keep their own words in the device's row as well (`ownlines`).
    const own = { inbox: { store: proposals, sync: inbox.engine }, asks, ...topicStores }
    type Own = keyof typeof own
    const engines: { readonly [N in stores.Name]: replicasync.Store } = { lines: lines.engine, inbox: inbox.engine, topics: topicStores.topics.sync, "topic-aliases": topicStores["topic-aliases"].sync, asks: asks.sync }

    const reading = last.of<string, TopicReading>(
      (a, b) => a === b,
      r => r.free(),
    )
    const topicsNow = (): Topics => {
      const replicas = { topics: topicStores.topics.store, "topic-aliases": topicStores["topic-aliases"].store }
      return { replicas, reading: reading(`${replicas.topics.version()}/${replicas["topic-aliases"].version()}`, () => new core.TopicReading(replicas.topics, replicas["topic-aliases"])) }
    }

    const posts = (name: stores.Written): Pick<written.Entry, "noun" | "post" | "signs" | "settle"> => ({
      noun: WHAT[name],
      post: (literals, since, keys) => storereads.post(name, literals, since, keys),
      signs: () => "Signs",
      settle: () => decided.settle(PLACE[name]).then(s => s.again),
    })
    const entry = (name: Own): written.Entry => ({ ...posts(name), store: own[name].store, exclusive: own[name].sync.exclusive, stepped: step => own[name].sync.stepped(step) })
    const entries: { readonly [N in stores.Written]: written.Entry } = {
      topics: entry("topics"),
      "topic-aliases": entry("topic-aliases"),
      // The lines take their turns in their own engine and under the device's lock (`ownlines`).
      lines: { ...posts("lines"), store: held, exclusive: f => f(), stepped: lines.ownStepped, ready: uploads.ready, told: { seen: keys => ownlines.seen(core, keys), told: ownlines.told } },
      inbox: { ...entry("inbox"), drawn: true },
      asks: { ...entry("asks"), drawn: true },
    }
    const writes = written.of<stores.Written>(core, name => entries[name], why => say({ type: "Refused", why }), names => say({ type: "Wrote", names }))
    // An answer and an ask are one event each, whatever the store holds.
    const oneEvent = (decision: string): Promise<(lost: readonly string[]) => readonly string[]> => Promise.resolve(lost => (lost.length > 0 ? lost : [core.decision_event(decision)]))
    // A decision is spelled into a store in its turn, and what it appends is kept in one frame.
    const lend = (name: Own, events: (decision: string) => Promise<(lost: readonly string[]) => readonly string[]>, whole: decisions.Fetches = decisions.NOTHING): decisions.Lends => {
      const { store, sync } = own[name]
      return {
        turn: decisions.alone(name, sync, whole),
        restored: sync.sync.restored,
        landed: sync.sync.landed,
        seen: names => store.seen(names),
        planner: decisions.planned(async (made, named) => {
          whole.readsWhole()
          return writes.own(name, written.appended(store, made), named, frame => sync.kept(frame))
        }, events),
      }
    }
    // A change of a topic is planned over the reading of both topic stores, so it settles once both are read.
    const topicLends = (name: TopicName): decisions.Lends => ({
      ...lend(name, async decision => {
        const { reading } = topicsNow()
        return () => d.orThrow("a topic plan", reading.spell(decision), d.arr(d.str))
      }),
      restored: { get: () => Promise.all(WRITTEN.map(n => topicStores[n].sync.sync.restored.get())).then(() => undefined) },
      landed: () => WRITTEN.every(n => topicStores[n].sync.sync.landed()),
    })
    // The conversation each line this tab spelled opens, by the line's first name: read while the line is the tab's own,
    // which it may stop being before the tap is answered.
    const opened = new Map<string, string>()

    const lends: { readonly [T in decisions.Lone["type"]]: decisions.Lends } = {
      Inbox: {
        // A vouch is signed over the registration the first chain holds, by this device's own key. It is planned under
        // the inbox's lock, so it asks the box for nothing.
        ...lend("inbox", async decision => {
          if (decisions.chose(decision) !== "Vouch") return oneEvent(decision)
          const todos = await chains.first()
          const key = await signer.held()
          if (key.type !== "Held") throw new Error(`this browser cannot sign (${key.e})`)
          const signature = await signer.sign(key.key, todos.vouching(decision))
          return lost => (lost.length > 0 ? lost : [core.vouched(decision, key.key.public, signature)])
        }, decisions.fetches(inbox.whole, inbox.lacking)),
        ended: decision => proposals.card_ended(decision),
      },
      Asks: { ...lend("asks", oneEvent), waits: decision => asks.store.waits_for(decision) },
      Topics: topicLends("topics"),
      TopicAliases: topicLends("topic-aliases"),
      Lines: {
        // The device's row is read into the core first, under the lock its writers take.
        turn: async f => {
          const turn = await ownlines.granted(ownlines.LOCK, async () => {
            await lines.ownNow()
            return f()
          })
          return turn === null ? { type: "Busy" } : { type: "Ran", did: turn.ran }
        },
        restored: lines.engine.sync.restored,
        landed: lines.engine.sync.landed,
        seen: names => held.seen(names),
        // An edit is two lines, the second resting on the first.
        whole: names => lines.ownTaken(held.let_go(JSON.stringify(names))),
        // A line is sealed whole each time it is spelled, with new keys. A conversation this tab does not hold is one a
        // pull may bring, so that decision waits; any other refusal is the core's word on it.
        planner: async decision => {
          const sealed = await lo.of((async () => held.seal(decision, crypto.getRandomValues(new Uint8Array(ENTROPY))))())
          if (sealed.type === "Error") return () => { throw new Error(sealed.e) }
          const line = sealed.v
          if (line.type === "Unheld") {
            const why = line.why
            line.free()
            throw new Error(why)
          }
          const names = d.orThrow("a sealed line's names", line.names, d.arr(d.str))
          const made: written.Made = { names, unsigned: names, writing: signatures => held.writing(line, JSON.stringify(signatures)) }
          const own = async (named: written.Named): Promise<void> => {
            await writes.own("lines", made, named, lines.ownTaken)
            const [name] = names
            const conversation = name === undefined ? undefined : held.line_of(name)
            if (name !== undefined && conversation !== undefined) opened.set(name, conversation)
          }
          return () => ({ events: names, own: named => own(named).finally(() => line.free()) })
        },
      },
    }
    // What a person decided, kept before any store is read; each store settles its kept decisions before every hand-over,
    // and again whenever it hears the box, so a decision no object spells yet is spelled as soon as its store reads.
    const decided = decisions.of(core, at => (at.type === "Chain" ? chains.lends(at.chain) : lends[at.type]), time.now)
    // The cards draw from where each decision stands, so a decision kept, spelled or let go moves them.
    decided.changed(() => say({ type: "Moved", conversations: "All" }))
    // A hand-over that failed is said, and the next sync tries it again.
    const failed = (name: stores.Written) => (e: unknown): void => say({ type: "Refused", why: `This tab's ${WHAT[name]} writes were not handed over (${lo.reason(e)}); the next sync tries again.` })
    const handOver = (at: decisions.Place): Promise<void> => (at.type === "Chain" ? chains.handOver(at.chain) : writes.handOver(decisions.NAME[at.type]))
    // A store that heard the box settles its kept decisions: those the box took are let go, and those
    // whose objects a store started over lost are spelled again and handed over. A hand-over settles first and paces itself, so
    // it is also what tries again.
    const settling = (name: stores.Written): void =>
      void decided.settle(PLACE[name]).then(s => (s.spelled > 0 || s.again ? void writes.handOver(name).catch(() => {}) : undefined)).catch(failed(name))
    // A hold ends when it runs out, and at once when the page is hidden: a hidden page may be closed.
    const ended = (at: decisions.Place): void => void handOver(at).catch(() => {})
    decided.due(ended)
    const released = (): Promise<void> => decided.release().then(ats => ats.forEach(ended))
    // A line another tab kept is a move of the lines here, so it is handed over here too (the box answers `already` to
    // the second).
    ownlines.heard(() => void lines.ownHeard().catch(failed("lines")))
    // After a line is sealed: the device's row is read first, so a missed wake waits for no load. A sealed line's own move
    // may have handed it over by then; a line no reading could seal yet needs the hand-over, which settles it again.
    const handOverLines = (formed: decisions.Formed): Promise<void> =>
      lines.ownHeard().then(() => (formed.type === "Unspelled" ? writes.handOver("lines") : writes.heard("lines")))

    // Which stores a reading has asked for so far: a reconnect pulls those alone.
    const wanted = new Set<"Inbox" | "Asks" | "All">()

    // What this tab wrote to a store handed over before it is pulled, so the pull holds it as the box's.
    const pulled = (name: stores.Written): Promise<boolean> =>
      engines[name].sync.restored
        .get()
        .then(() => writes.handOver(name))
        .catch(failed(name))
        .then(() => engines[name].want())
    // The inbox beside the lines, and again once the lines are pulled, since the box files a proposal before the line
    // naming it. The topic stores beside them after their hand-over, and the asks after those posts.
    const all = (): Promise<boolean> => {
      wanted.add("All")
      const topicPulls = Promise.all(WRITTEN.map(pulled))
      const asked = topicPulls.then(ts => pulled("asks").then(a => ts.every(t => t) && a))
      // A refusal the load found that the person was not told of yet is said once the lines are pulled, their words with it.
      const linesPulled = pulled("lines").then(whole => {
        void writes.said("lines").catch(failed("lines"))
        return whole
      })
      return Promise.all([linesPulled, pulled("inbox")]).then(([l]) => inbox.engine.want().then(i => asked.then(t => l && i && t)))
    }
    // The asks alone, for a page that draws the box's answers to asks: the box's answer comes only by a pull.
    const asksOnly = (): Promise<boolean> => {
      wanted.add("Asks")
      return pulled("asks")
    }
    // The inbox alone; a move pulls the rest too once a reading asked for all.
    const inboxOnly = (): Promise<boolean> => {
      wanted.add("Inbox")
      return pulled("inbox")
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

    // The writes that wait on what the box no longer holds, read from the store as it stands. A write that is only unsent is
    // left alone: once let go it is sent only if it is written again.
    const strandedIn = (store: { readonly stranded: () => string }): readonly string[] =>
      d.orThrow("a store's stranded writes", store.stranded(), d.arr(d.str))
    const strandedUnsent = (store: { readonly unsent: () => string; readonly stranded: () => string }): readonly string[] => {
      const unsent = new Set(d.orThrow("a store's unsent objects", store.unsent(), written.Unsent).flatMap(piece => piece.map(o => o.hash)))
      return strandedIn(store).filter(n => unsent.has(n))
    }

    // Lets go of the writes `chosen` names in a store, and of what rests on them; `chosen` reads the store as this holds it.
    const letGoIn = async (name: stores.Written, chosen: () => Promise<readonly string[]>): Promise<void> => {
      if (name === "lines")
        return ownlines.device(ownlines.LOCK, async () => {
          await lines.ownNow()
          const names = await chosen()
          if (names.length > 0) await lines.ownTaken(held.let_go(JSON.stringify(names)))
        })
      const { store, sync } = own[name]
      return sync.exclusive(async () => {
        const names = await chosen()
        if (names.length > 0) await sync.kept(store.let_go(JSON.stringify(names)))
      })
    }

    // A row is a decision the journal still holds, or an object the box refused. The decision goes before its object, or
    // the next settling would spell it again.
    const letGoRow = async (id: string): Promise<void> => {
      await decided.letGoRow(id)
      const refused = (name: stores.Written): readonly string[] =>
        replicasync.held(entries[name].store).filter(h => h.name === id && h.standing.type === "Refused").map(h => h.name)
      for (const name of EVERY.filter(n => refused(n).length > 0)) {
        await decided.forgo(PLACE[name], [id])
        await letGoIn(name, () => Promise.resolve(refused(name)))
        say({ type: "Moved", conversations: "All" })
      }
    }

    // What a person decided is kept in the journal, which spells each into its store. Once the store's new
    // epoch is whole, the stranded objects are let go, and the journal spells their decisions again over the new reading; a
    // decision whose target the new epoch no longer holds is refused with the box's sentence (`decisions`).
    // A stranded line is let go only where the journal holds its decision: one an older build kept has none, so it is
    // posted, and the box's refusal shows it with its words.
    const restart = async (name: stores.Written): Promise<void> => {
      await readies.All.get()
      if (name === "lines")
        await letGoIn(name, async () => {
          const named = await decided.names(PLACE.lines)
          return strandedIn(held).filter(n => named.has(n))
        })
      else {
        const { store } = own[name]
        await letGoIn(name, () => Promise.resolve(strandedUnsent(store)))
      }
      // A hand-over settles the kept decisions first, so what was let go is spelled again and posted with the rest.
      await writes.handOver(name)
    }

    // A line is kept in the journal before any store is read, then sealed in the worker, so the first seal's compiling of
    // the scrub's patterns is off the page's thread. One no reading here can seal yet is pulled for and tried once more;
    // offline it waits in the journal. It is handed over behind the answer, but a setup is answered once the box holds
    // it, since what a page does next (the setup's note) is the box's.
    const seal = async (line: Line, at: string, actor: string): Promise<LineTold> => {
      const start = performance.now()
      const { place, id } = await decided.decide({ type: "Line", line }, at, actor, 0)
      say({ type: "Wrote", names: [id] })
      const first = await decided.formed(place, id)
      const formed = first.type !== "Unspelled" ? first : await lines.engine.want().catch(() => false).then(() => decided.formed(place, id))
      measure("write:seal", start, { store: "lines" })
      if (line.type !== "SetUp") {
        void handOverLines(formed).catch(failed("lines"))
        return { conversation: line.conversation }
      }
      switch (formed.type) {
        case "Unspelled":
          throw new Error(UNANSWERED)
        case "Gone":
          throw new Error(NOT_HELD)
        case "Spelled":
          break
      }
      const [name] = formed.names
      await handOverLines(formed)
      // A refused line the device has since released is held nowhere, and `answer` would call it taken.
      const [seen] = d.orThrow("what a store says of its objects", held.seen(JSON.stringify([name])), d.arr(spoken.Seen))
      const conversation = opened.get(name) ?? held.line_of(name)
      if (conversation === undefined || seen?.type === "Nowhere") throw new Error(NOT_HELD)
      const said = d.orThrow("the box's answer to a line", held.answer(name), answers.LineAnswer)
      switch (said.type) {
        case "Taken":
          return { conversation }
        case "Unsent":
          throw new Error(UNANSWERED)
        case "LetGo":
          throw new Error(LET_GO)
        case "Refused":
          throw new Error(said.kind === "Outdated" ? OUTDATED : said.reason)
      }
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

    const decide = async (chosen: decisions.Chosen, at: string, actor: string, holdMs: number): Promise<Decided> => {
      let todo: string | null = null
      if (chosen.type === "Ask") hearsAsks()
      else if (chosen.type !== "Write") void readies.All.get().catch(() => {})
      const begun = performance.now()
      const { place, id } = await decided.decide(chosen, at, actor, holdMs)
      const store = place.type === "Chain" ? place.chain : decisions.NAME[place.type]
      measure("write:kept", begun, { store })
      say({ type: "Wrote", names: [id] })
      if (decisions.isForm(chosen)) {
        const spelling = performance.now()
        const formed = await decided.formed(place, id)
        if (place.type === "Chain" && formed.type === "Spelled") todo = chains.todoOf(place.chain, formed.names)
        measure("write:spelled", spelling, { store })
      }
      void handOver(place).catch(() => {})
      return { row: id, todo }
    }

    const asked = async (): Promise<string> => {
      hearsAsks()
      await asks.sync.sync.restored.get()
      return asks.store.asked()
    }

    const acted = async (names: readonly string[]): Promise<void> => {
      const kept = await ownlines.acted(core, names)
      if (kept.type === "Error") say({ type: "Refused", why: `What you did with a refused ${WHAT.lines} was not kept on this device (${kept.e}); a reload shows it again.` })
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
      seal,
      tap,
      decide,
      decisions: decided,
      letGoRow,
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
