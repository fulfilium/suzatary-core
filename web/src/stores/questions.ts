// The questions the tab asks the core in its worker, and `serve`, which answers them. A question names a chain, an
// instant, a reading or terms, never objects; under test the same `serve` runs in this thread.

import type {
  ConversationPayload,
  ConversationsPayload,
  FoldPayload,
  ProposalRow,
  InboxProposalsPayload,
  MemoryPayload,
  Order,
  SearchPayload,
  SkeletonScope,
  SpecNode,
} from "../wire/generated/wire"
import type { BlockDrawing } from "../wire/generated/wire"
import type { Basis, Dressed, Held, Offset, Placed, Revision, Streamed, Thirty, UnsentRead, Windowed as PageWindow } from "../wire/generated/pages"
import type { AnsweredBlock, AskedWindow, ChainStore, Chains, Core, Drawing, Beside, Setting, Standing, Window, Withheld, Spellable } from "./core"
import { TITLES_SCOPE, WHOLE_SCOPE, conversationScope } from "./core"
import replicasync from "../prodrome/replicasync"
import {
  barOf,
  chosenOf,
  drawnIn,
  listedIn,
  movedIn,
  seekFirst,
  seekPulled,
  conversationOf,
  windowOf,
  excludedOf,
  holdIn,
  inboxOf,
  linesLeft,
  toldIn,
  listOf,
  listingOf,
  orderIn,
  policyOf,
  revisionOf,
  spelledOf,
  unsentIn,
  searchOf,
  streamOf,
  talksOf,
  thirtyOf,
} from "./core"
import chainsync from "./chainsync"
import type topics from "./topics"
import excluded from "./excluded"
import type heads from "../prodrome/heads"
import lanes from "../prodrome/lanes"
import phases from "../prodrome/phases"
import type decisions from "./decisions"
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
  const heldIn = (chain: ChainStore): readonly Held[] => {
    const read = unsentIn(chain)
    const todos = new Map([...read.acts, ...read.refused].map((a): [string, string] => [a.name, a.todo]))
    return replicasync.held(chain).flatMap((h): readonly Held[] => {
      const todo = todos.get(h.name)
      return todo === undefined ? [] : [{ store: { type: "Chain", todo }, name: h.name, standing: h.standing }]
    })
  }

  export type Writing = Spellable
  // What an act answers: the fold it shows, and the names of the changes it sealed, the last of which descends from the rest.
  export type Acted = { readonly listed: Listed; readonly wrote: readonly string[] }
  export type Written = Acted & { readonly todo: string }

  // A chain's fold as the core reads what stands of it: none before a pull of it landed; `settled` while the box holds
  // all of it and nothing it holds is this tab's alone.
  export type Listed = { readonly type: "Unheld" } | { readonly type: "Read"; readonly fold: FoldPayload; readonly settled: boolean }

  // `set` names the version of every chain held.
  export type Name = { readonly chain: string; readonly set: string; readonly at: string }

  export type Read =
    | { readonly type: "Read"; readonly reading: Name; readonly at: string; readonly specs: Readonly<Record<string, readonly SpecNode[]>>; readonly functions: Readonly<Record<string, SpecNode>> }
    | { readonly type: "Unheld" }

  export type NotHere = { readonly type: "NotHere"; readonly lines: number; readonly why: string }

  export type Whole<A> = { readonly type: "Held"; readonly v: A } | NotHere

  // `Absent` once a whole pull says the box holds no line of it either; `Unheard` until then; `Refused` where the box refused
  // a line of this device's in it, in the box's words.
  export type Unheld = Withheld

  export type One = Unheld | { readonly type: "Held"; readonly payload: ConversationPayload } | NotHere

  // A reading as its page parses it, dressed with the HTML the device holds of its model blocks and the proposals as
  // the box drew them (`Drawn`, which the page holds and hands over); beside it, the blocks it holds no HTML of
  // (`missing`), the proposals not drawn (`drawing`), and how many rows read the memory's words (`receipts`), which the
  // page reads from the box and asks with again.
  export type Worded<T> = { readonly text: text.Text<T>; readonly missing: readonly AnsweredBlock[] }
  export type Windowed = Worded<PageWindow> & { readonly drawing: readonly Drawing[]; readonly receipts: number }
  // A proposal as the box drew it, and the print of the row it drew it from: kept while that row stands.
  export type Drawn = { readonly from: string; readonly row: ProposalRow }

  export type Grouped = Unheld | ({ readonly type: "Held" } & Windowed) | NotHere

  export type Table = {
    // The chains the box serves: each is held, and pulled with the open one's exchange.
    Served: { q: { readonly chains: readonly string[] }; a: null }
    // The box's `GET …/fold`, from what stands.
    List: { q: { readonly chain: string; readonly at: string | null }; a: Listed }
    // The box's `GET …/fold` as it sent it, checked here; `early` is the loader's read of it, if it brought one.
    Fold: { q: { readonly chain: string; readonly early: http.Early | null }; a: text.Text<FoldPayload> }
    // Sealed as `actor`'s, kept, and handed over behind the answer: the fold after it.
    Act: { q: { readonly chain: string; readonly event: string; readonly at: string; readonly actor: string }; a: Acted }
    // The event `how` revises a todo by, spelled by the core from the replica, then sealed as `Act` seals it.
    Revise: { q: { readonly chain: string; readonly todo: string; readonly how: Revision; readonly at: string; readonly actor: string }; a: Acted }
    // The core spells a todo's events from the replica, and its events are sealed one after another as `Act` seals them.
    Write: { q: { readonly chain: string; readonly write: Writing; readonly setting: Setting; readonly at: string; readonly actor: string }; a: Written }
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
    // The root a device key counts under, none before the box named one.
    Root: { q: { readonly chain: string }; a: string | null }
    // What a trusted device signs to vouch for `key` as `actor` (SPEC law 42).
    KeyAdded: { q: { readonly chain: string; readonly actor: string; readonly key: string }; a: string }
    // Kept while the set and the instant stand (`Readings`).
    Reading: { q: { readonly chain: string; readonly at: string }; a: text.Text<{ readonly held: readonly string[]; readonly read: Read }> }
    // The list's tree of the todos a page places, each node priced through a kept reading or the box's rows.
    Tree: { q: { readonly basis: Basis; readonly members: readonly Placed[]; readonly by: string }; a: text.Text<unknown> }
    Thirty: { q: { readonly chain: string; readonly id: string; readonly ms: number }; a: text.Text<Thirty> }
    // None where the box names no root.
    Standing: { q: { readonly chain: string; readonly actor: string; readonly key: string }; a: Standing | null }
    // Pulls every store now and after every word of the box's stream; true when every pull ended whole.
    Pull: { q: Record<never, never>; a: boolean }
    // The box's stream of the stores' heads opened or closed; each word is said as `Heard`, each open pulls what a reading asked for.
    Events: { q: { readonly on: boolean }; a: null }
    // A prefetch waits while no page is shown.
    Shown: { q: { readonly on: boolean }; a: null }
    // Answers with what the reset could not do.
    Reset: { q: { readonly store: stores.Name }; a: readonly string[] }
    // Says what it was priced without as the inbox's reader.
    Proposals: { q: { readonly at: string; readonly memory: MemoryPayload | null }; a: text.Text<{ readonly payload: InboxProposalsPayload; readonly held: readonly string[] }> }
    // Cards the box drew, each with its tap as this tab's inbox holds it: the box knows only the taps it holds.
    Taps: { q: { readonly rows: readonly ProposalRow[] }; a: text.Text<readonly ProposalRow[]> }
    // The decision on a card the device could not make, let go.
    LetGo: { q: { readonly proposal: string }; a: null }
    // The same for the row the mark names.
    LetGoRow: { q: { readonly id: string }; a: null }
    // Every conversation the skeleton holds, each row as far as the device holds its words, asked for behind it.
    Conversations: { q: Record<never, never>; a: ConversationsPayload }
    Conversation: { q: { readonly id: string; readonly window: Window; readonly memory: MemoryPayload | null }; a: One }
    // Whether the conversation, as this device holds it whole, has a turn about `about`; nothing is fetched or pulled for
    // it, so a conversation the device holds no whole copy of has said nothing yet. The read is the conversation's
    // memoized transcript and one pass over its turns.
    Talk: { q: { readonly id: string; readonly about: string }; a: "Quiet" | "Talking" }
    // Read back to the turn it must reach, grouped into rounds on the owner's days `offsets` read.
    Window: {
      q: { readonly id: string; readonly window: AskedWindow; readonly memory: MemoryPayload | null; readonly drawn: readonly Drawn[]; readonly offsets: readonly Offset[] }
      a: Grouped
    }
    // Over the conversations whose every line the device holds, saying how many of how many; the rest asked for behind
    // it.
    Search: { q: { readonly q: string }; a: SearchPayload }
    // Tells the worker's own reading of what the stores left out; `Told` tells one the page read.
    Left: { q: Record<never, never>; a: null }
    Told: { q: { readonly reader: string; readonly left: excluded.Told }; a: null }
    // What this device holds that the box has not taken, over every chain, topic store and own line.
    Owed: { q: Record<never, never>; a: number }
    // Every write of the device the box has not taken or has refused, in every chain and store, read as they stand now.
    Held: { q: Record<never, never>; a: readonly Held[] }
    // The device's rendered blocks: the worker alone reads and writes them.
    Blocks: { q: { readonly keys: readonly string[] }; a: (string | null)[] }
    KeepBlocks: { q: { readonly copies: readonly rendered.Copy[] }; a: string[] }
    // Blocks the box refused: a refusal is final for a key, so they are drawn as source and not asked again.
    RefuseBlocks: { q: { readonly keys: readonly string[] }; a: null }
    BlocksUsage: { q: Record<never, never>; a: rendered.Usage }
    // Answered once the lines of the conversations the rounds are in are held.
    Stream: { q: { readonly chosen: readonly string[]; readonly pages: number }; a: Whole<Worded<Dressed<Streamed>>> }
    // A refusal fails in the box's words.
    Topic: { q: { readonly write: topics.Write; readonly at: string; readonly actor: string }; a: null }
    // Sealed as this tab's line, read at once and handed over behind the answer: its name and its conversation.
    Line: { q: { readonly line: storeset.Line; readonly at: string; readonly actor: string }; a: storeset.Told }
    Acted: { q: { readonly lines: readonly string[] }; a: null }
    Tap: { q: { readonly proposal: string; readonly tap: storeset.Tap; readonly at: string; readonly actor: string; readonly holdMs: number }; a: null }
    // Sealed as this tab's ask and handed over behind the answer; nothing where the ask waits already.
    Ask: { q: { readonly ask: string; readonly at: string; readonly actor: string }; a: null }
    // The asks a page draws, as JSON: each as its latest asking stands in the asks store this tab holds.
    Asked: { q: Readonly<Record<never, never>>; a: string }
  }
  export type Kind = keyof Table
  export type Question = { [k in Kind]: { readonly type: k } & Table[k]["q"] }[Kind]
  export type Of<K extends Kind> = Extract<Question, { readonly type: K }>
  export type Answer<K extends Kind> = Table[K]["a"]

  export type Asked = { readonly id: number; readonly lane: lanes.Lane; readonly question: Question }
  export type Answered = { readonly id: number; readonly answer: lo.Settled<Answer<Kind>> }

  // Said unasked. `Heard`: a word of the stores' stream; `Left`: what every reading left out, once that moved; `Gone`: the box
  // refused this device's key on a worker read; `Stale`: refused this build's contract; `Unloaded`: the core did not load.
  export type Said =
    | storeset.Said
    | chainsync.Said
    | { readonly type: "Heard"; readonly store: stores.Name; readonly box: storeevents.Frame["box"] }
    | { readonly type: "Left"; readonly left: excluded.Left }
    | { readonly type: "Gone" }
    | { readonly type: "Stale" }
    | { readonly type: "Unloaded"; readonly why: string }
  // `module`: the core's compiled module, once, for the tab to make its own core from (`remote.core`).
  export type Out = Answered | { readonly said: Said } | { readonly module: lo.Settled<WebAssembly.Module> }

  // Resolves once the lane may run; an answer awaits it after waiting on a store.
  export type Turn = () => Promise<void>

  export type Answering = (q: Question, turn: Turn) => Answer<Kind> | Promise<Answer<Kind>>

  // `decided` is told the device's decisions once, as the stores are made.
  export const serve = (core: Core, say: (s: Said) => void = () => {}, decided: (d: decisions.T) => void = () => {}): Answering => {
    const leftOut = new core.LeftOut()
    const told = (reader: string, left: excluded.Told): void => {
      const all = toldIn(leftOut, reader, left)
      if (all !== null) say({ type: "Left", left: all })
    }
    const chains = chainsync.of(core, {
      told,
      said: say,
      refused: why => say({ type: "Refused", why }),
      sweep: () => stores.sweep(),
    })
    const set: Chains = new core.Chains()
    const session = new core.Session()
    const readings = new core.Readings()

    const todosOf = chains.todos
    // Decided when the act is kept: a reading that fails after it answers that the fold follows with the chain's next
    // move, never that nothing was recorded.
    const acted = (chain: string, event: string, actor: string, at: string): Promise<Acted> =>
      chains.act(chain, event, actor).then(({ chain: c, wrote }) =>
        allReadable()
          .then((): Listed => listed(c, at))
          .catch((): Listed => ({ type: "Unheld" }))
          .then(listed => ({ listed, wrote })),
      )
    // Who a chain does not believe, as the box last said for its rows; a chain it has not said that of is read nowhere,
    // never as one that believes everyone.
    const heldUnder = (c: chainsync.Chain): readonly string[] | null => (c.sync.sync.landed() ? (policyOf(c.store)?.untrusted ?? null) : null)
    // Every chain held, restored, and readable where it can be, before the set is read: one the box cannot be asked the
    // rest of is held as a failure, so a reading of another chain still stands.
    const allReadable = (): Promise<readonly chainsync.Chain[]> => Promise.all(chains.held().map(c => chains.readable(c.name).catch(() => chains.ready(c.name))))
    const setNow = (): string => {
      const held = chains.held()
      const { set: named, changed } = movedIn(session, held.map((c): readonly [string, number] => [c.name, c.store.version()]))
      for (const c of held) {
        if (!changed.includes(c.name)) continue
        told(`chain/${c.name}`, holdIn(set, c.name, c.store))
        session.kept(c.name, c.store.version())
      }
      return named
    }
    // Every chain readable, a chain not yet landed first asked for its skeleton, so a price is read from what the box has said and
    // not drawn unpriced and moved up when the first pull lands; a box that does not answer within the wait is read without it.
    const FIRST_PULL_MS = 1500
    const pulled = (): Promise<readonly chainsync.Chain[]> =>
      Promise.all(
        chains.held().map(c =>
          c.sync.sync.landed()
            ? Promise.resolve()
            : Promise.race([chains.exchange(c.name).then(() => undefined, () => undefined), new Promise<void>(done => setTimeout(done, FIRST_PULL_MS))]),
        ),
      ).then(allReadable)
    const heldNames = (): string[] => chains.held().flatMap(c => (heldUnder(c) === null ? [] : [c.name]))
    // A chain restored with every other, so what it refers to is read too.
    const chain = (name: string): Promise<chainsync.Chain> => chains.readable(name).then(c => allReadable().then(() => c))

    const held = new core.Lines()
    // The rendered blocks the device keeps, read and written here alone, of the functions this build keeps blocks of, as
    // the lines admit them.
    let admit: rendered.Admit | null = null
    const blocks = rendered.device(core, {
      copies: (cs, s) => (admit === null ? Promise.resolve("Behind") : admit.copies(cs, s)),
      kept: rows => admit?.kept(rows) ?? [],
      behind: () => admit?.behind() ?? Promise.resolve(),
    })
    const stores = storeset.of(core, held, say, told, blocks, chains.owners)
    decided(stores.decisions)
    const sync = stores.lines
    const readFrame = storeevents.reader()
    let closeEvents = (): void => {}
    let wakeEvents = (): void => {}
    const openEvents = (): (() => void) =>
      stream.open(
        stream.of(storeevents.PATH),
        {
          opened: () => stores.opened(),
          frame: data => {
            const f = readFrame(data)
            if (f === null) return
            stores.heard(f.store, f.heads)
            say({ type: "Heard", store: f.store, box: f.box })
          },
        },
        back => {
          wakeEvents = back
          const unwake = stream.background(back)
          return () => {
            wakeEvents = () => {}
            unwake()
          }
        },
      )
    admit = sync.admit
    const proposals = stores.proposals
    // A reading of the inbox is made at once; one that failed for want of literals the core does not hold waits for them
    // (fetched at each landing, so they are usually held) and is made again. Where the box cannot be asked, it says what it
    // lacks.
    const whole = async <A>(read: () => Promise<A>): Promise<A> => {
      for (;;) {
        try {
          return await read()
        } catch (e: unknown) {
          if (stores.inbox.lacking() === 0) throw e
          await stores.inbox.whole().catch((x: unknown) => {
            throw new Error(`${stores.inbox.lacking()} objects of the inbox are not on this device yet (${lo.reason(x)})`)
          })
        }
      }
    }
    // A reading that failed while some of its lines are not on this device failed for want of them.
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
    // Read once what the device keeps of `scope` is held, never waiting on the box.
    const local = <A>(turn: Turn, scope: SkeletonScope, read: () => A): Promise<A> =>
      ready("All", turn)
        .then(() => sync.asked(() => scope))
        .then(turn)
        .then(read)
    // Where the lines hold none of `id`, the device may not have pulled it yet (`seek.rs`).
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

    // Read again only once the inbox, the chains held or the memory moved; until then an ask gets the first reading,
    // whose `at` names its instant.
    const inbox = last.of<{ readonly version: number; readonly set: string; readonly memory: string }, Beside<InboxProposalsPayload, InboxProposalsPayload["failed"]>>(
      (a, b) => a.version === b.version && a.set === b.set && a.memory === b.memory,
    )

    const refused = new Set<string>()
    // The reading set whole beside the HTML the device holds of its blocks and the proposals drawn; the blocks it lacks.
    const dressing = async <T>(read: text.Text<T>, bs: readonly AnsweredBlock[], drawn: readonly ProposalRow[]): Promise<Worded<Dressed<T>>> => {
      const got = bs.length === 0 ? [] : await blocks.get(bs.map(b => b.key))
      // A block held and drawn for a turn is a copy of that turn's words too: its record takes the turn's slot.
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

    const listed = (c: chainsync.Chain, at: string | null): Listed => {
      const untrusted = heldUnder(c)
      if (untrusted === null) return { type: "Unheld" }
      setNow()
      return { type: "Read", fold: listOf(todosOf(c), at, untrusted, c.name, set), settled: c.store.settled() }
    }
    const reading = (c: chainsync.Chain, at: string): text.Text<Read> => {
      const untrusted = heldUnder(c)
      if (untrusted === null) return text.printed<Read>({ type: "Unheld" })
      const version = setNow()
      return text.said(readings.read(todosOf(c), set, c.name, version, at, JSON.stringify(untrusted)))
    }

    return (q, turn) => {
      switch (q.type) {
        case "Served":
          chains.serve(q.chains)
          return null
        case "List":
          return chain(q.chain).then(c => listed(c, q.at))
        case "Fold":
          return http.checked(primed.fold(q.chain), payload.FoldPayload, q.early)
        case "Act":
          return acted(q.chain, q.event, q.actor, q.at)
        case "Revise":
          return chains.readable(q.chain).then(c => {
            const untrusted = heldUnder(c)
            if (untrusted === null) throw new Error("this device holds no copy of this chain yet, so it cannot say what to revise")
            return acted(q.chain, revisionOf(todosOf(c), q.how, q.todo, q.at, q.actor, untrusted), q.actor, q.at)
          })
        case "Write":
          return chains.readable(q.chain).then(async c => {
            const untrusted = heldUnder(c)
            if (untrusted === null) throw new Error("this device holds no copy of this chain yet, so it cannot say what to write")
            const spelled = spelledOf(todosOf(c), q.write, q.setting, q.at, q.actor, untrusted)
            let done = await acted(q.chain, spelled.event, q.actor, q.at)
            for (const event of spelled.follows) done = await acted(q.chain, event, q.actor, q.at)
            return { todo: spelled.todo, ...done }
          })
        case "Unsent":
          return chains.ready(q.chain).then(c => unsentIn(c.store))
        case "Exchange":
          return chains.exchange(q.chain)
        case "ResetChain":
          return chains.reset(q.chain, new Set(q.shown))
        case "Elsewhere":
          return chains.elsewhere(q.chain, q.was, q.now)
        case "Order":
          return chains.ready(q.chain).then(c => orderIn(c.store, q.a, q.b))
        case "Root":
          return chains.ready(q.chain).then(c => policyOf(c.store)?.root ?? null)
        case "KeyAdded":
          return chains.readable(q.chain).then(c => {
            if (heldUnder(c) === null) throw new Error("this device holds no copy of the first chain yet, so it cannot vouch")
            return todosOf(c).key_added(q.actor, q.key)
          })
        case "Reading":
          return chain(q.chain).then(c => text.object({ read: reading(c, q.at), held: text.printed(heldNames()) }))
        case "Tree":
          return text.said(readings.tree(JSON.stringify(q.basis), JSON.stringify(q.members), q.by))
        case "Thirty":
          return chain(q.chain).then(c => {
            setNow()
            const untrusted = heldUnder(c)
            return untrusted === null ? text.printed<Thirty>({ type: "Unheld" }) : thirtyOf(todosOf(c), set, untrusted, q.id, time.moment(q.ms))
          })
        case "Standing":
          return chains.standing(q.chain, q.actor, q.key)
        case "Pull":
          return stores.pull()
        case "Events":
          closeEvents()
          closeEvents = q.on ? openEvents() : () => {}
          return null
        case "Shown":
          return Promise.all([stores.shown(q.on), chains.shown(q.on)]).then(() => {
            if (q.on) wakeEvents()
            return null
          })
        case "Reset":
          return stores.reset(q.store)
        case "Proposals":
          return Promise.all([ready("Inbox", turn), pulled()]).then(() =>
            whole(async () => {
              const of = proposals()
              const read = inbox({ version: of.version(), set: setNow(), memory: JSON.stringify(q.memory) }, () => inboxOf(of, q.at, q.memory, set))
              told("inbox", excluded.told(excluded.NONE, read.said))
              return text.object({ payload: read.text, held: text.printed(heldNames()) })
            }),
          )
        case "Conversations":
          // A row once drawn with its words keeps them: where a line it reads is not here yet, the answer waits for that
          // row's own lines (or for their fetch to fail), and for no other row's.
          return local(turn, TITLES_SCOPE, () => new core.Relist()).then(relist => {
            const listing = async (): Promise<ConversationsPayload> => {
              const read = await whole(async () => listingOf(held, proposals(), drawnIn(session)))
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
          return conversation(id, turn, () => whole(() => sync.over(() => conversationScope(id), (): One => ({ type: "Held", payload: conversationOf(held, proposals(), id, window, memory) }))))
            .catch((e: unknown): One => notHere(conversationScope(id), e))
        }
        case "Talk": {
          const { id, about } = q
          return sync.engine.sync.restored
            .get()
            .then(turn)
            .then((): "Quiet" | "Talking" =>
              sync.holds(id) && sync.lacking(conversationScope(id)) === 0 && talksOf(held, id, about) ? "Talking" : "Quiet",
            )
        }
        case "Window": {
          const { id, window, memory, drawn, offsets } = q
          // A window about a reference no round held touches is the whole conversation, and says whether a pull has
          // ended whole since: a reading of the lines held now, asked again as they move.
          const standings = stores.decisions.standings()
          return conversation(id, turn, async () => {
            const own = await standings
            return whole(() => sync.over(() => conversationScope(id), () => windowOf(held, proposals(), id, window, memory, offsets, sync.whole(), drawn, own)))
          })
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
        // Asked after a reading, so it says at least what that reading left out.
        case "Left":
          told("store/inbox", excluded.told(stores.inbox.lacking() === 0 ? excludedOf(proposals()) : excluded.NONE))
          told("store/lines", excluded.told(linesLeft(held)))
          return null
        case "Told":
          told(q.reader, q.left)
          return null
        case "Owed":
          return Promise.all([
            Promise.all(chains.held().map(c => chains.ready(c.name))).then(cs => cs.reduce((n, c) => n + unsentIn(c.store).losses.length, 0)),
            stores.owed(),
          ]).then(([a, b]) => a + b)
        case "Held":
          return Promise.all([Promise.all(chains.held().map(c => chains.ready(c.name))), stores.decisions.held()]).then(([cs, decided]) => [...cs.flatMap(c => heldIn(c.store)), ...stores.held(), ...decided])
        case "Blocks":
          return blocks.get(q.keys)
        case "KeepBlocks":
          return blocks.join(q.copies)
        case "RefuseBlocks":
          q.keys.forEach(k => refused.add(k))
          return null
        case "BlocksUsage":
          return blocks.usage()
        // The core's skeleton chooses the rounds; only the lines whose words they read are read.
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
              const answer = { read: text.object<Streamed>({ stream: stream.text, bar: barOf(read.reading) }), blocks: stream.said }
              measure("stream:read", start)
              return answer
            },
            "Stream",
          ).then(async (w): Promise<Whole<Worded<Dressed<Streamed>>>> => (w.type === "Held" ? { type: "Held", v: await dressing(w.v.read, w.v.blocks, []) } : w))
        case "Topic":
          return stores.write(q.write, q.at, q.actor).then(() => null)
        case "Line":
          return stores.seal(q.line, q.at, q.actor)
        case "Acted":
          return stores.acted(q.lines).then(() => null)
        case "Taps":
          return stores.decisions.standings().then(own => text.said<readonly ProposalRow[]>(proposals().taps(JSON.stringify(q.rows), JSON.stringify(own))))
        case "LetGo":
          return stores.decisions.letGo(q.proposal).then(() => null)
        case "LetGoRow":
          return stores.decisions.letGoRow(q.id).then(() => null)
        case "Tap":
          return stores.tap(q.proposal, q.tap, q.at, q.actor, q.holdMs).then(() => null)
        case "Ask":
          return stores.ask(q.ask, q.at, q.actor).then(() => null)
        case "Asked":
          return stores.asked()
      }
    }
  }

  export type Port<In, Out> = {
    readonly postMessage: (m: Out) => void
    readonly addEventListener: (type: "message", f: (e: { readonly data: In }) => void) => void
  }

  type Item = { readonly type: "Ask"; readonly asked: Asked; readonly arrived: number } | { readonly type: "Turn"; readonly go: () => void }

  // How long the queue is served before what came meanwhile is let in, so a page's question that arrived during the
  // shell's is chosen before the shell's next.
  const SLICE_MS = 8

  // `f` in a task of its own, with no minimum wait.
  const nextTask = (f: () => void): void => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = () => (port1.close(), f())
    port2.postMessage(null)
  }

  // A core that did not load fails every question. The queue is served in a later task, so what arrives in the tasks
  // between is chosen from.
  export const listen = (port: Port<Asked, Answered>, ready: Promise<Answering>, later: (f: () => void) => void = nextTask): void => {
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
    const settle = (asked: Asked, answer: lo.Settled<Answer<Kind>>): void => {
      queue = lanes.ended(queue, asked.lane)
      port.postMessage({ id: asked.id, answer })
      schedule()
    }
    // An answer that waited is sent on its lane's turn, so the page hears the page's answer first. A question is measured
    // as `question:<lane>` from its arrival to its answer; its detail holds the time before it started and the time it
    // waited for a turn, so the rest is the time it ran.
    const start = (answer: Answering, asked: Asked, arrived: number): void => {
      queue = lanes.started(queue, asked.lane)
      const began = performance.now()
      let turned = 0
      const again: Turn = () => {
        const asking = performance.now()
        return turn(asked.lane)().then(() => void (turned += performance.now() - asking))
      }
      const done = (result: lo.Settled<Answer<Kind>>): void => {
        measure(`question:${asked.lane}`, arrived, { type: asked.question.type, queued: began - arrived, turned })
        settle(asked, result)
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
        // A question's first step ends in a task of its own, so the reads it began are issued before the next question's
        // synchronous work (a fold's decode) holds the thread.
        if (n.a.type === "Ask") {
          start(answer, n.a.asked, n.a.arrived)
          return schedule()
        }
        n.a.go()
        if (performance.now() - from > SLICE_MS) return schedule()
      }
    }

    port.addEventListener("message", e => {
      queue = lanes.arrived(queue, e.data.lane, { type: "Ask", asked: e.data, arrived: performance.now() })
      schedule()
    })
    void ready
      .then(
        answer => answer,
        (x: unknown): Answering => () => {
          throw x
        },
      )
      .then(answer => {
        answering = { type: "Ready", answer }
        schedule()
      })
  }
}
export default questions
