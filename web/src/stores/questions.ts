// The questions the tab asks the core in its worker, and `serve`, which answers them. A question names a chain, an
// instant, a reading or terms, never objects; under test the same `serve` runs in this thread.

import type {
  ConversationPayload,
  ConversationsPayload,
  FoldPayload,
  InboxProposalsPayload,
  MemoryPayload,
  Order,
  PhoneApp,
  ProposalRow,
  SearchPayload,
  SkeletonScope,
} from "../wire/generated/wire"
import type { BlockDrawing } from "../wire/generated/wire"
import type { Dressed, Held, Streamed, Days, UnsentRead, Windowed as PageWindow } from "../wire/generated/pages"
import type { ChainStore, Chains, Core, Window } from "./core"
import type { AnsweredBlock, AskedWindow, ChainStanding, Drawing, Left, SyncTold, Told, Withheld } from "../wire/generated/core"
import { TITLES_SCOPE, WHOLE_SCOPE, barsToldIn, conversationScope } from "./core"
import replicasync from "../prodrome/replicasync"
import {
  answeringOf,
  barOf,
  chosenOf,
  drawnIn,
  listedIn,
  movedIn, readsOf,
  seekFirst,
  seekPulled,
  conversationOf,
  windowOf,
  holdIn,
  inboxOf,
  linesLeft,
  toldIn,
  listOf,
  listingOf,
  orderIn,
  policyOf,
  unsentIn,
  searchOf,
  streamOf,
  tapsOf,
  thirtyOf,
} from "./core"
import chainsync from "./chainsync"
import inboxthread from "./inboxthread"
import inboxstore from "./inboxstore"
import copies from "./copies"
import literals from "./literals"
import type decisions from "./decisions"
import excluded from "./excluded"
import type heads from "../prodrome/heads"
import lanes from "../prodrome/lanes"
import phases from "../prodrome/phases"
import storeset from "./storeset"
import storeevents from "./storeevents"
import stream from "../prosopon/stream"
import type stores from "./stores"
import lo from "../algebra/lo"
import last from "../algebra/last"
import rendered from "../app/rendered"
import time from "../app/time"
import { measure } from "../prosopon/measure"
import text from "../wire/text"
import http from "../wire/http"
import payload from "../wire/generated/payload"
import primed from "../app/primed"

export namespace questions {
  // Each act of `chain` the box has not taken or has refused, with the todo it was about; a write that names no todo is no act.
  const heldIn = (name: string, chain: ChainStore): readonly Held[] => {
    const read = unsentIn(chain)
    const todos = new Map([...read.acts, ...read.refused].map((a): [string, string] => [a.name, a.todo]))
    return replicasync.held(chain).flatMap((h): readonly Held[] => {
      const todo = todos.get(h.name)
      return todo === undefined ? [] : [{ store: { type: "Chain", chain: name, todo }, name: h.name, standing: h.standing }]
    })
  }


  // A chain's fold as the core reads what stands of it: none before a pull of it landed; `settled` while the box holds
  // all of it and nothing it holds is this tab's alone. `named` is every chain the fold read or waited for.
  export type Listed = { readonly type: "Unheld" } | { readonly type: "Read"; readonly named: readonly string[]; readonly fold: FoldPayload; readonly settled: boolean; readonly unsent: UnsentRead }

  type NotHere = { readonly type: "NotHere"; readonly lines: number; readonly why: string }

  export type Whole<A> = { readonly type: "Held"; readonly v: A } | NotHere

  // `Absent` once a whole pull says the box holds no line of it either; `Unheard` until then; `Refused` where the box refused
  // a line of this device's in it, in the box's words.
  type Unheld = Withheld

  type One = Unheld | { readonly type: "Held"; readonly payload: ConversationPayload } | NotHere

  // A reading as its page parses it, dressed with the HTML the device holds of its model blocks and the proposals as
  // the box drew them (`Drawn`, which the page holds and hands over); beside it, the blocks it holds no HTML of
  // (`missing`), the proposals not drawn (`drawing`), and how many rows read the memory's words (`receipts`), which the
  // page reads from the box and asks with again.
  export type Worded<T> = { readonly text: text.Text<T>; readonly missing: readonly AnsweredBlock[] }
  type Windowed = Worded<PageWindow> & { readonly drawing: readonly Drawing[]; readonly receipts: number }
  // A proposal as the box drew it, and the print of the row it drew it from: kept while that row stands.
  export type Drawn = { readonly from: string; readonly row: ProposalRow }

  export type Grouped = Unheld | ({ readonly type: "Held" } & Windowed) | NotHere

  type Table = {
    // What a page opens its own part of the Inbox with, once this device can open it.
    Opening: { q: Record<never, never>; a: inboxstore.Opening }
    // What a person's yes to a phone app's key rests on: this device's key, and its signature over the app's.
    Vouch: { q: { readonly writes_as: string; readonly key: string }; a: storeset.Vouched }
    // The value typed for a card, sealed to the box's key for it (`to`), in the text a tap carries.
    SealValue: { q: { readonly proposal: string; readonly to: string; readonly value: string }; a: string }
    // The chains the box serves: each is held, and pulled with the open one's exchange.
    Served: { q: { readonly chains: readonly string[] }; a: null }
    // The box's `GET …/fold`, from what stands.
    // `here`: the fold where the device keeps every chain's objects, else `Unheld`, so the answer waits for no download.
    List: { q: { readonly chain: string; readonly at: string | null; readonly here?: boolean }; a: Listed }
    // The box's `GET …/fold` as it sent it, checked here; `early` is the loader's read of it, if it brought one.
    Fold: { q: { readonly chain: string; readonly early: http.Early | null }; a: text.Text<FoldPayload> }
    // What the tab wrote that the box has not taken.
    Unsent: { q: { readonly chain: string }; a: UnsentRead }
    // What the tab wrote handed over, then the chain pulled, and the others served after it; whether its pull ended whole.
    Exchange: { q: { readonly chain: string }; a: boolean }
    // The unsent writes `shown` let go and the chain taken again; what the reset could not do.
    ResetChain: { q: { readonly chain: string; readonly shown: readonly string[] }; a: readonly string[] }
    // Of the heads the box names after `was`, those this tab did not make.
    Elsewhere: { q: { readonly chain: string; readonly was: heads.Heads; readonly now: heads.Heads }; a: readonly string[] }
    // How the heads `a` stand to `b` over what the chain holds.
    Order: { q: { readonly chain: string; readonly a: readonly string[]; readonly b: readonly string[] }; a: Order }
    Thirty: { q: { readonly chain: string; readonly id: string; readonly ms: number }; a: text.Text<Days> }
    Standing: { q: { readonly chain: string; readonly actor: string; readonly key: string }; a: ChainStanding }
    // Pulls every store now and after every word of the box's stream; true when every pull ended whole.
    Pull: { q: Record<never, never>; a: boolean }
    // The box's stream of the stores' heads opened or closed; each word is said as `Heard`, each open pulls what a reading asked for.
    Events: { q: { readonly on: boolean }; a: null }
    // A prefetch waits while no page is shown.
    Shown: { q: { readonly on: boolean }; a: null }
    // Answers with what the reset could not do.
    Reset: { q: { readonly store: stores.Name }; a: readonly string[] }
    Proposals: { q: { readonly at: string; readonly memory: MemoryPayload | null }; a: text.Text<InboxProposalsPayload> }
    // The decision the device could not make that the row names, let go.
    LetGoRow: { q: { readonly id: string }; a: null }
    // Every conversation the skeleton holds, each row as far as the device holds its words, asked for behind it.
    Conversations: { q: Record<never, never>; a: ConversationsPayload }
    Conversation: { q: { readonly id: string; readonly window: Window; readonly memory: MemoryPayload | null }; a: One }
    // The ids of the conversations whose answer is being written: no title is read for it.
    Answering: { q: Record<never, never>; a: readonly string[] }
    // Read back to the turn it must reach, grouped into rounds.
    Window: {
      q: { readonly id: string; readonly window: AskedWindow; readonly memory: MemoryPayload | null; readonly drawn: readonly Drawn[] }
      a: Grouped
    }
    // Over the conversations whose every line the device holds, saying how many of how many; the rest asked for behind
    // it.
    Search: { q: { readonly q: string }; a: SearchPayload }
    // Tells the worker's own reading of what the stores left out; `Told` tells one the page read.
    Left: { q: Record<never, never>; a: null }
    Told: { q: { readonly reader: string; readonly left: Told }; a: null }
    // What the phone app around the page told it, for the device's report.
    PhoneApp: { q: { readonly app: PhoneApp }; a: null }
    // What this device holds that the box has not taken, over every chain, topic store and own line.
    Owed: { q: Record<never, never>; a: number }
    // Every write of the device the box has not taken or has refused, in every chain and store, read as they stand now.
    Held: { q: Record<never, never>; a: readonly Held[] }
    // Asked for what comes beside every answer: which of the device's writes wait.
    Outstanding: { q: Record<never, never>; a: null }
    // The device's rendered blocks: the worker alone reads and writes them.
    Blocks: { q: { readonly keys: readonly string[] }; a: (string | null)[] }
    KeepBlocks: { q: { readonly copies: readonly rendered.Copy[] }; a: string[] }
    // Blocks the box refused: a refusal is final for a key, so they are drawn as source and not asked again.
    RefuseBlocks: { q: { readonly keys: readonly string[] }; a: null }
    BlocksUsage: { q: Record<never, never>; a: rendered.Usage }
    // Answered once the lines of the conversations the rounds are in are held; null while what the device holds
    // says no round yet.
    Stream: { q: { readonly chosen: readonly string[]; readonly pages: number }; a: Whole<Worded<Dressed<Streamed>> | null> }
    // Kept in the journal, then sealed as this tab's line and handed over behind the answer: its conversation.
    Line: { q: { readonly line: storeset.Line; readonly at: string; readonly actor: string }; a: storeset.LineTold }
    Acted: { q: { readonly lines: readonly string[] }; a: null }
    // Kept as this tab's and handed over behind the answer; a change the core refuses fails in its words.
    Decide: { q: { readonly chosen: decisions.Chosen; readonly at: string; readonly actor: string; readonly holdMs: number }; a: storeset.Decided }
    // The asks a page draws, as JSON: each as its latest asking stands in the asks store this tab holds.
    Asked: { q: Readonly<Record<never, never>>; a: string }
  }
  export type Kind = keyof Table
  export type Question = { [k in Kind]: { readonly type: k } & Table[k]["q"] }[Kind]
  export type Of<K extends Kind> = Extract<Question, { readonly type: K }>
  export type Answer<K extends Kind> = Table[K]["a"]

  // `wrote` names the latest write of the tab that the asker counts as held.
  export type Asked = { readonly id: number; readonly lane: lanes.Lane; readonly question: Question; readonly wrote?: string | undefined }
  export type Answered = { readonly id: number; readonly answer: lo.Settled<Answer<Kind>>; readonly outstanding: Outstanding }

  // Said unasked. `Heard`: a word of the stores' stream; `Left`: what every reading left out, once that moved; `Gone`: the box
  // refused this device's key on a worker read; `Stale`: refused this build's contract; `Unloaded`: the core did not load.
  export type Said =
    | storeset.Said
    | chainsync.Said
    | { readonly type: "Heard"; readonly store: storeevents.Frame["store"]; readonly box: storeevents.Frame["box"] }
    | { readonly type: "Left"; readonly left: Left }
    | { readonly type: "Gone" }
    | { readonly type: "Stale" }
    | { readonly type: "Unloaded"; readonly why: string }
  // `module`: the core's compiled module, once, for the tab to make its own core from (`remote.core`).
  export type Out = Answered | { readonly said: Said } | { readonly module: lo.Settled<WebAssembly.Module> }

  // Resolves once the lane may run; an answer awaits it after waiting on a store.
  export type Turn = () => Promise<void>

  // The tab's writes the replicas hold that the box has not had its last word on, and those it or this device refused.
  export type Outstanding = { readonly waiting: readonly string[]; readonly refused: readonly string[] }
  export type Answering = ((q: Question, turn: Turn) => Answer<Kind> | Promise<Answer<Kind>>) & {
    readonly outstanding: () => Outstanding
    // The page's thread to the Inbox.
    readonly inbox: (asked: inboxthread.Asked) => void
    // Resolves once the thread holds all that the pages kept on this device before the call.
    readonly caughtUp: () => Promise<void>
  }

  // `decided` is told the device's decisions once, as the stores are made; `phone`, each word of the page's phone app.
  export const serve = (
    core: Core,
    say: (s: Said) => void = () => {},
    decided: (d: decisions.T) => void = () => {},
    phone: (app: PhoneApp) => void = () => {},
  ): Answering => {
    const leftOut = new core.LeftOut()
    const told = (reader: string, left: Told): void => {
      const all = toldIn(leftOut, reader, left)
      if (all !== null) say({ type: "Left", left: all })
    }
    const bars = new core.Bars()
    const synced = (event: SyncTold): void => {
      const lines = barsToldIn(bars, event)
      if (lines !== null) say({ type: "Bars", lines })
    }
    const chains = chainsync.of(core, {
      told,
      said: say,
      refused: why => say({ type: "Refused", why }),
      synced,
      sweep: () => stores.sweep(),
      settle: chain => stores.decisions.settle({ type: "Chain", chain }),
      forgo: (chain, names) => stores.decisions.forgo({ type: "Chain", chain }, names),
    })
    const inboxThread = inboxthread.of(core, {
      moved: () => say({ type: "Moved", conversations: "All" }),
      say: why => say({ type: "Refused", why }),
      vouch: (writes_as, key) => stores.vouch(writes_as, key),
    })
    const set: Chains = new core.Chains()
    const session = new core.Session()

    const todosOf = chains.todos
    // A chain the set does not hold is not read, only said to be unheld: the sync mark says what it waits for.
    const heldUnder = (c: chainsync.Chain): readonly string[] | null => (c.sync.sync.landed() && set.holds(c.name) ? (policyOf(c.store)?.untrusted ?? null) : null)
    // Whether a fetch could make the set hold `c`. What a held chain still lacks, no reading reads: the sync fetches it,
    // and it is not asked for here, since asking walks the whole chain.
    const lacks = (c: chainsync.Chain): boolean => !set.holds(c.name) && c.sync.sync.landed() && literals.lacking(c.store) > 0
    const setNow = (named: readonly chainsync.Chain[]): void => {
      const changed = movedIn(session, named.map((c): readonly [string, number] => [c.name, c.store.version()]))
      for (const c of named) {
        if (!changed.includes(c.name)) continue
        told(copies.kept(copies.chain(c.name)), holdIn(set, c.name, c.store))
        session.kept(c.name, c.store.version())
      }
    }
    // Reads the chain `name` at `at` and no chain that it does not read: what a chain names is said by its own rows, so the
    // chains it reads are found as they are held, starting from `name` alone. Each round holds them as the device has
    // them, fetches the objects of those a reading still waits for, awaits `first`, and runs `read` in the turn that finds
    // none waiting, since another tab's object can enter between turns. A chain whose fetch fails reads as unheld.
    // `unless` is asked before each fetch, and what it answers ends the wait with no fetch.
    const readAll = async <S, A, B = never>(name: string, at: string | null, first: () => Promise<S>, read: (given: S, names: ReadonlySet<string>) => Now<A>, unless: (unheld: readonly chainsync.Chain[]) => Promise<B | null> = () => Promise.resolve(null)): Promise<A | B> => {
      const names = new Set([name])
      for (;;) {
        const named = await Promise.all([...names].map(n => chains.ready(n)))
        setNow(named)
        const unheld = named.filter(lacks)
        const instead = await unless(unheld)
        if (instead !== null) return instead
        const fetched = await Promise.all(unheld.map(c => chains.readable(c.name).then(() => true, () => false)))
        const given = await first()
        setNow(named)
        const more = readsOf(set, name, chains.held().map(c => c.name), at).filter(n => !names.has(n))
        if (more.length === 0 && (fetched.includes(false) || !named.some(lacks))) return read(given, names)
        for (const n of more) names.add(n)
      }
    }
    type Now<A> = A & { readonly then?: never }
    const reading = <A>(name: string, at: string, read: (c: chainsync.Chain) => Now<A>): Promise<A> => chains.ready(name).then(c => readAll(name, at, () => Promise.resolve(c), read))

    const held = new core.Lines()
    let admit: rendered.Admit | null = null
    const blocks = rendered.device(core, {
      copies: (cs, s) => (admit === null ? Promise.resolve("Behind") : admit.copies(cs, s)),
      kept: rows => admit?.kept(rows) ?? [],
      behind: () => admit?.behind() ?? Promise.resolve(),
    })
    const todoOf = (name: string, names: readonly string[]): string | null => {
      const c = chains.held().find(c => c.name === name)
      return c === undefined ? null : (unsentIn(c.store).acts.find(a => names.includes(a.name))?.todo ?? null)
    }
    const stores = storeset.of(core, held, say, told, blocks, { ...chains, todoOf }, synced)
    decided(stores.decisions)
    const sync = stores.lines
    const readFrame = storeevents.reader()
    let events: stream.T | null = null
    let wakeEvents = (): void => {}
    const openEvents = (): stream.T =>
      stream.open(
        stream.of(storeevents.PATH),
        {
          opened: () => {
            stores.opened()
            inboxThread.heard()
          },
          frame: data => {
            const f = readFrame(data)
            if (f === null) return
            if (f.store === "inbox") inboxThread.heard()
            else stores.heard(f.store, f.heads)
            say({ type: "Heard", store: f.store, box: f.box })
          },
        },
        (back, gone) => {
          wakeEvents = back
          const unwake = stream.background(back, gone)
          return () => {
            wakeEvents = () => {}
            unwake()
          }
        },
      )
    admit = sync.admit
    const notHere = (scope: SkeletonScope, e: unknown): NotHere => {
      const lacked = sync.lacking(scope)
      if (lacked === 0) throw e
      return { type: "NotHere", lines: lacked, why: lo.reason(e) }
    }
    const ready = (scope: storeset.Scope, turn: Turn): Promise<void> => stores.ready(scope).then(turn)
    const scoped = <A>(turn: Turn, scope: () => SkeletonScope, read: () => A, stores: storeset.Scope = "All"): Promise<Whole<A>> =>
      ready(stores, turn)
        .then(() => sync.over(scope, (): Whole<A> => ({ type: "Held", v: read() })))
        .catch((e: unknown): Whole<A> => notHere(scope(), e))
    const local = <A>(turn: Turn, scope: SkeletonScope, read: () => A): Promise<A> =>
      ready("All", turn)
        .then(() => sync.asked(() => scope))
        .then(turn)
        .then(read)
    const conversation = async <A>(id: string, turn: Turn, read: () => Promise<A> | A): Promise<A | Unheld> => {
      await ready("All", turn)
      const refused = (pulled: boolean): string | undefined => held.refused_topic(id, pulled)
      const seek = seekFirst(core, sync.holds(id), refused(false))
      if (seek.type !== "Pull") return seek.type === "Read" ? read() : seek.said
      const pulled = await stores.pull()
      await turn()
      const after = seekPulled(core, sync.holds(id), refused(pulled), pulled)
      return after.type === "Say" ? after.said : read()
    }

    const inbox = last.of<{ readonly version: number; readonly memory: string }, text.Text<InboxProposalsPayload>>(
      (a, b) => a.version === b.version && a.memory === b.memory,
    )

    const refused = new Set<string>()
    const dressing = async <T>(read: text.Text<T>, bs: readonly AnsweredBlock[], drawn: readonly ProposalRow[]): Promise<Worded<Dressed<T>>> => {
      const got = bs.length === 0 ? [] : await blocks.get(bs.map(b => b.key))
      const drawnHeld = bs.flatMap((b, i): rendered.Copy[] => {
        const h = got[i]
        return h === null || h === undefined || b.copied.type === "NoSlot" ? [] : [[b.key, h, b.copied]]
      })
      if (drawnHeld.length > 0) await blocks.join(drawnHeld)
      const drawing = (b: AnsweredBlock, h: string | null | undefined): BlockDrawing[] =>
        h !== null && h !== undefined ? [{ is: "html", html: h }] : refused.has(b.key) ? [{ is: "refused" }] : []
      const html = Object.fromEntries(bs.flatMap((b, i) => drawing(b, got[i]).map(d => [b.source, d])))
      const missing = bs.filter((b, i) => drawing(b, got[i]).length === 0)
      return { text: text.object<Dressed<T>>({ read, html: text.printed(html), drawn: text.printed(drawn) }), missing }
    }

    const unsentOf = async (c: chainsync.Chain): Promise<UnsentRead> => {
      const held = await stores.decisions.undoable(c.name)
      return { ...unsentIn(c.store), held }
    }
    // The unsent writes are read in the fold's own turn: every one the fold shows and the box has not taken is listed.
    const listed = (c: chainsync.Chain, named: ReadonlySet<string>, at: string | null, held: UnsentRead["held"]): Listed => {
      const untrusted = heldUnder(c)
      if (untrusted === null) return { type: "Unheld" }
      return { type: "Read", named: [...named], fold: listOf(todosOf(c), at, untrusted, c.name, set), settled: c.store.settled(), unsent: { ...unsentIn(c.store), held } }
    }

    const outstanding = (): Outstanding => {
      const held = [...chains.held().flatMap(c => replicasync.held(c.store)), ...stores.held()]
      const taps = inboxThread.taps()
      const over = (h: (typeof held)[number]): boolean => h.standing.type === "Refused" || h.standing.type === "Unmade"
      const refused = new Set([...held.filter(over), ...taps.filter(t => t.standing.type === "Refused")].map(h => h.name))
      // An ask or a question stays open until its answer, and a tap until the box has answered it. The decisions also
      // name each object said to be made here that no store holds yet.
      const open = [...stores.unanswered(), ...taps.map(t => t.name)]
      const waiting = [...held.filter(h => !over(h)).map(h => h.name), ...stores.decisions.unsettled(), ...open.filter(n => !refused.has(n))]
      return { waiting, refused: [...refused] }
    }

    const answer = (q: Question, turn: Turn): Answer<Kind> | Promise<Answer<Kind>> => {
      switch (q.type) {
        case "Opening":
          return inboxThread.opening()
        case "Served":
          chains.serve(q.chains)
          return null
        case "Outstanding":
          return null
        case "List":
          return chains.ready(q.chain).then(c => {
            // Unheld unless the device keeps the objects of every chain a reading waits for, so that reading them downloads none.
            const far = async (unheld: readonly chainsync.Chain[]): Promise<Listed | null> =>
              (await Promise.all(unheld.map(c => literals.onDevice(c.store)))).every(Boolean) ? null : { type: "Unheld" }
            // Held acts are read after the fetches: an act may be taken or let go while those wait.
            return readAll(c.name, q.at, () => stores.decisions.undoable(c.name), (held, named) => listed(c, named, q.at, held), q.here === true ? far : undefined)
          })
        case "Fold":
          return http.checked(primed.fold(q.chain), payload.FoldPayload, q.early)
        case "Unsent":
          return chains.ready(q.chain).then(unsentOf)
        case "Exchange":
          return chains.exchange(q.chain)
        case "ResetChain":
          return chains.reset(q.chain, new Set(q.shown))
        case "Elsewhere":
          return chains.elsewhere(q.chain, q.was, q.now)
        case "Order":
          return chains.ready(q.chain).then(c => orderIn(c.store, q.a, q.b))
        case "Thirty":
          return reading(q.chain, time.moment(q.ms), c => {
            const untrusted = heldUnder(c)
            return untrusted === null ? text.printed<Days>({ stream: [], own: { type: "Unheld" }, goals: [] }) : thirtyOf(todosOf(c), set, untrusted, c.name, q.id, time.moment(q.ms))
          })
        case "Standing":
          return chains.standing(q.chain, q.actor, q.key)
        case "Pull":
          return stores.pull()
        case "Events":
          events?.close()
          events = q.on ? openEvents() : null
          return null
        case "Shown":
          return Promise.all([stores.shown(q.on), chains.shown(q.on)]).then(() => {
            if (q.on) wakeEvents()
            return null
          })
        case "Reset":
          return stores.reset(q.store)
        case "Proposals":
          return inboxThread.drawn().then(async of => {
            await turn()
            return inbox({ version: of.version(), memory: JSON.stringify(q.memory) }, () => inboxOf(of, q.at, q.memory))
          })
        case "Conversations":
          return inboxThread.held.then(async of => {
            const relist = await local(turn, TITLES_SCOPE, () => new core.Relist())
            const listing = async (): Promise<ConversationsPayload> => {
              const read = listingOf(held, of, drawnIn(session))
              const next = listedIn(relist, read.need.map(n => n.hash))
              if (next.type === "Answer") {
                session.drew(JSON.stringify(read.words))
                return read.list
              }
              const came = await sync.fetched(read.need).then(
                () => true,
                () => false,
              )
              await turn()
              relist.fetched(came)
              return listing()
            }
            return listing().finally(() => relist.free())
          })
        case "Conversation": {
          const { id, window, memory } = q
          return inboxThread.held
            .then(of => conversation(id, turn, () => sync.over(() => conversationScope(id), (): One => ({ type: "Held", payload: conversationOf(held, of, id, window, memory) }))))
            .catch((e: unknown): One => notHere(conversationScope(id), e))
        }
        case "Answering":
          return sync.engine.sync.restored
            .get()
            .then(turn)
            .then(() => answeringOf(held))
        case "Window": {
          const { id, window, memory, drawn } = q
          return inboxThread.held
            .then(of => conversation(id, turn, () => sync.over(() => conversationScope(id), () => windowOf(held, of, id, window, memory, sync.whole(), drawn))))
            .then(async (w): Promise<Grouped> => {
              if ("type" in w) return w
              const { about, blocks, drawn: given, drawing, receipts } = w.said
              const dressed = await dressing(w.text, blocks, given)
              return {
                type: "Held",
                text: text.object<PageWindow & { readonly type: "Read" }>({ type: text.printed("Read"), payload: dressed.text, about: text.printed(about) }),
                missing: dressed.missing,
                drawing,
                receipts,
              }
            })
            .catch((e: unknown): Grouped => notHere(conversationScope(id), e))
        }
        case "Search":
          return local(turn, WHOLE_SCOPE, () => searchOf(held, q.q, sync.whole()))
        case "Left":
          told("store/inbox", excluded.told(inboxThread.left()))
          told("store/lines", excluded.told(linesLeft(held)))
          return null
        case "PhoneApp":
          phone(q.app)
          return null
        case "Told":
          told(q.reader, q.left)
          return null
        case "Owed":
          return Promise.all([
            Promise.all(chains.held().map(c => chains.ready(c.name))).then(cs => cs.reduce((n, c) => n + unsentIn(c.store).losses.length, 0)),
            stores.owed(),
            inboxThread.held.then(tapsOf),
          ]).then(([a, b, taps]) => a + b + taps.filter(t => t.standing.type === "Kept" || t.standing.type === "Sending").length)
        case "Held":
          return Promise.all([Promise.all(chains.held().map(c => chains.ready(c.name))), stores.decisions.held()]).then(([cs, decided]) => [
            ...cs.flatMap(c => heldIn(c.name, c.store)),
            ...stores.held(),
            ...decided,
            ...inboxThread.unsent(),
          ])
        case "Blocks":
          return blocks.get(q.keys)
        case "KeepBlocks":
          return blocks.join(q.copies)
        case "RefuseBlocks":
          q.keys.forEach(k => refused.add(k))
          return null
        case "BlocksUsage":
          return blocks.usage()
        case "Stream":
          phases.mark("stream asked")
          return scoped(
            turn,
            () => ({ type: "Objects", names: chosenOf(held, stores.topics().reading, q.chosen, q.pages).map(n => n.hash) }),
            () => {
              phases.mark("stream content held")
              const start = performance.now()
              const read = stores.topics()
              const stream = streamOf(held, read.reading, q.chosen, q.pages)
              phases.mark("stream drawn")
              const answer = stream === null ? null : { read: text.object<Streamed>({ stream: stream.text, bar: barOf(read.reading) }), blocks: stream.said }
              measure("stream:read", start)
              return answer
            },
            "Stream",
          ).then(async (w): Promise<Whole<Worded<Dressed<Streamed>> | null>> =>
            w.type === "Held" ? { type: "Held", v: w.v === null ? null : await dressing(w.v.read, w.v.blocks, []) } : w,
          )
        case "Line":
          return stores.seal(q.line, q.at, q.actor)
        case "Acted":
          return stores.acted(q.lines).then(() => null)
        case "LetGoRow":
          return stores.letGoRow(q.id).then(() => null)
        case "Vouch":
          return stores.vouch(q.writes_as, q.key)
        case "SealValue":
          return core.seal_value(q.proposal, q.to, q.value, crypto.getRandomValues(new Uint8Array(32)))
        case "Decide":
          return stores.decide(q.chosen, q.at, q.actor, q.holdMs)
        case "Asked":
          return stores.asked()
      }
    }
    return Object.assign(answer, { outstanding, inbox: inboxThread.serve, caughtUp: inboxThread.caughtUp })
  }

  export type Port<In, Out> = {
    readonly postMessage: (m: Out) => void
    readonly addEventListener: (type: "message", f: (e: { readonly data: In }) => void) => void
  }

  type Item = { readonly type: "Ask"; readonly asked: Asked; readonly arrived: number } | { readonly type: "Turn"; readonly go: () => void }

  const SLICE_MS = 8

  const nextTask = (f: () => void): void => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = () => (port1.close(), f())
    port2.postMessage(null)
  }

  // What the page says to the worker: a question, or what its thread of the Inbox begins with.
  export type In = Asked | inboxthread.Asked

  export const listen = (port: Port<In, Answered>, ready: Promise<Answering>, later: (f: () => void) => void = nextTask): void => {
    let queue = lanes.empty<Item>()
    let answering: { readonly type: "Loading" } | { readonly type: "Ready"; readonly answer: Answering } = { type: "Loading" }
    let serving: "Idle" | "Scheduled" = "Idle"

    const schedule = (): void => {
      if (answering.type === "Loading" || serving === "Scheduled") return
      serving = "Scheduled"
      later(serve)
    }
    const turn = (lane: lanes.Lane): Turn => () =>
      lanes.free(queue, lane)
        ? Promise.resolve()
        : new Promise(go => {
            queue = lanes.arrived(queue, lane, { type: "Turn", go })
            schedule()
          })
    const settle = (asked: Asked, answer: lo.Settled<Answer<Kind>>, outstanding: Outstanding): void => {
      queue = lanes.ended(queue, asked.lane)
      port.postMessage({ id: asked.id, answer, outstanding })
      schedule()
    }
    const start = (answer: Answering, asked: Asked, arrived: number): void => {
      queue = lanes.started(queue, asked.lane)
      const began = performance.now()
      let turned = 0
      const again: Turn = () => {
        const asking = performance.now()
        return turn(asked.lane)().then(() => void (turned += performance.now() - asking))
      }
      // Read before the answer is: the replicas only grow, so what it reads holds every write listed here.
      const outstanding = answer.outstanding()
      const done = (result: lo.Settled<Answer<Kind>>): void => {
        measure(`question:${asked.lane}`, arrived, { type: asked.question.type, queued: began - arrived, turned })
        settle(asked, result, outstanding)
      }
      const settled = ((): lo.Settled<Answer<Kind>> | Promise<lo.Settled<Answer<Kind>>> => {
        try {
          const v = answer(asked.question, again)
          return v instanceof Promise ? v.then(lo.val, (x: unknown) => lo.error(lo.reason(x))) : lo.val(v)
        } catch (x) {
          return lo.error(lo.reason(x))
        }
      })()
      if (settled instanceof Promise) void settled.then(s => again().then(() => done(s)))
      else done(settled)
    }
    const serve = (): void => {
      serving = "Idle"
      if (answering.type === "Loading") return
      const { answer } = answering
      const from = performance.now()
      for (let n = lanes.next(queue); n.type === "Serve"; n = lanes.next(queue)) {
        queue = n.q
        if (n.a.type === "Ask") {
          start(answer, n.a.asked, n.a.arrived)
          return schedule()
        }
        n.a.go()
        if (performance.now() - from > SLICE_MS) return schedule()
      }
    }

    let wrote: string | undefined
    // The catch-up that later questions wait behind, in the order they came.
    let catching: Promise<void> | null = null
    const catchUp = (): void => {
      const mine = (catching ?? Promise.resolve()).then(() => ready).then(answer => answer.caughtUp()).catch(() => {})
      catching = mine
      void mine.then(() => void (catching === mine && (catching = null)))
    }
    port.addEventListener("message", ({ data }) => {
      if ("inbox" in data) return void ready.then(answer => answer.inbox(data), () => {})
      const arrived = performance.now()
      const ask = (): void => {
        queue = lanes.arrived(queue, data.lane, { type: "Ask", asked: data, arrived })
        schedule()
      }
      // A page's word of what it kept comes to the thread apart from its questions, so a question may overtake it. The
      // answer would then list a write as not waiting that it never held.
      if (data.wrote !== wrote) {
        wrote = data.wrote
        catchUp()
      }
      if (catching === null) ask()
      else void catching.then(ask)
    })
    void ready
      .then(
        answer => answer,
        (x: unknown): Answering =>
          Object.assign(
            () => {
              throw x
            },
            { outstanding: () => ({ waiting: [], refused: [] }), inbox: () => {}, caughtUp: () => Promise.resolve() },
          ),
      )
      .then(answer => {
        answering = { type: "Ready", answer }
        schedule()
      })
  }
}
export default questions
