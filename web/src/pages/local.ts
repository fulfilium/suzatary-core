// What a page watches of the tab's own (`Local` in `app/pages/src/runtime.rs`), each read again when what it reads moves.

import type { Local, LocalAnswers, Nameable, Register, Route } from "../wire/generated/pages"
import type { At, Whose } from "../wire/generated/viewtree"
import type { DrawnPayload, FoldPayload } from "../wire/generated/wire"
import device from "../app/device"
import asked from "../app/asked"
import app from "../app/app"
import tab from "../app/tab"
import registers from "../app/registers"
import time from "../app/time"
import { boxFolds, ensureFold, signingHere, late, unsent, unsentAt, watchLate, watchOthers, watchReplica, watchUnsent } from "../stores/sync"
import onscreen, { store } from "../app/store"
import remote from "../stores/remote"
import signer from "../stores/signer"
import acts from "../stores/acts"
import uploads from "../stores/uploads"
import storesync from "../stores/storesync"
import readings from "../stores/readings"
import facts from "../shell/facts"
import data from "../algebra/data"
import last from "../algebra/last"
import once from "../algebra/once"
import reading from "../algebra/reading"
import source from "../algebra/source"
import dressed from "../chat/dressed"
import drafts from "../chat/drafts"
import draftbox from "../chat/draftbox"
import question from "../chat/question"
import scroll from "../prosopon/scroll"
import sources from "../prosopon/sources"
import rested from "./rested"
import rehearsal from "./rehearsal"
import d from "../wire/decoder"
import { drawnProposals, subjectsOf } from "../wire/api"
import http from "../wire/http"
import lanes from "../prodrome/lanes"
import text from "../wire/text"
import share from "../todo/share"
import lo from "../algebra/lo"
import address from "../shell/address"
import portal from "../app/portal"
import pushtoken from "../app/pushtoken"
import width from "../shell/width"

export namespace local {
  type Kind = Local["type"]
  type Answer<K extends Kind> = text.Frozen<LocalAnswers[K]>

  const watchers = lanes.watchers()
  const laneOf = (l: Local): lanes.Lane => watchers.laneOf(JSON.stringify(l))
  export const watching = (l: Local, lane: lanes.Lane): (() => void) => watchers.watch(JSON.stringify(l), lane)

  const kept = reading.againOn(
    asked.question(() => device.kept().catch(() => null)),
    storesync.watch,
  )

  // Reads the replica: a key trusted or revoked arrives there after the box moved.
  const signing = reading.againOn(asked.question(() => device.signing(() => signingHere("Page"))), heard => {
    const unhear = [watchReplica(heard), signer.watch(heard), app.hear(app.actor, heard)]
    return () => unhear.forEach(u => u())
  })

  const phone = reading.againOn(asked.question(() => pushtoken.app(pushtoken.told.state(), portal.shell())), pushtoken.told.subscribe)

  const here = reading.map(
    reading.both(reading.both(kept, signing), reading.both(reading.held(readings.left, readings.watch), phone)),
    ([[k, s], [left, app]]) => (k === null ? null : { ...k, signing: s, app, left_out: left.details }),
  )

  const proposals = reading.againOn(
    asked.question(async () => storesync.proposals(time.moment(), await dressed.asked(), laneOf({ type: "Proposals" }))),
    storesync.watch,
  )

  // The core's answer, decision entries alone, so a move decodes no other todo. It is kept while the chain's fold is the
  // same object, since a move of any chain asks again.
  const decided = last.each<FoldPayload, text.Text<Answer<"Decisions">>>(Object.is)
  const decisions = asked.family(
    (chain: string) => chain,
    async (chain: string) => {
      const [fold, core] = await Promise.all([boxFolds.of(chain), remote.core()])
      return decided(chain, fold, () => text.said<Answer<"Decisions">>(core.local_decisions(JSON.stringify(fold))))
    },
  )

  const listed = reading.againOn(asked.question(() => storesync.list(laneOf({ type: "Conversations" }))), storesync.watchList)
  const answering = reading.againOn(asked.question(() => storesync.answering(laneOf({ type: "Answering" }))), storesync.watch)

  type Search = Extract<Local, { type: "Search" }>
  // Read again as words land: a search over part of the lines says more as more come.
  const searched = asked.family((s: Search) => s.q, (s: Search) => storesync.search(s.q, laneOf(s)))
  const searches = (s: Search) => reading.againOn(searched(s), storesync.watchSearch(s.q))

  type Stream = Extract<Local, { type: "Stream" }>
  const streams = asked.family(
    (s: Stream) => JSON.stringify([s.chosen, s.pages]),
    (s: Stream) => dressed.stream(s.chosen, s.pages, laneOf(s)),
  )

  type Window = Extract<Local, { type: "Window" }>
  // A window is asked in the lane of the page that watches it, which for the window pinned to its first turn is the
  // newest window's, the one the page named.
  type Asking = { readonly w: Window; readonly lane: lanes.Lane }
  const windowsKept = (kept: number): ((a: Asking) => Windowed) =>
    asked.family(
      ({ w }: Asking) => JSON.stringify([w.id, w.window]),
      ({ w, lane }: Asking) => dressed.window(w.id, w.window, rehearsal.offsetsOf(app.now().zone), lane),
      undefined,
      kept,
    )
  // A page opens on a window as it was last read, and every later one it asks for is asked afresh: it follows one the page
  // holds, and must not be older than that.
  const firstWindows = windowsKept(asked.KEPT)
  const laterWindows = windowsKept(0)
  const windows = (a: Asking): Windowed => (a.w.window.from === undefined && a.w.window.limit === undefined ? firstWindows : laterWindows)(a)

  type Windowed = reading.Reading<remote.Stood<text.Text<Answer<"Window">>>>
  const key = (l: Window): string => JSON.stringify([l.id, l.window])
  const windowAsk = (l: Window): Asking => ({ w: l, lane: laneOf(l) })

  // The first turn a window read holds, read from its text once, as the one switch below needs it.
  const firstOf = (t: text.Text<Answer<"Window">>): number | undefined => {
    const w: Answer<"Window"> = JSON.parse(new TextDecoder().decode(t.bytes))
    return w.type === "Read" ? w.payload.read.first : undefined
  }

  // The newest window each page last opened: asking it again asks the reading the page holds, which is no longer the
  // family's once it has moved to its first turn.
  const newest = new Map<string, Windowed>()

  // A newest window, once read, is read from its first turn on the next move, so a new turn grows it, not slides it.
  const fromFirst = (l: Window): Windowed => {
    if (l.window.from !== undefined || l.window.about !== undefined) return windows(windowAsk(l))
    const r = reading.after(windows(windowAsk(l)), t => {
      const first = firstOf(t.v)
      return first === undefined ? undefined : windows({ w: { ...l, window: { from: first } }, lane: laneOf(l) })
    })
    newest.set(key(l), r)
    return r
  }

  // The window asked once more, as a reader that has just come asks it.
  export const againWindow = (id: string, window: Window["window"]): void => {
    const l: Window = { type: "Window", id, window }
    ;(newest.get(key(l)) ?? windows(windowAsk(l))).again()
  }

  type Cards = Extract<Local, { type: "Cards" }>
  const cardsKey = (c: Cards): string => JSON.stringify([c.conversation, c.indices])
  // The box's drawing of the cards, kept until the box moves (this hearer is its first): a move of this tab's
  // stores alone redraws their taps and asks the box nothing, so a tap kept here shows while the box is out of reach.
  const drawnByBox = once.each<DrawnPayload>()
  storesync.watchDrawn(drawnByBox.forget)
  // Each tap as this tab holds it: the box knows only the taps it holds.
  const cards = asked.family(cardsKey, async (c: Cards): Promise<remote.Stood<text.Text<Answer<"Cards">>>> => {
    const drawn = await drawnByBox.get(cardsKey(c), () => drawnProposals(c.conversation, c.indices))
    for (const { row } of drawn.proposals) acts.drawn(c.conversation, row)
    const taps = await storesync.taps(drawn.proposals, laneOf(c))
    return { v: text.object({ title: text.printed(drawn.title), proposals: taps.v }), at: taps.at }
  })

  // What the box says a message or a card reads as: a mail's or thread's subject, a card's title; `null` where it no longer holds one.
  // Every mail and thread asked in one turn is one ask of the box, by the reference text each page names it with.
  const subjectOf = asked.together((names: readonly string[]) => subjectsOf(names).then(p => p.subjects))
  const wordsOf = async (what: Nameable): Promise<string | null> => {
    switch (what.type) {
      case "Mail":
        return subjectOf(`mail:${what.hash}`)
      case "Thread":
        return subjectOf(`thread:${what.id}`)
      case "Card":
        return drawnProposals(what.conversation, [what.index]).then(
          drawn => drawn.proposals[0]?.row.card.title ?? null,
          (e: unknown) => {
            if (e instanceof http.ApiError && e.status === 404) return null
            throw e
          },
        )
    }
  }

  // What a page kept of a message's subject answers first; a message no page has read is asked of the box.
  type Named = Extract<Local, { type: "Named" }>
  const named = asked.family(
    (n: Named) => n.key,
    async (n: Named): Promise<string | null> => {
      const kept = tab.cell(registers.page, n.key).get()
      return typeof kept === "string" ? kept : wordsOf(n.what)
    },
  )
  const worded = (n: Named): reading.Reading<Read<text.Text<Answer<"Named">>>> => {
    const c = tab.cell(registers.page, n.key)
    return printed(reading.againOn(named(n), c.hear))
  }

  // The asks of the box, each as its latest asking stands in the asks store; read again when the replicas move.
  const asking = reading.againOn(asked.question(async (): Promise<remote.Stood<text.Text<Answer<"Asks">>>> => remote.restood(await storesync.asks(), v => text.said<Answer<"Asks">>(v))), storesync.watch)

  // One per conversation for the tab's life: what the box holds, and the other words a conflict sets beside it.
  const boxes = new Map<string, { readonly draft: drafts.Draft; box: draftbox.T }>()
  const boxOf = (id: string): { readonly draft: drafts.Draft; box: draftbox.T } => {
    const known = boxes.get(id)
    if (known !== undefined) return known
    const draft = drafts.of(tab.registers, id)
    const made = { draft, box: draftbox.open(draft) }
    boxes.set(id, made)
    return made
  }
  const draftOf = (id: string): reading.Reading<Answer<"Draft">> => {
    const b = boxOf(id)
    const now = (): Answer<"Draft"> => {
      const g = b.draft.read()
      const mine = question.kept(b.box.draft)
      return { draft: b.box.draft, others: g.type === "Conflict" ? g.vs.filter(v => !data.same(v, mine)) : [] }
    }
    return reading.held(now, heard => b.draft.hear(() => ((b.box = draftbox.heard(b.draft, b.box)), heard())))
  }

  // A page is mounted only after the desk has read the address, so its first reading is the route's.
  const where = (r: Route): Answer<"Route"> => ({
    page: r.type,
    conversation: r.type === "conversation" ? r.id : null,
    selected: r.type === "todo" ? r.id : r.type === "typst" ? r.open : "",
    shared: r.type === "add" ? share.body(r.text, r.title) : "",
  })
  // The same route, the same answer, so a reading that did not move wakes nothing downstream.
  let seen: { readonly r: Route; readonly v: lo.T<Answer<"Route">> } | null = null
  const route: reading.Reading<Answer<"Route">> = {
    now: () => {
      const r = address.here()
      if (r === null) return lo.loading
      if (seen === null || seen.r !== r) seen = { r, v: lo.val(where(r)) }
      return seen.v
    },
    hear: heard => address.read.subscribe(heard),
    again: () => {},
    behind: () => null,
  }

  // Why the box refused the fold, until one lands: the one place a failed ask of it becomes the page's problem. The
  // opening and Retry both ask through it.
  let refused: lo.Settled<never> | null = null
  const refusal = source.ears()
  export const foldAsked = (ask: () => Promise<void>): Promise<void> =>
    ask()
      .then(
        () => void (refused = null),
        (e: unknown) => void (refused = lo.error(lo.reason(e))),
      )
      .then(() => refusal.tell())

  // The open chain's rows as the tab's fold shows them; a kept copy asks the box for a fold about now. A fold the tab
  // does not hold, and the box refused, reads as the refusal.
  const shown = reading.held(
    (): Answer<"Fold"> => {
      const f = store.state()
      return onscreen.loaded(f) ? { entries: f.entries, at: f.at } : null
    },
    heard => {
      void foldAsked(ensureFold)
      const unhear = [refusal.hear(heard), store.subscribe(() => heard())]
      return () => unhear.forEach(u => u())
    },
  )
  const folded: typeof shown = {
    ...shown,
    now: () => (refused !== null && !onscreen.loaded(store.state()) ? refused : shown.now()),
  }

  // The files this device holds for the box, read again whenever a row moves.
  const filesHeld = reading.againOn(asked.question(() => uploads.files()), uploads.watch)

  // What this tab wrote that the box has not taken, as the worker last read it.
  const unsentRead = reading.held((): Answer<"Unsent"> => unsent(), watchUnsent)

  const lateRead = reading.held((): Answer<"Late"> => late(), watchLate)

  const shellRead = reading.held((): Answer<"Shell"> => facts.now(), facts.watch)

  const waiting = reading.held((): Answer<"Waiting"> => app.now().waiting, heard => app.hear(a => a.waiting, heard))

  const onDevice = (key: string): reading.Reading<unknown> => {
    const c = tab.cell(registers.kept, key)
    return reading.held(c.get, c.hear)
  }

  const page = (key: string): reading.Reading<unknown> => {
    const c = tab.cell(registers.page, key)
    return reading.held(c.get, c.hear)
  }

  type Of = { readonly [K in Kind]: Extract<Local, { readonly type: K }> }
  // An answer beside the state it was read at, which is null where it holds none of this tab's writes. The box's fold
  // says its heads; the tab's own readings, what waits and what was refused.
  type Read<V> = { readonly v: V; readonly at: At | null }
  // Each answer as the text the page parses: the core worker's as it printed it, a value of this tab's printed here.
  type Readers = { readonly [K in Kind]: (l: Of[K], box: Element, root: Element) => reading.Reading<Read<text.Text<Answer<K>>>> }
  const stating = <A, B>(r: reading.Reading<A>, f: (a: A) => Read<B>): reading.Reading<Read<B>> => reading.map(r, f)
  const unstated = <V>(r: reading.Reading<V>): reading.Reading<Read<V>> => stating(r, v => ({ v, at: null }))
  const printed = <V>(r: reading.Reading<V>): reading.Reading<Read<text.Text<V>>> => unstated(reading.map(r, text.printed))
  const stood = <V>(r: reading.Reading<remote.Stood<V>>): reading.Reading<Read<text.Text<V>>> => stating(r, s => ({ v: text.printed(s.v), at: s.at }))

  const foldAt = (): At | null => {
    const f = store.state()
    if (f.type !== "Shown" || f.by.type !== "Now") return null
    return f.by.reader.type === "Local" ? f.by.reader.writes : { read: { tab: f.by.heads }, waiting: [], refused: [] }
  }

  const readers: Readers = {
    Device: () => printed(here),
    Proposals: () => proposals,
    // Read from the box's fold, which may be older than a write of this tab's: it claims none.
    Decisions: l => unstated(reading.againOn(decisions(l.chain), watchOthers)),
    Conversations: () => stood(listed),
      Answering: () => stood(answering),
    Search: l => stood(searches(l)),
    Stream: l => reading.againOn(reading.arrived(streams(l)), storesync.watch),
    // A window's receipts read the box's memory, which the box's move drops (dressed.ts) after the turn's lines have landed.
    Window: l =>
      reading.againOn(fromFirst(l), heard => {
        const unhear = [storesync.watchConversation(l.id, heard), storesync.watchBox(heard)]
        return () => unhear.forEach(u => u())
      }),
    // Asked again when the box moves, and when this tab's stores move: a tap kept here moves the card.
    Cards: l =>
      reading.againOn(cards(l), heard => {
        const unhear = [storesync.watch(heard), storesync.watchDrawn(heard)]
        return () => unhear.forEach(u => u())
      }),
    Asks: () => asking,
    Draft: l => printed(draftOf(l.id)),
    Uploads: () => printed(filesHeld),
    Ui: l => printed(page(l.key)),
    Named: worded,
    Scroll: (_, box) => {
      const watched = scroll.of(box)
      return printed(reading.held(watched.now, watched.hear))
    },
    Inset: () => printed(reading.held(sources.inset, sources.viewport)),
    Chrome: () => printed(reading.held(width.now, width.hear)),
    Rested: (_, box, root) => printed(rested.of(box, root)),
    Route: () => printed(route),
    Fold: () => stating(folded, v => ({ v: text.printed(v), at: foldAt() })),
    Unsent: () => stating(unsentRead, v => ({ v: text.printed(v), at: unsentAt() })),
    Waiting: () => printed(waiting),
    Late: () => printed(lateRead),
    Kept: l => printed(onDevice(l.key)),
    Shell: () => printed(shellRead),
  }

  // Who makes each one's changes, as the runtime is told: `Person`, this device and its window, is drawn at once, and
  // what waits beside it still waits. What the person's typing or scrolling writes (`Ui`, `Kept`, `Rested`) is
  // `Outside`, or it would move the rows read.
  const by: { readonly [K in Kind]: Whose } = {
    Device: "Person",
    Inset: "Person",
    Chrome: "Person",
    Route: "Person",
    Rested: "Outside",
    Ui: "Outside",
    Kept: "Outside",
    Shell: "Outside",
    Proposals: "Outside",
    Decisions: "Outside",
    Conversations: "Outside",
    Answering: "Outside",
    Search: "Outside",
    Stream: "Outside",
    Window: "Outside",
    Cards: "Outside",
    Asks: "Outside",
    Draft: "Outside",
    Uploads: "Outside",
    Named: "Outside",
    Scroll: "Outside",
    Fold: "Outside",
    Unsent: "Outside",
    Waiting: "Outside",
    Late: "Outside",
  }

  // A page may open on the copy this device kept, which says nothing about now: the first fold that does is still the
  // page's load, which the person asked for, and no news. Every fold after it is news.
  const opening = (): (() => Whose) => {
    let open = true
    return () => {
      const now: Whose = open ? "Person" : by.Fold
      const f = store.state()
      open = open && !(f.type === "Shown" && f.by.type === "Now")
      return now
    }
  }

  /** Whose each message of one listening is, asked once a message. */
  export const whose = (kind: Kind): (() => Whose) => (kind === "Fold" ? opening() : () => by[kind])

  export const of = <K extends Kind>(kind: K, l: Of[K], box: Element, root: Element): reading.Reading<Read<text.Text<Answer<K>>>> => readers[kind](l, box, root)

  const drafted = d.obj({ type: d.oneOf({ Typed: null, Settled: null }), draft: question.decode })

  export const keep = (r: Register, value: unknown): void => {
    switch (r.type) {
      case "Draft": {
        const b = boxOf(r.id)
        const v = drafted(value)
        if (v.type === "Error") throw new Error(`a draft a page kept does not read: ${v.e}`)
        b.box = v.v.type === "Typed" ? draftbox.typed(b.draft, b.box, v.v.draft) : draftbox.settled(b.draft, v.v.draft)
        return
      }
      case "Ui":
        return tab.cell(registers.page, r.key).set(value)
      case "Kept":
        return tab.cell(registers.kept, r.key).set(value)
    }
  }
}
export default local
