// A page that is a Rust program (`app/pages`): its patches painted, and every effect of the runtime's sum
// (`app/pages/src/runtime.rs`) performed here, the same for each page. Nothing here knows a page.

import type { Act, ActName, Slot, Sub, Answer, Basis as CoreBasis, BriefingAt, CalendarAt, Context, ConversationFlags, ConversationsFlags, Opens, Core, DraftFlags, Effect, InboxFlags, Input, MailFlags, MessageAt, Navigate, NeedsYouFlags, Nothing, Secret, SecretaryFlags, SettingsFlags, ThreadAt, TodoFlags, TodosFlags, TypstFlags, UnknownAt, Keyed } from "../wire/generated/pages"
import type { Draw } from "../view/page"
import http from "../wire/http"
import d from "../wire/decoder"
import asked from "../app/asked"
import app from "../app/app"
import time from "../app/time"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import once from "../algebra/once"
import stream from "../algebra/stream"
import { toast } from "../view/toast"
import { UNDO_WINDOW_MS } from "../todo/undo"
import drain from "./drain"
import subscribed from "./subscribed"
import address from "../shell/address"
import { parseRoute } from "../shell/route"
import run from "../painter/run"
import scroll from "../painter/scroll"
import soon from "../painter/soon"
import blocks from "../app/blocks"
import signer from "../prodrome/signer"
import intentsync from "../prodrome/intentsync"
import type intents from "../prodrome/intents"
import type asks from "../prodrome/asks"
import type questions from "../prodrome/questions"
import vouch from "../prodrome/vouch"
import storesync from "../prodrome/storesync"
import chains, { resetReplica } from "../prodrome/sync"
import lanes from "../prodrome/lanes"
import { lifecycleEvent, loadCore } from "../prodrome/core"
import payload from "../wire/generated/payload"
import parts from "./parts"
import type { KeyTarget } from "../shell/keyboard"
import { clearKeyTarget, keysFree, setKeyTarget } from "../shell/keyboard"
import local from "./local"
import rehearsal from "./rehearsal"
import { measure } from "../app/perf"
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
    const work = rehearsal.start(worker, app.now().zone, time.now(), (zone, os) => void (offsets.has(zone) || offsets.set(zone, os)))
    return work.loading(async () => {
      const [glue, compiled] = await Promise.all([
        import("./views.js"),
        WebAssembly.compileStreaming(fetch(new URL("./views_bg.wasm", import.meta.url).href)),
      ])
      await Promise.all([glue.default({ module_or_path: compiled }), work.rehearse(compiled), work.offsets])
      performance.measure("views:load", { start: t0, end: performance.now() })
      return glue
    })
  }).get

  // The worker reads the offsets of the zone the device holds as the load starts (a zone's first read loads the
  // browser's zone data) and makes each function's first call, so V8 compiles it before a page's first input; where the
  // box names another zone, the first draw reads its offsets itself, measured as `page:offsets`.
  const offsets = new Map<string, readonly time.Offset[]>()
  const offsetsOf = (z: time.Zone): readonly time.Offset[] => {
    const known = offsets.get(z.name)
    if (known !== undefined) return known
    const t0 = performance.now()
    const made = time.offsets(z, ...rehearsal.span(time.now()))
    performance.measure("page:offsets", { start: t0, end: performance.now(), detail: { zone: z.name } })
    offsets.set(z.name, made)
    return made
  }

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
      offsets: [...offsetsOf(a.zone)],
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

  const name = d.obj({ chain: d.str, set: d.str, at: d.str })
  const decoded_ = <A>(r: lo.Settled<A>): A => {
    if (r.type === "Error") throw new Error(`a question a page asked does not read: ${r.e}`)
    return r.v
  }
  const basisOf = (b: CoreBasis): questions.Basis =>
    b.type === "Fold"
      ? { type: "Fold", reading: decoded_(name(b.reading)) }
      : { type: "Rows", at: b.at, functions: decoded_(d.rec(payload.SpecNode)(b.functions)) }
  const placed: d.Decoder<questions.Placed> = d.obj({
    todo: d.str,
    title: d.str,
    category: d.str,
    worth: d.sum<questions.Placed["worth"], "type">("type", { Value: { v: d.nullable(d.num) }, OnLoop: {}, Unlinked: {} }),
    specs: d.arr(payload.SpecNode),
  })
  const core = (q: Core, lane: lanes.Lane): Promise<text.Text<unknown>> => {
    switch (q.type) {
      case "Reading":
        return chains.ask({ type: "Reading", chain: q.chain, at: q.at }, lane)
      case "Thirty":
        return chains.ask({ type: "Thirty", chain: q.chain, id: q.id, ms: q.ms }, lane)
      case "Tree": {
        const basis = basisOf(q.basis)
        return chains.ask({ type: "Tree", basis, members: decoded_(d.arr(placed)(q.members)), by: q.by }, lane)
      }      case "Line":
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
  }
  export type Page = keyof Args
  type In = Input<unknown, unknown, unknown>
  type Out = Effect<unknown>

  // The scroll box is the document's, or one the page draws itself, found once drawn; `lane` is the shell's behind the page;
  // `layer` is where it draws what it marks as the window's (`painter.create`).
  export type Around = { readonly box?: () => Element; readonly lane?: lanes.Lane; readonly placed: Placed; readonly layer?: HTMLElement }
  const page_ = (): Element => document.scrollingElement ?? document.documentElement

  // Only the module is awaited: the page draws when the caller calls what this returns.
  export const mount = async <P extends Page>(page: P, args: Args[P], around: Around): Promise<Draw> => {
    const box = around.box ?? page_
    const lane = around.lane ?? lanes.FIRST
    const placed = around.placed
    const layer = around.layer ?? null
    const glue = await module()
    return root => {
      const field = (name: string): Element | null => {
        const at = `[data-field="${CSS.escape(name)}"]`
        return root.querySelector(at) ?? layer?.querySelector(at) ?? null
      }
      const timers = new Set<ReturnType<typeof setTimeout>>()
      // A move is told in a task of its own, once per burst, the wait measured as `page:heard`; a subscription let go
      // tells nothing more.
      const heard = (tell: () => void, listen: (f: () => void) => () => void): (() => void) => {
        let owed = false
        let gone = false
        const unheard = listen(() => {
          if (owed) return
          owed = true
          const start = performance.now()
          soon.run(() => ((owed = false), measure("page:heard", start), gone ? undefined : tell()))
        })
        return () => ((gone = true), unheard())
      }
      let life: drain.State = placed.shown() === "Hidden" ? drain.HIDDEN : drain.DRAWN
      // The keys the page holds, installed again when it is drawn again.
      let keys: KeyTarget | null = null
      // A source is turned into its listener here and nowhere else; the slot is the ask its inputs carry.
      const listen = (slot: Slot<unknown, unknown, unknown>, source: Sub, send: (i: In) => void): (() => void) => {
        const ask = slot.of
        switch (source.type) {
          case "Hold": {
            const q = held(source.path)
            const tell = (): void => {
              send({ type: "Held", ask, reading: q.now(), behind: q.behind() })
            }
            const unheard = heard(tell, f => q.hear(f))
            tell()
            return unheard
          }
          case "Watch": {
            const unwatch = local.watching(source.local, lane)
            const r = local.of(source.local.type, source.local, box())
            const tell = (): void => {
              send({ type: "Held", ask, reading: lo.map(r.now(), (body): Answer => ({ type: "Done", body: body.bytes })), behind: null })
            }
            const unhear = heard(tell, f => r.hear(f))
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
              within: root,
            }
            keys = target
            // A hidden page takes the keys when it is drawn again (`shown`).
            if (life.type === "Drawn") setKeyTarget(target)
            return () => ((keys = keys === target ? null : keys), clearKeyTarget(target))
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
      const listeners = subscribed.of<Slot<unknown, unknown, unknown>, Sub, In>(listen, life)
      // What waits for the page to be drawn, the last of each kind.
      const waiting = new Map<string, [Out, (i: In) => void]>()
      // Gone only after `Left`, which `destroy` steps once the program has started.
      const lived = (e: drain.Event): void => {
        life = drain.step(life, e)
        listeners.follow(life)
        if (life.type === "Gone") running.destroy()
      }
      const handle: run.Handler<In, Out> = (e, send) => {
        const verdict = drain.verdict(life, e.type)
        if (verdict === "Drops") return
        if (verdict === "Waits") {
          waiting.delete(e.type)
          return void waiting.set(e.type, [e, send])
        }
        const write = drain.writes(e.type)
        if (write) lived("Wrote")
        const answered = (name: unknown) => (a: Answer): void => {
          send({ type: "Answered", ask: name, answer: a })
          if (write) lived("Answered")
        }
        switch (e.type) {
          case "Keep":
            return local.keep(e.register, e.value)
          case "Sync":
            return void storesync.sync()
          case "Again":
            return held(e.path).again()
          case "AgainWindow":
            return local.againWindow(e.id, e.window)
          case "Rendered":
            return void blocks.store.join(e.pairs).catch(() => [])
          case "Get":
            return void settled(http.read(e.path)).then(answered(e.ask))
          case "Post":
            return void settled(http.acted(e.path, e.body)).then(answered(e.ask))
          case "NewKey":
            return void settled(signer.renew().then(() => text.printed(null))).then(answered(e.ask))
          case "Act": {
            const secret = secretOf(field, e.secret)
            if (secret === null) return answered(e.ask)(done({ type: "Already" }))
            // Told as answered, a taken answer reaches the page before the read-back; anything else waits for it.
            let told = false
            const heard = (a: intents.Answer): void => {
              if (e.told !== "Answered" || a.type !== "Taken") return
              told = true
              answered(e.ask)(done({ type: "Answered", answer: a, held: false }))
            }
            return void settled(ask(e.act).then(a => intentsync.ask(a, secret.value, heard)).then(text.printed)).then(a => (told ? undefined : answered(e.ask)(a)))
          }
          case "Endorse":
            return void settled(vouch.endorsement(e.actor, e.key).then(text.printed)).then(answered(e.ask))
          case "Timer": {
            const t = setTimeout(() => (timers.delete(t), answered(e.ask)(done(time.now()))), e.after)
            return void timers.add(t)
          }
          case "Focus": {
            const at = field(e.field)
            const busy = document.activeElement
            if (!(at instanceof HTMLElement)) return
            if (busy !== at && (busy instanceof HTMLInputElement || busy instanceof HTMLTextAreaElement)) return
            at.focus()
            // A field takes the caret at the end of its words; anything else is brought into sight.
            if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) return at.setSelectionRange(at.value.length, at.value.length)
            return at.scrollIntoView({ block: "nearest" })
          }
          case "Scroll":
            return e.to.type === "Keep" ? undefined : scroll.move(box(), root, e.to)
          case "Copy":
            return void navigator.clipboard.writeText(e.text).then(() => toast("Copied", undefined, root), (x: unknown) => toast(lo.reason(x), undefined, root))
          case "Go":
            return placed.request({ type: "Push", url: e.href })
          case "Leave":
            return address.leave(e.href)
          case "Replace":
            return placed.request({ type: "Replace", url: e.href })
          case "Back":
            return address.back(parseRoute(e.fallback))
          case "Toast":
            return void toast(e.words, undefined, root)
          case "Offer":
            lived("Offered")
            setTimeout(() => lived("Expired"), UNDO_WINDOW_MS)
            return void toast(e.words, { label: e.label, onClick: () => answered(e.ask)(done(null)) }, root)
          case "Core":
            return void settled(core(e.question, lane)).then(answered(e.ask))
          case "Reset":
            return void resetReplica(new Set(e.losses))
          case "Release":
            return placed.release()
          case "Mark":
            return void requestAnimationFrame(() => (performance.clearMarks(e.name), performance.mark(e.name)))
        }
      }
      // The painter draws into an empty root; the page before left its own.
      root.replaceChildren()
      // Its parts, in ms: the flags printed, the class made (the flags read and the first view drawn), and the first step
      // painted with its effects handed out.
      const t0 = performance.now()
      const flags = JSON.stringify({ ...args, context: context(placed), now: time.now() })
      const t1 = performance.now()
      const program = new glue[page](flags)
      const t2 = performance.now()
      const keeps = (e: Out): boolean => e.type === "Scroll" && e.to.type === "Keep"
      const painted = (input: In | null, patched: readonly run.Patched[]): void =>
        (input === null ? !patched.some(p => p.type === "Start") : input.type === "Held" && input.reading.type !== "Loading") ? drew() : undefined
      const running = run.start<In, Out>(root, program, parts.draw, blocks.held, handle, listeners.apply, keeps, parts.gone, box, parts.refresh, layer, () => life.type === "Drawn", painted)
      const t3 = performance.now()
      measure("page:draw", t0, { page, read: "Program", flags: Math.round(t1 - t0), made: Math.round(t2 - t1), first: Math.round(t3 - t2) })
      // Each program hears a change of its context in a task of its own, so the tiles a tab keeps never step together.
      const told = (): void => running.send({ type: "Context", ...context(placed) })
      const unheard = heard(told, f => app.hear(whoOf, f, same))
      const unclocked = heard(told, f => http.heardClock(f))
      const shown = (): void => {
        const now = placed.shown()
        if (now === "Hidden" && life.type === "Drawn") {
          lived("Hid")
          if (keys !== null) clearKeyTarget(keys)
        } else if (now === "Drawn" && life.type === "Hidden") {
          lived("Showed")
          // Its keys only where no page on screen holds them.
          if (keys !== null && keysFree()) setKeyTarget(keys)
          const due = [...waiting.values()]
          waiting.clear()
          due.forEach(([e, send]) => handle(e, send))
        }
      }
      const unplaced = heard(told, f => placed.hear(() => (shown(), f())))
      return {
        destroy: () => {
          unheard()
          unplaced()
          unclocked()
          timers.forEach(t => clearTimeout(t))
          waiting.clear()
          lived("Left")
        },
      }
    }
  }
}
export default program
