// This application's side of a page that is a Rust program (`app/pages`): the handler of each effect of the runtime's sum
// (`app/pages/src/runtime.rs`), registered by name with the host (`host/host.ts`), and the turning of a source into a
// listener. The same for each page; nothing here knows a page.

import type { Act, ActName, Slot, Sub, BriefingAt, CalendarAt, Context, ConversationFlags, ConversationsFlags, Opens, Core, DraftFlags, Effect, InboxFlags, Input, MailFlags, MessageAt, Navigate, NeedsYouFlags, Nothing, Secret, SecretaryFlags, SettingsFlags, ThreadAt, TodoFlags, TodosFlags, TypstFlags, UnknownAt, Keyed, SheetFlags } from "../wire/generated/pages"
import type { Answer, SubPatch } from "../wire/generated/viewtree"
import type { Draw } from "../view/page"
import http from "../wire/http"
import asked from "../app/asked"
import app from "../app/app"
import time from "../app/time"
import portal from "../app/portal"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import once from "../algebra/once"
import stream from "../algebra/stream"
import { toast } from "../view/toast"
import { UNDO_WINDOW_MS } from "../todo/undo"
import host from "../host/host"
import { VERDICTS } from "../wire/generated/pages"
import address from "../shell/address"
import scroll from "../painter/scroll"
import blocks from "../app/blocks"
import rendered from "../app/rendered"
import door from "./door"
import signer from "../stores/signer"
import intentsync from "../stores/intentsync"
import type intents from "../stores/intents"
import type asks from "../stores/asks"
import vouch from "../stores/vouch"
import storesync from "../stores/storesync"
import chains, { resetReplica } from "../stores/sync"
import lanes from "../prodrome/lanes"
import { lifecycleEvent, loadCore } from "../stores/core"
import parts from "./parts"
import loaded from "./loaded"
import type { KeyTarget } from "../shell/keyboard"
import { clearKeyTarget, keysFree, pass, setKeyTarget } from "../shell/keyboard"
import local from "./local"
import rehearsal from "./rehearsal"
import text from "../wire/text"

export namespace program {
  // Settles once a program first paints what it read, or why it could not; for a program that reads nothing, at its first
  // patch. What the shell's own readings wait for.
  let drew = (): void => {}
  export const firstDrawn: Promise<void> = new Promise(done => (drew = done))

  // Once per tab; the load is a User Timing measure the bench reads.
  export const module = once.of(async () => {
    const t0 = performance.now()
    const worker = new Worker(new URL("./pagework.js", import.meta.url), { type: "module" })
    const work = rehearsal.start(worker, app.now().zone, time.now(), rehearsal.hold)
    return work.loading(async () => {
      const [glue, compiled] = await Promise.all([
        import("./views.js"),
        WebAssembly.compileStreaming(fetch(new URL("./views_bg.wasm", import.meta.url).href)),
      ])
      await Promise.all([glue.default({ module_or_path: compiled }), work.rehearse(compiled), work.offsets])
      performance.measure("views:load", { start: t0, end: performance.now() })
      loaded.keep(glue)
      return glue
    })
  }).get

  type Who = { readonly me: string | null; readonly reach: app.Reach }
  const whoOf = (a: app.App): Who => ({ me: app.actor(a), reach: app.reach(a) })
  const same = (w: Who, was: Who): boolean => w.me === was.me && app.sameReach(w.reach, was.reach)

  export type Shown = "Drawn" | "Hidden"
  // Where a page stands, which its host says: how a page it opens is drawn, whether it is drawn, and its requests of the
  // application, a page to go to and to be let go.
  export type Placed = {
    readonly opens: () => Opens
    readonly shown: () => Shown
    readonly hear: (moved: () => void) => () => void
    readonly request: (to: Navigate<string>) => void
    readonly release: () => void
  }

  const context = (placed: Placed): Context => {
    const a = app.now()
    const w = whoOf(a)
    const key = a.who.type === "Writes" && (a.who.key.type === "Untrusted" || a.who.key.type === "Revoked") ? a.who.key.type === "Untrusted" ? "untrusted" : "revoked" : "not_the_key"
    return {
      // A device whose only pointer is a finger is touched; a keyboard with no trackpad cannot be seen from a page, so
      // on a tablet it gets the Send button and Enter's new line.
      keys: window.matchMedia("(pointer: coarse)").matches && !window.matchMedia("(any-pointer: fine)").matches ? "Touch" : "Physical",
      opens: placed.opens(),
      gate: w.reach.type === "Writes" ? "writes" : w.me !== null ? "reads" : "views",
      reach: w.reach.type === "Reads" ? { type: "Reads", said: w.reach.said, settings: w.reach.settings, key } : { type: w.reach.type },
      offsets: [...rehearsal.offsetsOf(a.zone)],
      categories: [...a.categories],
      clock: http.ahead(),
    }
  }

  // A 4xx is the box deciding no, an answer the page reads; no answer, or a 5xx, is a failure.
  const answer = (p: Promise<text.Text<unknown>>): Promise<Answer> =>
    p.then(
      (body): Answer => ({ type: "Done", body: body.bytes }),
      (e: unknown): Answer => {
        if (e instanceof http.ApiError && !http.unanswered(e)) return { type: "Refused", status: e.status, words: e.message }
        throw e
      },
    )

  const settled = (p: Promise<text.Text<unknown>>): Promise<Answer> =>
    answer(p).catch((e: unknown): Answer => ({ type: "Refused", status: e instanceof http.ApiError ? e.status : 0, words: lo.reason(e) }))

  // One register per path, so a page opened again draws what the tab last read.
  const held = asked.family(
    (path: string) => path,
    (path: string) => answer(http.read(path)),
  )
  const done = (v: unknown): Answer => ({ type: "Done", body: text.printed(v).bytes })

  // Kept in this tab's memory only (no register, replica or storage) so a later act resends it; the page never holds it.
  const secrets = new Map<string, string>()
  const secretOf = (field: (name: string) => Element | null, s: Secret): { readonly value: string | undefined } | null => {
    switch (s.type) {
      case "None":
        return { value: undefined }
      case "Field": {
        const at = field(s.field)
        const value = at instanceof HTMLInputElement ? at.value : ""
        secrets.set(s.keep, value)
        return { value }
      }
      case "Kept": {
        const value = secrets.get(s.kept)
        secrets.delete(s.kept)
        return value === undefined ? null : { value }
      }
    }
  }

  // A lifecycle event is spelled by the core at the instant it is asked, as this device's actor.
  const ask = async (a: Act): Promise<asks.Ask> =>
    a.type === "Topic" ? { type: "Topic", write: a.write, at: time.moment() }
    : a.type === "Lifecycle" ? { type: "Seal", chain: a.chain, event: lifecycleEvent(await loadCore(), a.kind, a.todo, time.moment(), app.actor(app.now()) ?? "", a.note) }
    : a

  const core = (q: Core, lane: lanes.Lane): Promise<text.Text<unknown>> => {
    switch (q.type) {
      case "Reading":
        return chains.ask({ type: "Reading", chain: q.chain, at: q.at }, lane)
      case "Thirty":
        return chains.ask({ type: "Thirty", chain: q.chain, id: q.id, ms: q.ms }, lane)
      case "Tree":
        return chains.ask({ type: "Tree", basis: q.basis, members: q.members, by: q.by }, lane)
      case "Line":
        return storesync.seal(q.line, time.moment()).then(sealed => text.printed(sealed))
      case "Acted":
        return storesync.acted(q.lines).then(() => text.printed(null))
    }
  }

  type Args = {
    readonly MailPage: Omit<MailFlags, "context">
    readonly MessagePage: MessageAt
    readonly ThreadPage: ThreadAt
    readonly MemoryPage: Nothing
    readonly AboutPage: Nothing
    readonly CalendarPage: CalendarAt
    readonly BriefingsPage: Nothing
    readonly BriefingPage: BriefingAt
    readonly SettingsPage: Omit<SettingsFlags, "context">
    readonly InboxPage: Omit<InboxFlags, "context" | "now">
    readonly SecretaryPage: Omit<SecretaryFlags, "context" | "now">
    readonly ConversationPage: Omit<ConversationFlags, "context">
    readonly ConversationsPage: Omit<ConversationsFlags, "context" | "now">
    readonly DraftPage: Omit<DraftFlags, "context">
    readonly NeedsYouPage: Omit<NeedsYouFlags, "context">
    readonly TodoPage: Omit<TodoFlags, "context" | "now">
    readonly TodosPage: Omit<TodosFlags, "context" | "now">
    readonly TypstPage: Omit<TypstFlags, "context">
    readonly UnknownPage: UnknownAt
    readonly SheetPage: SheetFlags
  }
  export type Page = keyof Args
  type In = Input<unknown, unknown, unknown>
  type Out = Effect<unknown>

  // The scroll box is the document's, or one the page draws itself, found once drawn; `lane` is the shell's behind the page;
  // `layer` is where it draws what it marks as the window's (`painter.create`).
  export type Around = { readonly box?: () => Element; readonly lane?: lanes.Lane; readonly placed: Placed; readonly layer?: HTMLElement }
  const page_ = (): Element => document.scrollingElement ?? document.documentElement

  // What each mount keeps for its handlers: where the page scrolls, the lane behind it, its place in the application, and
  // the keys it holds, installed again when it is drawn again.
  type Held = { readonly box: () => Element; readonly lane: lanes.Lane; readonly placed: Placed; readonly keys: { held: KeyTarget | null } }
  type At = host.At<In, Held>

  const answered = (at: At, ask: unknown) => (a: Answer): void => {
    at.send({ type: "Answered", ask, answer: a })
    at.answered()
  }

  const handlers: host.Handlers<In, Out, Held> = {
    Keep: e => local.keep(e.register, e.value),
    Sync: () => void storesync.sync(),
    Again: e => held(e.path).again(),
    AgainWindow: e => local.againWindow(e.id, e.window),
    Rendered: e => void blocks.store.join(rendered.unslotted(e.pairs)).catch(() => []),
    Get: (e, at) => void settled(http.read(e.path)).then(answered(at, e.ask)),
    Post: (e, at) => void settled(http.acted(e.path, e.body)).then(answered(at, e.ask)),
    NewKey: (e, at) => void settled(signer.renew().then(() => text.printed(null))).then(answered(at, e.ask)),
    Act: (e, at) => {
      const secret = secretOf(at.field, e.secret)
      if (secret === null) return answered(at, e.ask)(done({ type: "Already" }))
      // Told as answered, a taken answer reaches the page before the read-back; anything else waits for it.
      let told = false
      const heard = (a: intents.Answer): void => {
        if (e.told !== "Answered" || a.type !== "Taken") return
        told = true
        answered(at, e.ask)(done({ type: "Answered", answer: a, held: false }))
      }
      return void settled(ask(e.act).then(a => intentsync.ask(a, secret.value, heard)).then(text.printed)).then(a => (told ? undefined : answered(at, e.ask)(a)))
    },
    Endorse: (e, at) => void settled(vouch.endorsement(e.actor, e.key).then(text.printed)).then(answered(at, e.ask)),
    Timer: (e, at) => at.later(e.after, () => answered(at, e.ask)(done(time.now()))),
    Focus: (e, at) => {
      const target = at.field(e.field)
      const busy = document.activeElement
      if (!(target instanceof HTMLElement)) return
      if (busy !== target && (busy instanceof HTMLInputElement || busy instanceof HTMLTextAreaElement)) return
      target.focus()
      // A field takes the caret at the end of its words; anything else is brought into sight.
      if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return target.setSelectionRange(target.value.length, target.value.length)
      return target.scrollIntoView({ block: "nearest" })
    },
    Scroll: (e, at) => (e.to.type === "Keep" ? undefined : scroll.move(at.around.box(), at.root, e.to)),
    Copy: (e, at) => void navigator.clipboard.writeText(e.text).then(() => toast("Copied", undefined, at.root), (x: unknown) => toast(lo.reason(x), undefined, at.root)),
    Go: (e, at) => at.around.placed.request({ type: "Push", url: e.href }),
    Leave: e => address.leave(e.href),
    Replace: (e, at) => at.around.placed.request({ type: "Replace", url: e.href }),
    Back: e => address.back(e.fallback),
    Toast: (e, at) => void toast(e.words, undefined, at.root),
    Offer: (e, at) => {
      at.lived("Offered")
      setTimeout(() => at.lived("Expired"), UNDO_WINDOW_MS)
      return void toast(e.words, { label: e.label, onClick: () => answered(at, e.ask)(done(null)) }, at.root)
    },
    Core: (e, at) => void settled(core(e.question, at.around.lane)).then(answered(at, e.ask)),
    Reset: e => void resetReplica(new Set(e.losses)),
    Screenshots: e => portal.ask(e.to),
    Release: (_e, at) => at.around.placed.release(),
    // The page below holds the keys again once this one is let go.
    Press: (e, at) => (at.around.placed.release(), void pass(e.key)),
    Mark: e => void requestAnimationFrame(() => (performance.clearMarks(e.name), performance.mark(e.name))),
  }

  // A source is turned into its listener here and nowhere else; the slot is the ask its inputs carry.
  const listen = (slot: Slot<unknown, unknown, unknown>, source: Sub, send: (i: In) => void, at: host.Listening<Held>): (() => void) => {
    const ask = slot.of
    const { box, lane, keys } = at.around
    switch (source.type) {
      case "Hold": {
        const q = held(source.path)
        const tell = (): void => {
          send({ type: "Held", ask, reading: q.now(), behind: q.behind() })
        }
        const unheard = host.heard(tell, f => q.hear(f))
        tell()
        return unheard
      }
      case "Watch": {
        const unwatch = local.watching(source.local, lane)
        const r = local.of(source.local.type, source.local, box())
        const tell = (): void => {
          send({ type: "Held", ask, reading: lo.map(r.now(), (body): Answer => ({ type: "Done", body: body.bytes })), behind: null })
        }
        const unhear = host.heard(tell, f => r.hear(f))
        tell()
        return () => (unhear(), unwatch())
      }
      case "Stream":
        return stream.open(stream.of(source.path), { opened: () => send({ type: "Opened", ask }), gaveUp: () => send({ type: "Lost", ask }), frame: frame => send({ type: "Heard", ask, frame }) }, stream.browser)
      case "Keys": {
        const press = (key: Keyed) => (): void => send({ type: "Heard", ask, frame: JSON.stringify(key) })
        const on = new Set(source.keys)
        const target: KeyTarget = {
          ...(on.has("Move") ? { move: (by: number) => press({ type: "Move", by })() } : {}),
          ...(on.has("Open") ? { open: press({ type: "Open" }) } : {}),
          ...(on.has("Close") ? { close: press({ type: "Close" }) } : {}),
          ...(on.has("Act") ? { act: (name: ActName) => press({ type: "Act", name })() } : {}),
          ...(on.has("Undo") ? { undo: press({ type: "Undo" }) } : {}),
          ...(on.has("Redo") ? { redo: press({ type: "Redo" }) } : {}),
          ...(on.has("Search") ? { focusSearch: press({ type: "Search" }) } : {}),
          ...(on.has("Add") ? { add: press({ type: "Add" }) } : {}),
          ...(on.has("Escape") ? { escape: () => (press({ type: "Escape" })(), true) } : {}),
          within: at.root,
        }
        keys.held = target
        // A hidden page takes the keys when it is drawn again (`showed`).
        if (at.drawn()) setKeyTarget(target)
        return () => ((keys.held = keys.held === target ? null : keys.held), clearKeyTarget(target))
      }
      case "At":
        // Answered with the instant at the earliest, so a timer that fires a moment early still reaches it.
        return clock.wake(clock.at(source.instant), () => send({ type: "Answered", ask, answer: done(Math.max(time.now(), source.instant)) }))
      case "Frames": {
        // The next frame is asked before this one is answered: the answer may end the source, which cancels the next.
        let f = requestAnimationFrame(function tick() {
          f = requestAnimationFrame(tick)
          send({ type: "Answered", ask, answer: done(null) })
        })
        return () => cancelAnimationFrame(f)
      }
    }
  }

  // Only the module is awaited: the page draws when the caller calls what this returns.
  export const mount = async <P extends Page>(page: P, args: Args[P], around: Around): Promise<Draw> => {
    const placed = around.placed
    const layer = around.layer ?? null
    const glue = await module()
    return root => {
      const box = around.box ?? page_
      const mine: Held = { box, lane: around.lane ?? lanes.FIRST, placed, keys: { held: null } }
      const keeps = (e: Out): boolean => e.type === "Scroll" && e.to.type === "Keep"
      const painted = (input: In | null, patched: readonly SubPatch<Slot<unknown, unknown, unknown>, Sub>[]): void =>
        (input === null ? !patched.some(p => p.type === "Start") : input.type === "Held" && input.reading.type !== "Loading") ? drew() : undefined
      return host.mount<In, Out, Slot<unknown, unknown, unknown>, Sub, Held>(
        {
          page,
          flags: () => JSON.stringify({ ...args, context: context(placed), now: time.now() }),
          make: flags => new glue[page](flags),
          parts: parts,
          door,
          layer,
          box,
          around: mine,
          standing: placed,
          verdicts: VERDICTS,
          handlers,
          keeps,
          listen,
          surroundings: { input: () => ({ type: "Context", ...context(placed) }), hear: [f => app.hear(whoOf, f, same), f => http.heardClock(f)] },
          hid: x => (x.keys.held === null ? undefined : clearKeyTarget(x.keys.held)),
          // Its keys only where no page on screen holds them.
          showed: x => (x.keys.held !== null && keysFree() ? setKeyTarget(x.keys.held) : undefined),
          painted,
        },
        root,
      )
    }
  }
}
export default program
