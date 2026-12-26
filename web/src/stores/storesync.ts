// The page's side of the stores the core's worker holds (`storeset`): readings asked of the worker, the box's stream
// passed on, and what the worker says heard. The page holds no store.

import type { Window } from "./core"
import type { AskedWindow, BarLine } from "../wire/generated/core"
import { CoreError } from "./core"
import remote from "./remote"
import type questions from "./questions"
import type linesync from "./linesync"
import type acts from "./acts"
import lanes from "../prodrome/lanes"
import type storeset from "./storeset"
import chains, { heardChain } from "./sync"
import { told } from "./said"
import readings from "./readings"
import copies from "./copies"
import stores from "./stores"
import type topics from "./topics"
import app from "../app/app"
import inflight from "../app/inflight"
import once from "../algebra/once"
import sources from "../algebra/source"
import type { ConversationsPayload, InboxProposalsPayload, MemoryPayload, ProposalRow, SearchPayload } from "../wire/generated/wire"
import type { Offset } from "../wire/generated/pages"
import { measure } from "../prosopon/measure"
import writes from "../prosopon/writes"
import text from "../wire/text"

export namespace storesync {
  // The lines the worker last said to draw, one for each store with bytes lacking.
  const bars = sources.create<readonly BarLine[], readonly BarLine[]>([], (_, lines) => lines)
  // What the worker last said moved, and how often: the conversations a move of the lines touched, else all.
  type Moves = { readonly n: number; readonly moved: linesync.Moved }
  const moves = sources.create<Moves, linesync.Moved>({ n: 0, moved: "All" }, (m, moved) => ({ n: m.n + 1, moved }))
  const both = (a: linesync.Moved, b: linesync.Moved): linesync.Moved => (a === "All" || b === "All" ? "All" : [...new Set([...a, ...b])])

  // Whether this page is shown, told the worker in the first lane at each change: a hidden page's prefetch sends nothing.
  const shown = (): boolean => typeof document === "undefined" || document.visibilityState === "visible"
  const showing = once.of(async (): Promise<void> => {
    const say = (): void => void remote.ask({ type: "Shown", on: shown() }, lanes.FIRST)
    if (typeof document !== "undefined") document.addEventListener("visibilitychange", say)
    say()
  })

  // Every store pulled; whether every pull ended whole.
  const all = (): Promise<boolean> => (void showing.get(), remote.ask({ type: "Pull" }, "Page"))

  export const sync = (): Promise<void> => all().then(() => undefined)

  // A sync that must have reached the box, or says it did not.
  export const asked = (): Promise<void> => all().then(ok => (ok ? undefined : Promise.reject(new Error("the box did not answer"))))

  // The Inbox's rows at `at` and the chains they were priced through, read from the inbox alone: it never pulls the lines.
  export type Proposals = { readonly payload: InboxProposalsPayload; readonly held: readonly string[] }
  export const proposals = (at: string, memory: MemoryPayload | null, lane: lanes.Lane): Promise<remote.Stood<text.Text<Proposals>>> =>
    chains.stood({ type: "Proposals", at, memory }, lane)

  // Cards the box drew, each with its tap as this tab's inbox holds it: a tap kept here and not yet taken is drawn so.
  export const taps = (rows: readonly ProposalRow[], lane: lanes.Lane): Promise<remote.Stood<text.Text<readonly ProposalRow[]>>> => chains.stood({ type: "Taps", rows }, lane)

  // A decision the device could not make, let go: the card shows its buttons again.
  export const letGoRow = async (id: string): Promise<void> => void (await inflight.held(remote.ask({ type: "LetGoRow", id }, "Page")))
  export const letGo = async (proposal: string): Promise<void> => void (await inflight.held(remote.ask({ type: "LetGo", proposal }, "Page")))

  // Asked of the worker, which answers once every store it reads is ready and every line it reads is held; measured as
  // `ask:<question>`.
  const over = async <K extends questions.Kind>(question: questions.Of<K>, whole: boolean, lane: lanes.Lane): Promise<remote.Stood<questions.Answer<K>>> => {
    void showing.get()
    const start = performance.now()
    const answer = await remote.stood(question, lane)
    measure(`ask:${question.type}`, start)
    // Asked behind the answer, so it says what the reading left out and the answer waits for none of it.
    if (whole) void remote.ask({ type: "Left" }, "Shell")
    return answer
  }

  // A reading of every line, said in words where the device lacks lines it reads: how many, and why.
  const held = <A>(read: questions.Whole<A>): A => {
    if (read.type === "NotHere") throw new Error(notHere(read.lines, "the conversations", read.why))
    return read.v
  }

  // The list, every conversation with its words as the device holds them, and a search over those it holds whole:
  // neither waits on the box, and both say what they left out.
  export const list = (lane: lanes.Lane = lanes.FIRST): Promise<remote.Stood<ConversationsPayload>> =>
    over({ type: "Conversations" }, true, lane).then(p => {
      waiting = new Set(p.v.conversations.flatMap(c => (c.words.held === "read" ? [] : [c.id])))
      return p
    })
  export const search = (q: string, lane: lanes.Lane): Promise<remote.Stood<SearchPayload>> =>
    over({ type: "Search", q }, true, lane).then(p => {
      if (p.v.searched < p.v.of || p.v.counted === "sofar") partial.add(q)
      else partial.delete(q)
      return p
    })

  // The stream a filter shows and the topics in use, read in the worker from one holding of the stores.
  export type Streamed = questions.Answer<"Stream"> extends questions.Whole<infer A> ? A : never
  export const streamed = (chosen: readonly string[], pages: number, lane: lanes.Lane): Promise<remote.Stood<Streamed>> => over({ type: "Stream", chosen, pages }, true, lane).then(s => remote.restood(s, held))

  // `w` written by the worker as this tab's actor, kept, and handed to the box with the next sync; a refusal is thrown.
  export const write = async (w: topics.Write, at: string): Promise<void> => {
    const actor = app.actor(app.now())
    if (actor === null) throw new Error("this device only reads, so it writes no topic")
    // Held as the page's own writes are, so a reload waits for the worker to keep it.
    const start = performance.now()
    await inflight.held(remote.ask({ type: "Topic", write: w, at, actor }, "Page"))
    measure("write:worker", start)
  }

  // `line` sealed by the worker as this tab's actor, read at once and handed to the box: its name and conversation,
  // answered once the box holds a line that begins a conversation, and at once for a rename. A refusal is thrown in
  // the box's words.
  export const seal = async (line: storeset.Line, at: string): Promise<storeset.Told> => {
    const actor = app.actor(app.now())
    if (actor === null) throw new Error("this device only reads, so it writes no line")
    const start = performance.now()
    const sealed = await inflight.held(remote.ask({ type: "Line", line, at, actor }, "Page"))
    measure("write:line", start)
    return sealed
  }

  // The owner's `tap` of the proposal `proposal`, sealed and signed by the worker as this tab's actor and kept before this
  // answers; the box takes it behind the answer, and the card is drawn from what the replicas hold.
  export const tap = async (proposal: string, tap: storeset.Tap, at: string, holdMs: number): Promise<void> => {
    const actor = app.actor(app.now())
    if (actor === null) throw new Error("this device only reads, so it taps nothing")
    await inflight.held(remote.ask({ type: "Tap", proposal, tap, at, actor, holdMs }, "Page"))
  }

  // The ask `ask` sealed by the worker as this tab's actor and kept before this answers; the box performs it behind the
  // answer, and the asks store holds what it answered.
  export const ask = async (ask: acts.Boxed, at: string): Promise<void> => {
    const actor = app.actor(app.now())
    if (actor === null) throw new Error("this device only reads, so it asks nothing")
    await inflight.held(remote.ask({ type: "Ask", ask: JSON.stringify(ask), at, actor }, "Page"))
  }

  // The asks a page draws, each as its latest asking stands, in the text a page parses.
  export const asks = (): Promise<remote.Stood<string>> => remote.stood({ type: "Asked" }, "Page")

  // The person acted on the refusals of the own lines named `lines`, by the worker, which lets their words go.
  export const acted = (lines: readonly string[]): Promise<void> => inflight.held(remote.ask({ type: "Acted", lines }, "Page")).then(() => undefined)


  // One conversation over its own lines, read as the whole store reads it; absent where they hold none of it.
  export type One = questions.One

  export const conversation = (id: string, window: Window, memory: MemoryPayload | null, lane: lanes.Lane = lanes.FIRST): Promise<One> =>
    over({ type: "Conversation", id, window, memory }, false, lane).then(s => s.v)

  // What the lines of the conversation `id` on this device say of `about`; nothing is fetched for it.
  export const talk = (id: string, about: string, lane: lanes.Lane): Promise<questions.Talked> => over({ type: "Talk", id, about }, false, lane).then(s => s.v)

  export const notHere = (lines: number, of: string, why: string): string => `Not on this device yet: ${lines} ${lines === 1 ? "line" : "lines"} of ${of} (${why}).`

  // The same, read back to the turn it must reach, grouped into rounds on the owner's days `offsets` read.
  export const window = (
    id: string,
    window: AskedWindow,
    memory: MemoryPayload | null,
    drawn: readonly questions.Drawn[],
    offsets: readonly Offset[],
    lane: lanes.Lane,
  ): Promise<remote.Stood<questions.Grouped>> => over({ type: "Window", id, window, memory, drawn, offsets }, false, lane)

  // A conversation read where the box holds none of it, in the words the core refuses one with.
  export const absent = (id: string): never => {
    throw new CoreError(`no conversation named ${id}`)
  }

  // The store or chain a reading's row names.
  export type Named = { readonly type: "Store"; readonly name: stores.Name } | { readonly type: "Chain"; readonly name: string }
  export const named = (key: string): Named | null => {
    const store = stores.NAMES.find(name => copies.kept(name) === key)
    if (store !== undefined) return { type: "Store", name: store }
    const prefix = copies.kept(copies.chain(""))
    return key.startsWith(prefix) ? { type: "Chain", name: key.slice(prefix.length) } : null
  }

  // A store's row that does not read, written over by a reset and taken again from the box; a reset that fails is said.
  export const reset = async (name: stores.Name, said: (why: string) => void): Promise<void> =>
    void (await remote.ask({ type: "Reset", store: name }, "Page")).forEach(said)

  // What the worker says is told once a frame however often it says it, and in a hidden tab within a tenth of a second;
  // the wait from the first of a burst is measured under the name `measured`.
  const HIDDEN_MS = 100
  const burst = <A>(measured: string, join: (was: A, now: A) => A, tell: (a: A) => void): ((a: A) => void) => {
    let held: { readonly a: A; readonly since: number } | null = null
    const flush = (): void => {
      if (held === null) return
      const { a, since } = held
      held = null
      measure(measured, since)
      tell(a)
    }
    return now => {
      if (held !== null) return void (held = { ...held, a: join(held.a, now) })
      held = { a: now, since: performance.now() }
      requestAnimationFrame(flush)
      setTimeout(flush, HIDDEN_MS)
    }
  }
  const heardMoved = burst<linesync.Moved>("moved:batched", both, moves.dispatch)

  export const heardWorker = (s: storeset.Said): void => {
    switch (s.type) {
      case "Bars":
        return bars.dispatch(s.lines)
      case "Refused":
        return told(s.why)
      case "Wrote":
        return s.names.forEach(writes.wrote)
      case "Came":
        return heardCame({ conversations: new Set(s.conversations), whole: new Set(s.whole) })
      case "Moved":
        return heardMoved(s.conversations)
    }
  }

  export type Heard = { readonly gone: () => void; readonly stale: () => void; readonly unloaded: (why: string) => void }

  const heardFromWorker = (s: questions.Said, fx: Heard): void => {
    switch (s.type) {
      case "Gone":
        return fx.gone()
      case "Stale":
        return fx.stale()
      case "Unloaded":
        return fx.unloaded(s.why)
      case "Chain":
        return heardChain(s.chain, s.box)
      case "Heard":
        moved(s.store)
        return s.box === "Moved" ? boxMoves.forEach(l => l()) : undefined
      case "Left":
        return readings.heard(s.left)
      default:
        return heardWorker(s)
    }
  }

  export const hearWorker = (fx: Heard): void => remote.hear(said => heardFromWorker(said, fx))

  export const watch = (listener: () => void): (() => void) => moves.subscribe(() => listener())

  // The conversations whose words came to the core, heard once a frame as a move is.
  type Came = { readonly conversations: ReadonlySet<string>; readonly whole: ReadonlySet<string> }
  const came = sources.create<Came, Came>({ conversations: new Set(), whole: new Set() }, (_, now) => now)
  const heardCame = burst<Came>(
    "came:batched",
    (was, now) => ({ conversations: new Set([...was.conversations, ...now.conversations]), whole: new Set([...was.whole, ...now.whole]) }),
    came.dispatch,
  )

  // The list's rows still waiting for their words, as its last answer drew them, and each search's query whose last
  // answer did not read every conversation: what words that come can change.
  let waiting: ReadonlySet<string> = new Set()
  const partial = new Set<string>()

  // A move, or words of a conversation that `wants` waits on: what the list and a search read again, since each
  // answers before its words are held.
  const watchWords = (wants: (came: Came) => boolean) => (listener: () => void): (() => void) => {
    const unhear = [watch(listener), came.subscribe(() => (wants(came.state()) ? listener() : undefined))]
    return () => unhear.forEach(u => u())
  }
  export const watchList = watchWords(c => [...c.conversations].some(id => waiting.has(id)))
  // A conversation a landing made whole is one the last search did not read: only then does it read more.
  export const watchSearch = (q: string): ((listener: () => void) => () => void) => watchWords(c => c.whole.size > 0 && partial.has(q))

  export const watchConversation = (id: string, listener: () => void): (() => void) =>
    moves.subscribe(() => {
      const moved = moves.state().moved
      if (moved === "All" || moved.includes(id)) listener()
    })

  // A move of the conversation `id`, or words that made it whole on this device.
  export const watchWhole = (id: string, listener: () => void): (() => void) => {
    const unhear = [watchConversation(id, listener), came.subscribe(() => (came.state().whole.has(id) ? listener() : undefined))]
    return () => unhear.forEach(u => u())
  }

  export const watchProgress = (listener: (lines: readonly BarLine[]) => void): (() => void) => bars.subscribe(() => listener(bars.state()))

  // Who hears the box say other heads of a store than it said before.
  const boxMoves = new Set<() => void>()
  export const watchBox = (listener: () => void): (() => void) => (boxMoves.add(listener), () => void boxMoves.delete(listener))

  let moved: (name: stores.Name) => void = () => {}

  // One stream for every store, opened by the worker for the shell.
  export const listen = (hears: (name: stores.Name) => void): (() => void) => {
    moved = hears
    void remote.ask({ type: "Events", on: true }, lanes.FIRST)
    return () => void remote.ask({ type: "Events", on: false }, lanes.FIRST)
  }
}
export default storesync
