// This application's side of a page that is a Rust program (`app/pages`): the handler of each effect of the runtime's sum
// (`app/pages/src/runtime.rs`), registered by name with the host (`prosopon/host.ts`), and the turning of a source into a
// listener. The same for each page; nothing here knows a page.

import type { ActName, Sub, BriefingAt, CalendarAt, Context, ConversationFlags, ConversationsFlags, Core, Effect, InboxFlags, Input, MailFlags, MessageAt, Navigate, NeedsYouFlags, Secret, SecretaryFlags, SettingsFlags, ThreadAt, TodoFlags, TodosFlags, TypstFlags, UnknownAt, Keyed, SheetFlags } from "../wire/generated/pages"
import type { Nothing } from "../wire/generated/prosopon"
import type { Opens } from "../wire/generated/tileshost"
import type { Answer, At, Handle, SubPatch } from "../wire/generated/viewtree"
import type { Draw } from "../view/page"
import type run from "../prosopon/run"
import http from "../wire/http"
import payload from "../wire/generated/payload"
import asked from "../app/asked"
import app from "../app/app"
import time from "../app/time"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import once from "../algebra/once"
import { toast, updates } from "../view/toast"
import { UNDO_WINDOW_MS } from "../todo/undo"
import host from "../prosopon/host"
import { VERDICTS } from "../wire/generated/pages"
import address from "../shell/address"
import effects from "../prosopon/effects"
import announce from "../prosopon/announce"
import sources from "../prosopon/sources"
import blocks from "../app/blocks"
import rendered from "../app/rendered"
import door from "./door"
import signer from "../stores/signer"
import acts from "../stores/acts"
import uploads from "../stores/uploads"
import vouch from "../stores/vouch"
import storesync from "../stores/storesync"
import chains, { refetchFold, resetReplica, unsent, watchUnsent } from "../stores/sync"
import lanes from "../prodrome/lanes"
import parts from "./parts"
import loaded from "./loaded"
import type { KeyTarget } from "../shell/keyboard"
import { clearKeyTarget, keysFree, pass, setKeyTarget } from "../shell/keyboard"
import local from "./local"
import rested from "./rested"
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
      clock: http.ahead(),
      actor: w.me,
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
  // The heads a prices reading says it read, kept by the bytes it was read as: the body is decoded once, here.
  const readOf = new WeakMap<Uint8Array, { [chain in string]?: Array<string> }>()
  const isPrices = (path: string): boolean => path.split("?")[0]?.endsWith("/prices") === true
  const priced = (path: string): Promise<text.Text<unknown>> =>
    http.readDecoded(path, payload.PricesPayload).then(({ text: t, value }) => (readOf.set(t.bytes, value.read), t))
  const held = asked.family(
    (path: string) => path,
    (path: string) => answer(isPrices(path) ? priced(path) : http.read(path)),
  )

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

  const core = (q: Core, lane: lanes.Lane): Promise<text.Text<unknown>> => {
    switch (q.type) {
      case "Fold":
        return local.foldAsked(refetchFold).then(() => text.printed({}))
      case "Reading":
        return chains.ask({ type: "Reading", chain: q.chain, at: q.at }, lane)
      case "Thirty":
        return chains.ask({ type: "Thirty", chain: q.chain, id: q.id, ms: q.ms }, lane)
      case "Tree":
        return chains.ask({ type: "Tree", basis: q.basis, members: q.members, by: q.by }, lane)
      case "Line":
        return writing(storesync.seal(q.line, time.moment())).then(sealed => text.printed(sealed))
      case "Acted":
        return writing(storesync.acted(q.lines)).then(() => text.printed({}))
    }
  }

  const bytesOf = (base64: string): Uint8Array<ArrayBuffer> => Uint8Array.from(atob(base64), c => c.charCodeAt(0))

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
    readonly NeedsYouPage: Omit<NeedsYouFlags, "context">
    readonly TodoPage: Omit<TodoFlags, "context" | "now">
    readonly TodosPage: Omit<TodosFlags, "context" | "now">
    readonly TypstPage: Omit<TypstFlags, "context">
    readonly UnknownPage: UnknownAt
    readonly SheetPage: SheetFlags
  }
  export type Page = keyof Args
  type In = Input<Handle, Handle, Handle>
  type Out = Effect<Handle>

  // The scroll box is the document's, or one the page draws itself, found once drawn; `lane` is the shell's behind the page;
  // `layer` is where it draws what it marks as the window's (`painter.create`).
  export type Around = { readonly box?: () => Element; readonly lane?: lanes.Lane; readonly placed: Placed; readonly layer?: HTMLElement }
  const page_ = (): Element => document.scrollingElement ?? document.documentElement

  // What each mount keeps for its handlers: where the page scrolls, the lane behind it, its place in the application, and
  // the keys it holds, installed again when it is drawn again.
  type Held = { readonly box: () => Element; readonly lane: lanes.Lane; readonly placed: Placed; readonly keys: { held: KeyTarget | null } }

  const { answered } = effects

  // What the framework's handlers ask of this application: the box, the notice, and how long an offer stays.
  const ports: effects.Ports = {
    read: path => settled(http.read(path)),
    post: (path, body) => writing(settled(http.acted(path, body))),
    toast,
    offered: UNDO_WINDOW_MS,
  }

  const handlers: host.Handlers<In, Out, Held> = {
    Keep: e => local.keep(e.register, e.value),
    Sync: () => void storesync.sync(),
    // The re-read comes back through the page's own source; the ask this effect names is let go at once.
    Again: (e, at) => (held(e.path).again(), at.unasked(e.ask)),
    AgainWindow: e => local.againWindow(e.id, e.window),
    Rendered: e => void blocks.store.join(rendered.unslotted(e.pairs)).catch(() => []),
    NewKey: (e, at) => void settled(signer.renew().then(() => text.printed(null))).then(a => (answered(at, e.ask)(a), answeredAfter())),
    Act: (e, at) => {
      const secret = secretOf(at.field, e.secret)
      if (secret === null) return answered(at, e.ask)({ type: "Refused", status: 0, words: "The value you typed is not kept on this page any more; type it again." })
      // Every act is a write of this tab, whichever store it goes to, and what the page then draws of it is the person's.
      const kept = writing(acts.keep(e.act, secret.value)).then(k => {
        if (k.wrote !== undefined && k.wrote !== null) at.wrote(k.wrote)
        return text.printed(k.todo === undefined ? {} : { todo: k.todo })
      })
      return void settled(kept).then(answered(at, e.ask))
    },
    Endorse: (e, at) => void settled(vouch.endorsement(e.actor, e.key).then(text.printed)).then(answered(at, e.ask)),
    // The put follows at once so a file the box withholds is said while the person is still choosing; where it cannot, the
    // exchange puts it before the line that names it.
    Hold: e =>
      void uploads.hold(e.id, bytesOf(e.base64)).then(
        () => uploads.ready([e.id]).catch(() => {}),
        () => toast("This device could not keep that file: remove it and pick it again."),
      ),
    LetGo: e => void uploads.release(e.id).catch(() => {}),
    Put: (e, at) => void settled(uploads.keepPrivate(e.id, e.name)).then(answered(at, e.ask)),
    Go: (e, at) => at.around.placed.request({ type: "Push", url: e.href }),
    Leave: e => address.leave(e.href),
    Replace: (e, at) => at.around.placed.request({ type: "Replace", url: e.href }),
    Back: e => address.back(e.fallback),
    ...effects.performs<Held>(ports),
    // After the spread, so a refusal of the clipboard is said in this app's words, not the browser's exception.
    Copy: (e, at) =>
      void Promise.resolve()
        .then(() => navigator.clipboard.writeText(e.text))
        .then(
          () => effects.notice(toast, "Copied", "Polite", undefined, at.root),
          () => effects.notice(toast, "This device would not copy that. Select the words and copy them by hand.", "Assertive", undefined, at.root),
        ),
    // What the person's own step asked of the core comes back as theirs: the window stays empty until its answer is in.
    Core: (e, at) => {
      // An ask made while one of the person's is out is theirs too: the page asks again when what it asked about moved.
      const mine = stepping || owned > 0
      if (mine) owned++
      const done = (): void => void (mine ? (owned = Math.max(0, owned - 1)) : undefined)
      return void settled(core(e.question, at.around.lane)).then(answered(at, e.ask)).then(done, done)
    },
    Reset: e => void resetReplica(new Set(e.losses)),
    Release: (_e, at) => at.around.placed.release(),
    Undoable: (e, at) => {
      at.lived("Offered")
      setTimeout(() => (at.unasked(e.ask), at.lived("Expired")), Number(e.lasts_ms))
      toast(e.words, { label: "Undo", lasts: Number(e.lasts_ms), onClick: () => answered(at, e.ask)(effects.done(null)) }, at.root)
      announce.shared().say(e.words, "Polite")
    },
    Restore: (e, at) => rested.restore(at.around.box(), e),
    // The page below holds the keys again once this one is let go, and gets this one after the sheet has gone, so its focus is not on the sheet.
    Press: (e, at) => (at.around.placed.release(), queueMicrotask(() => void pass(e.key))),
  }

  // The heads a reading says it read, with what this tab has still open or been refused, as the state it was read at; a reading that names none says nothing, and includes nothing.
  const stateOf = (r: lo.T<Answer>): At | null => {
    if (r.type !== "Val" || r.v.type !== "Done") return null
    const read = readOf.get(r.v.body)
    if (read === undefined) return null
    const { acts, refused } = unsent()
    // A refused object is one the box has had its last word on: the state names it, so the reading that says so answers the act.
    const named = refused.map(x => x.name)
    return { read: named.length === 0 ? read : { ...read, refused: named }, waiting: acts.map(a => a.name), refused: named }
  }

  // Whether this tab owes a write: one it has open, or sent and not yet seen come back from the box. While it does the page reports no
  // rows in view: a reading that follows the person's own write is theirs, never news to hold behind "N updates".
  let owed = false
  // The write has left the unsent list; the answer that comes after that is the box's reading of it.
  let sent = false
  const owe = (): void => {
    owed = true
    sent = false
  }
  // A write this tab makes is owed from the moment it starts, and sent when it ends, however it ends.
  const writing = <A>(p: Promise<A>): Promise<A> => (owe(), p.finally(() => void (sent = true)))
  const settle = (): void => {
    if (unsent().acts.length > 0) owe()
    else if (owed) sent = true
  }
  const answeredAfter = (): void => {
    if (!sent) return
    sent = false
    owed = false
  }
  // How many sources have asked the box and not yet had their answer. The answer to a page's own asking (a new filter, a new
  // page) is the person's too, so the window stays empty until it is in.
  let loading = 0
  // True from the person's step until the effects it asked for have been handled.
  let stepping = false
  // How many questions of the core that the person's step began are still out.
  let owned = 0

  // A source is turned into its listener here and nowhere else; the slot is the handle of the ask its inputs carry.
  const listen = (ask: Handle, source: Sub, send: (i: In) => void, at: host.Listening<Held>): (() => void) => {
    const { box, lane, keys } = at.around
    switch (source.type) {
      case "Hold": {
        const q = held(source.path)
        let counted = false
        const tell = (): void => {
          const reading = q.now()
          const waiting = reading.type === "Loading"
          if (waiting && !counted) {
            counted = true
            loading++
          }
          send({ type: "Held", ask, reading, behind: q.behind(), at: stateOf(reading) })
          if (!waiting && counted) {
            counted = false
            loading--
          }
          answeredAfter()
        }
        const unheard = host.heard(tell, f => q.hear(f))
        tell()
        return () => {
          unheard()
          if (!counted) return
          counted = false
          loading--
        }
      }
      case "Watch": {
        const unwatch = local.watching(source.local, lane)
        const r = local.of(source.local.type, source.local, box(), at.root)
        const tell = (): void => {
          send({ type: "Held", ask, reading: lo.map(r.now(), (body): Answer => ({ type: "Done", body: body.bytes })), behind: null, at: null })
        }
        // Where the box rested is told in the task of the pagehide that moved it: a page left at once keeps it.
        const unhear = source.local.type === "Rested" ? r.hear(tell) : host.heard(tell, f => r.hear(f))
        tell()
        return () => (unhear(), unwatch())
      }
      case "Stream":
        return sources.open(source.path, ask, send)
      case "Keys": {
        const press = (key: Keyed) => (): void => send({ type: "Heard", ask, frame: JSON.stringify(key), at: null })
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
        return sources.at((instant, k) => clock.wake(clock.at(instant), k), ask, source.instant, send)
      case "Frames":
        return sources.frames(ask, send)
    }
  }

  const TOUCHES: readonly string[] = ["pointerdown", "wheel", "touchstart", "keydown"]
  let listening = false

  // Until the person first touches THIS page it reports no rows in view: what fills a page in as it opens is taken at once. The same
  // while this tab owes a write or a source is asking: what comes back then is the person's own. The window is told to the machine
  // just before each reading it decides, so what that tells lets through is painted with the reading, never dropped.
  const opening = (machine: run.Module, root: Element): run.Module => {
    if (!listening) {
      listening = true
      watchUnsent(settle)
    }
    let touched = false
    // The rows the run loop last saw in view, and the ones the machine was last told.
    let seen: Uint32Array<ArrayBuffer> = new Uint32Array()
    let told: Uint32Array<ArrayBuffer> = new Uint32Array()
    const touch = (e: Event): void => {
      if (e.target instanceof Node && !root.contains(e.target) && e.target !== document.body && e.target !== document.documentElement) return
      touched = true
      for (const kind of TOUCHES) window.removeEventListener(kind, touch, true)
    }
    for (const kind of TOUCHES) window.addEventListener(kind, touch, { capture: true, passive: true })
    const joined = (first: Uint8Array | undefined, then: Uint8Array | undefined): Uint8Array | undefined => {
      if (first === undefined) return then
      if (then === undefined) return first
      const both = new Uint8Array(first.length + then.length)
      both.set(first)
      both.set(then, first.length)
      return both
    }
    const window_ = (): Uint32Array<ArrayBuffer> => (touched && !owed && loading === 0 && owned === 0 ? seen : new Uint32Array())
    const same = (x: Uint32Array, y: Uint32Array): boolean => x.length === y.length && x.every((v, i) => v === y[i])
    const sync = (target: run.Module): Uint8Array | undefined => {
      const want = window_()
      if (same(want, told)) return undefined
      told = want
      return target.look(want)
    }
    return new Proxy(machine, {
      get: (target, name) => {
        const member: unknown = Reflect.get(target, name)
        if (typeof member !== "function") return member
        if (name === "free") return () => (TOUCHES.forEach(kind => window.removeEventListener(kind, touch, true)), target.free())
        if (name === "look") return (ids: Uint32Array<ArrayBuffer>) => ((seen = ids), (told = window_()), target.look(told))
        if (name === "event") return (...a: Parameters<run.Module["event"]>) => ((stepping = true), target.event(...a))
        if (name === "effects") return () => (queueMicrotask(() => (stepping = false)), target.effects())
        if (name === "input") return (json: string) => joined(sync(target), target.input(json))
        if (name === "reply") return (json: string, text: Uint8Array) => joined(sync(target), target.reply(json, text))
        return member.bind(target)
      },
    })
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
      const painted = (input: In | null, patched: readonly SubPatch<Handle, Sub>[]): void =>
        (input === null ? !patched.some(p => p.type === "Start") : input.type === "Held" && input.reading.type !== "Loading") ? drew() : undefined
      return host.mount<In, Out, Handle, Sub, Held>(
        {
          page,
          flags: () => JSON.stringify({ ...args, context: context(placed), now: time.now() }),
          make: flags => opening(new glue[page](flags), root),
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
          updates,
        },
        root,
      )
    }
  }
}
export default program
