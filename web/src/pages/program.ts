// This application's side of a page that is a Rust program (`app/pages`): the handler of each effect of the runtime's sum
// (`app/pages/src/runtime.rs`), registered by name with the host (`prosopon/host.ts`), and the turning of a source into a
// listener. The same for each page; nothing here knows a page.

import type { ActName, Offered, Sub, BriefingAt, CalendarAt, Context, ConversationFlags, ConversationsFlags, Core, Effect, InboxFlags, Input, MailFlags, MessageAt, Navigate, NeedsYouFlags, Secret, SecretaryFlags, SettingsFlags, ThreadAt, TodoFlags, TodosFlags, TypstFlags, UnknownAt, Keyed, SheetFlags } from "../wire/generated/pages"
import type { Nothing } from "../wire/generated/prosopon"
import type { Opens } from "../wire/generated/tileshost"
import type { Answer, At, Fetching, Handle, SubPatch } from "../wire/generated/viewtree"
import type { Draw } from "../view/page"
import http from "../wire/http"
import wait from "../wire/wait"
import data from "../algebra/data"
import asked from "../app/asked"
import app from "../app/app"
import time from "../app/time"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import once from "../algebra/once"
import tokens from "../prosopon/tokens"
import { drawWaiting, news, toast } from "../view/toast"
import host from "../prosopon/host"
import type run from "../prosopon/run"
import { VERDICTS } from "../wire/generated/pages"
import address from "../shell/address"
import effects from "../prosopon/effects"
import sources from "../prosopon/sources"
import blocks from "../app/blocks"
import rendered from "../app/rendered"
import door from "./door"
import remote from "../stores/remote"
import writes from "../prosopon/writes"
import signer from "../stores/signer"
import acts from "../stores/acts"
import uploads from "../stores/uploads"
import vouch from "../stores/vouch"
import storesync from "../stores/storesync"
import chains, { refetchFold, resetReplica } from "../stores/sync"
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

  // What this tab says no to before it asks the box (a key it cannot make, a value it no longer holds) reads as a bad request.
  const refusedHere = (words: string): Answer => ({ type: "Refused", status: 400, words })

  const settled = (p: Promise<text.Text<unknown>>): Promise<Answer> =>
    answer(p).catch((e: unknown): Answer => (e instanceof wait.Unreached || e instanceof http.ApiError ? { type: "Unreached" } : refusedHere(lo.reason(e))))

  // One register per path, so a page opened again draws what the tab last read.
  // With each answer, the tab's writes its state holds, and those of them it may hold without their result: the same words
  // at a state that holds one more, or that has one more result, are a new reading.
  type Read = { readonly answer: Answer; readonly holds: readonly string[]; readonly waiting: readonly string[] }
  // The tab's writes the box was done with: it performed these before it was asked anything that follows.
  const settledNow = async (): Promise<readonly string[]> => {
    const named = writes.recent()
    if (named.length === 0) return named
    // Where the worker cannot say, none is done with.
    const waiting = await remote.stood({ type: "Outstanding" }, lanes.FIRST).then(
      s => new Set(s.at.waiting),
      () => new Set(named),
    )
    return named.filter(n => !waiting.has(n))
  }
  const held = asked.family(
    (path: string) => path,
    async (path: string): Promise<Read> => {
      const settled = new Set(await settledNow())
      const read = http.read(path)
      const said = await answer(read.then(r => r.text))
      const holds = said.type === "Done" ? (await read).holds : []
      return { answer: said, holds, waiting: holds.filter(n => !settled.has(n)) }
    },
    (next, was) =>
      data.same(next.answer, was.answer) && next.holds.every(name => was.holds.includes(name)) && was.waiting.every(name => next.waiting.includes(name)),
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
      case "Thirty":
        return chains.ask({ type: "Thirty", chain: q.chain, id: q.id, ms: q.ms }, lane)
      case "Line":
        return storesync.seal(q.line, time.moment()).then(sealed => text.printed(sealed))
      case "Acted":
        return storesync.acted(q.lines).then(() => text.printed({}))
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
  type In = Input<Handle, Handle, Handle> | sources.Stored
  type Source = Sub | Fetching
  type Out = Effect<Handle>

  // The scroll box is the document's, or one the page draws itself, found once drawn; `lane` is the shell's behind the page;
  // `layer` is where it draws what it marks as the window's (`painter.create`).
  export type Around = { readonly box?: () => Element; readonly lane?: lanes.Lane; readonly placed: Placed; readonly layer?: HTMLElement }
  const page_ = (): Element => document.scrollingElement ?? document.documentElement

  // What each mount keeps for its handlers: where the page scrolls, the lane behind it, its place in the application, and
  // the keys it holds, installed again when it is drawn again.
  type Held = { readonly box: () => Element; readonly lane: lanes.Lane; readonly placed: Placed; readonly keys: { held: KeyTarget | null } }

  const { answered } = effects

  // The application's notice as the framework asks for it, one with a button standing for `lasts` ms.
  const lasting = (lasts: number): effects.Ports["toast"] => (words, action, within) =>
    toast(words, action && { ...action, lasts }, within)

  // What the framework's handlers ask of this application: the box and the notice.
  const ports: effects.Ports = {
    read: path => settled(http.read(path).then(r => r.text)),
    post: (path, body) => settled(http.acted(path, body)),
    toast: lasting(tokens.ms("--m-toast")),
  }

  // The pages keep what is the person's through the app's own registers (`local`) and the core, so none sends these.
  const unasked = (e: Out, at: host.At<In, Held>): void =>
    void effects.notice(ports.toast, `This page has no ${e.type}.`, "Assertive", undefined, at.root)

  const handlers: host.Handlers<In, Out, Held> = {
    Keep: unasked,
    Forget: unasked,
    SetRegister: e => local.keep(e.register, e.value),
    Sync: () => void storesync.sync(),
    // The re-read comes back through the page's own source, so the ask is answered at once with nothing.
    Again: (e, at) => (held(e.path).again(), answered(at, e.ask)(effects.done({}))),
    AgainWindow: e => local.againWindow(e.id, e.window),
    Rendered: e => void blocks.store.join(rendered.unslotted(e.pairs)).catch(() => []),
    NewKey: (e, at) => void settled(signer.renew().then(() => text.printed(null))).then(answered(at, e.ask)),
    Act: (e, at) => {
      const secret = secretOf(at.field, e.secret)
      if (secret === null) return answered(at, e.ask)(refusedHere("The value you typed is not kept on this page any more; type it again."))
      const kept = acts.keep(e.act, secret.value).then(k => text.printed(k.todo === undefined ? {} : { todo: k.todo }))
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
          () => effects.notice(ports.toast, "Copied", "Polite", undefined, at.root),
          () => effects.notice(ports.toast, "This device would not copy that. Select the words and copy them by hand.", "Assertive", undefined, at.root),
        ),
    Core: (e, at) => void settled(core(e.question, at.around.lane)).then(answered(at, e.ask)),
    Reset: e => void resetReplica(new Set(e.losses)),
    Release: (_e, at) => at.around.placed.release(),
    // Answered once, at the press or when the time is up. The timer is the window's own, not the page's, so it still answers
    // after the page is left, and the notice's button stays good for as long.
    Undoable: (e, at) => {
      let open = true
      const end = (how: Offered): void => {
        if (!open) return
        open = false
        answered(at, e.ask)(effects.done(how))
      }
      setTimeout(() => end({ type: "Lapsed" }), Number(e.lasts_ms))
      effects.notice(lasting(Number(e.lasts_ms)), e.words, "Polite", { label: "Undo", onClick: () => end({ type: "Pressed" }) }, at.root)
    },
    Restore: (e, at) => rested.restore(at.around.box(), e),
    // The page below holds the keys again once this one is let go, and gets this one after the sheet has gone, so its focus is not on the sheet.
    Press: (e, at) => (at.around.placed.release(), queueMicrotask(() => void pass(e.key))),
  }

  // A source is turned into its listener here and nowhere else; the slot is the handle of the ask its inputs carry.
  const listen = (ask: Handle, source: Source, send: (i: In) => void, at: host.Listening<Held>): (() => void) => {
    const { box, lane, keys } = at.around
    switch (source.type) {
      // A page of reads asks for a path: the app's own register of it answers, the text as it came. What the box said no to is
      // told as a refusal, with its words, and the page stays reached; only no answer, or a body held while the box is not
      // reached, is told as not reached.
      case "Get": {
        const q = held(source.path)
        const tell = (): void => {
          const reading = lo.map(q.now(), v => v.answer)
          const behind = q.behind()
          if (reading.type === "Val" && reading.v.type === "Done") send({ type: "Stored", whose: "Outside", ask, body: reading.v.body, at: behind === null ? time.now() : behind.since })
          if (reading.type === "Val" && reading.v.type === "Refused") send({ type: "Refused", ask, words: reading.v.words })
          if (reading.type === "Error" || behind !== null) send({ type: "Unreached", ask })
        }
        const unheard = host.heard(tell, f => q.hear(f))
        tell()
        return unheard
      }
      case "Wait":
        return sources.fetching(source, ask, send)
      case "Hold": {
        const q = held(source.path)
        const tell = (): void => {
          const r = q.now()
          const at: At | null = r.type === "Val" ? { read: { box: [...r.v.holds] }, waiting: [...r.v.waiting], refused: [] } : null
          send({ type: "Held", ask, reading: lo.map(r, v => v.answer), behind: q.behind(), at })
        }
        const unheard = host.heard(tell, f => q.hear(f))
        tell()
        return unheard
      }
      case "Watch": {
        const unwatch = local.watching(source.local, lane)
        const r = local.of(source.local.type, source.local, box(), at.root)
        const tell = (): void => {
          const now = r.now()
          send({ type: "Held", ask, reading: lo.map(now, (read): Answer => ({ type: "Done", body: read.v.bytes })), behind: null, at: now.type === "Val" ? now.v.at : null })
        }
        // Where the box rested is told in the task of the pagehide that moved it: a page left at once keeps it.
        const changed = local.by[source.local.type] === "Person" ? (): void => (tell(), queueMicrotask(() => drawWaiting(at.root))) : tell
        const unhear = source.local.type === "Rested" ? r.hear(changed) : host.heard(changed, f => r.hear(f))
        tell()
        return () => (unhear(), unwatch())
      }
      case "Stream":
        return sources.open(source.from, ask, send)
      case "Keys": {
        // A key is the person's own step, but the runtime hears a source's later messages as readings: what waits is drawn with it.
        const press = (key: Keyed) => (): void => (send({ type: "Heard", ask, frame: JSON.stringify(key), id: "", at: null }), queueMicrotask(() => drawWaiting(at.root)))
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
      // No page asks for the library's own store: `Hold` and `Watch` above are where the readings of this app come from.
      case "Device":
        return () => {}
    }
  }

  const TOUCHES: readonly string[] = ["pointerdown", "wheel", "touchstart", "keydown"]
  // Until the person first touches THIS page it reports no rows in view: what fills a page in as it opens is taken at once.
  const opening = (machine: run.Module, root: Element): run.Module => {
    let touched = false
    let seen: { readonly anchor: number | undefined; readonly ids: Uint32Array<ArrayBuffer> } = { anchor: undefined, ids: new Uint32Array() }
    const letGo = (): void => TOUCHES.forEach(kind => window.removeEventListener(kind, touch, true))
    const touch = (e: Event): void => {
      if (e.target instanceof Node && !root.contains(e.target) && e.target !== document.body && e.target !== document.documentElement) return
      touched = true
      letGo()
      // Nothing is held while no row is in view, so the wider window lets nothing through.
      machine.look(seen.anchor, seen.ids)
    }
    for (const kind of TOUCHES) window.addEventListener(kind, touch, { capture: true, passive: true })
    return new Proxy(machine, {
      get: (target, name) => {
        const member: unknown = Reflect.get(target, name)
        if (typeof member !== "function") return member
        if (name === "free") return () => (letGo(), target.free())
        // What fills a page in as it opens is not new to the person, so each such row counts as told.
        if (name === "news") return () => {
          while (!touched && target.next_new() !== undefined);
          return target.news()
        }
        if (name === "look") return (anchor: number | undefined, ids: Uint32Array<ArrayBuffer>) => ((seen = { anchor, ids }), touched ? target.look(anchor, ids) : target.look(undefined, new Uint32Array()))
        return member.bind(target)
      },
    })
  }

  // Only the module is awaited: the page draws when the caller calls what this returns.
  export const mount = <P extends Page>(page: P, args: Args[P], around: Around): Promise<Draw> => open(page, args, around, false)

  // A page of reads is told only the offsets its instants are said by, and no surroundings: what it reads it asks for. The table says which pages are read so.
  export const read = <P extends Page>(page: P, args: Args[P], around: Around): Promise<Draw> => open(page, args, around, true)

  const open = async <P extends Page>(page: P, args: Args[P], around: Around, reads: boolean): Promise<Draw> => {
    const placed = around.placed
    const layer = around.layer ?? null
    const glue = await module()
    return root => {
      const box = around.box ?? page_
      const mine: Held = { box, lane: around.lane ?? lanes.FIRST, placed, keys: { held: null } }
      const keeps = (e: Out): boolean => e.type === "Scroll" && e.to.type === "Keep"
      const painted = (input: In | null, patched: readonly SubPatch<Handle, Source>[]): void =>
        (input === null ? !patched.some(p => p.type === "Start") : input.type === "Stored" || input.type === "Refused" || input.type === "Unreached" || input.type === "Held" && input.reading.type !== "Loading") ? drew() : undefined
      return host.mount<In, Out, Handle, Source, Held>(
        {
          page,
          flags: () => (reads ? JSON.stringify([...rehearsal.offsetsOf(app.now().zone)]) : JSON.stringify({ ...args, context: context(placed), now: time.now() })),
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
          ...(reads ? {} : { surroundings: { input: (): In => ({ type: "Context", ...context(placed) }), hear: [f => app.hear(whoOf, f, same), f => http.heardClock(f)] } }),
          hid: x => (x.keys.held === null ? undefined : clearKeyTarget(x.keys.held)),
          // Its keys only where no page on screen holds them.
          showed: x => (x.keys.held !== null && keysFree() ? setKeyTarget(x.keys.held) : undefined),
          painted,
          news,
        },
        root,
      )
    }
  }
}
export default program
