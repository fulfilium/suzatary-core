// One store whose replica the core holds, as the core's worker hosts it: the core's pull machine (`replica::pull`)
// decides, and this reports each event and performs each effect, in the order given, on one lane. Each move is kept as
// the frame the core printed in the device's log (`replicalog`); the inbox, the topic stores, the chains and the lines
// are its instances.
//
// ONE OWNER: every step that reads the core or the log and then writes either runs alone, in the order asked
// (`exclusive`). A pull's ask holds no turn: its answer is a new turn. The store's own work around a landing does hold
// it, requests to the box among it (the lines' purge fetches the content it husks), so nothing reads or writes the
// store until that work is done. A move this tab makes of its own writes is kept on the device before the core holds it
// (`kept`), so a write the device could not keep is no write at all.

import type heads from "./heads"
import phases from "./phases"
import { measure } from "../prosopon/measure"
import replicalog from "./replicalog"
import once from "../algebra/once"
import idb from "../app/idb"
import d from "../wire/decoder"
import lo from "../algebra/lo"

// A replica whose pull the core's machine decides (`replica::pull`): an event in, its effects out.
export interface Pulls {
  // The effects (JSON) for the event `kind` with its argument `arg`, the box's answer to an ask in `text`, heard at `at`
  // (`pulls.rs`).
  pull: (kind: string, arg: string, text: string, at: number) => string
  // The frame the last step's effect names by `delta`, read before the next step.
  frame: (index: number) => Uint8Array
  wanted: () => boolean
  ever_whole: () => boolean
  // Whether the landed row has heard the box.
  heard: () => boolean
  apply: (frame: Uint8Array) => string
  load: (bytes: Uint8Array | undefined, frames: Uint8Array) => string
  snapshot: () => Uint8Array
}

// A move the core made: its frame for the device's log, and what it moved for a reader.
export interface Stepped {
  readonly delta: Uint8Array
  readonly moved: string
  free: () => void
}

export namespace replicasync {
  // A pull's progress, by the bytes its pieces say.
  export type Pulled = { readonly type: "Piece"; readonly size: number; readonly weight: number } | { readonly type: "Pulled" }

  // What differs between stores: the log's name (a store's, or a chain's as `chain/<name>`), the core's handle, where a
  // piece is asked, and the store's own work at a landing and in a compaction.
  export type Spec = {
    readonly name: string
    readonly held: Pulls
    // The box's answer from `since`, as its text.
    readonly ask: (since: string) => Promise<string>
    readonly form: (bytes: Uint8Array) => replicalog.Form
    readonly holds: replicalog.Holds
    // Where its log is kept.
    readonly device: replicalog.Device
    readonly own?: Own
    // Epoch milliseconds: when an answer was heard.
    readonly now: () => number
  }

  // A store's own work: before each landing (`settle`), after a pull's last landing (`landed`), once the log is read,
  // after the first whole pull since the store started over, and what a compaction deletes beside the frames.
  export type Own = {
    // `settle` and `landed` run in the pull's turn, which each holds until it is done: what they write goes through
    // `turn`. One that throws cuts the pull, which is asked again after a wait.
    readonly settle: (turn: Turn) => Promise<void>
    readonly landed: (turn: Turn) => Promise<void>
    readonly restored: () => Promise<void>
    readonly firstWhole: () => void
    readonly replaced: () => void
    readonly husked: () => readonly string[]
    readonly swept: (beside: IDBObjectStore) => Promise<readonly string[]>
  }

  // The store's writes inside a turn its caller holds.
  export type Turn = {
    readonly stepped: (step: Stepped) => Promise<void>
    readonly compact: () => Promise<void>
  }

  // What the store says of its copy on this device, for the application to word. `Unread`: its log does not read (null:
  // it reads again); `Aside`: what of it is kept aside unread (null: nothing is); `Row`: why a reading of it may leave
  // something out, by the part of the host that saw it (null: nothing now); `Epoch`: the box answered from a later epoch,
  // or an earlier one; `Open`: the box's copy is not closed under its parents.
  export type Told =
    | { readonly type: "Unread"; readonly why: string | null }
    | { readonly type: "Aside"; readonly what: string | null }
    | { readonly type: "Row"; readonly row: Row; readonly why: string | null }
    | { readonly type: "Epoch"; readonly wentBack: boolean }
    | { readonly type: "Open" }
  export type Row = "pull" | "host" | "keep" | "refused" | "work" | "dropped"

  // Who hears the store: what it says of its copy, a pull's progress, what a move moved as the core said it, a later
  // epoch, after which what waited on the store waits again, and an answer of the box this build cannot read.
  export type Effects = {
    readonly told: (t: Told) => void
    readonly bars: (e: Pulled) => void
    readonly moved: (said: string) => void
    readonly replaced: () => void
    readonly unread: (why: string) => void
  }

  export type Store = {
    readonly want: () => Promise<boolean>
    readonly wanted: () => boolean
    readonly heard: (box: heads.Heads) => void
    readonly reset: () => Promise<readonly string[]>
    readonly sync: { readonly restored: once.T<void>; readonly landed: () => boolean; readonly whole: () => Promise<void> }
  }

  export type T = Store & {
    // `f` alone among this store's steps, in the order asked; `read`, `kept` and `stepped` are called only inside it.
    readonly exclusive: <R>(f: () => Promise<R>) => Promise<R>
    // A reset whose `first` step, run in the reset's turn once the log is read, may write (`kept`) or stop it with why.
    readonly resetAfter: (first: () => Promise<readonly string[]>) => Promise<readonly string[]>
    // What another tab of the device kept since this one last read the log, taken, in its turn.
    readonly caughtUp: () => Promise<void>
    // The same, inside a turn the caller holds.
    readonly read: () => Promise<void>
    // A move of this tab's own writes the core planned: kept on the device, then taken by the core. Throws, the core
    // unmoved, where the device did not keep it.
    readonly kept: (frame: Uint8Array) => Promise<void>
    // A move the core made, the box's answer to a write: heard, and its frame kept; throws where it was not kept.
    readonly stepped: (step: Stepped) => Promise<void>
    // Whether the device keeps an earlier build's copy of the store aside.
    readonly earlier: () => Promise<boolean>
    // That copy as the earlier build's core reads it, none where there is none; a copy that cannot be read rejects.
    readonly earlierCopy: () => Promise<replicalog.Earlier | null>
    // That copy let go.
    readonly dropEarlier: () => Promise<void>
    // The page is shown or hidden; a page hidden may be closed, so the log is compacted now, settling once it is.
    readonly shown: (on: boolean) => Promise<void>
    // The store's own work asks for a compaction.
    readonly compact: () => Promise<void>
    // Whether a pull has ended whole since the store last started over.
    readonly everWhole: () => boolean
    // A frame of a move the core already took, kept outside the store's turn; one not kept is said.
    readonly keep: (frame: Uint8Array) => Promise<void>
    // Whether, in `s`, the log's store in a transaction of the caller's, another tab wrote what this tab has not taken.
    readonly behind: (s: IDBObjectStore) => Promise<boolean>
    // The store's writes, for a caller inside `exclusive`.
    readonly turn: Turn
  }

  // The machine's effects (`pulls.rs`), `delta` naming a frame of the step's `Effects`.
  type Said =
    | { readonly type: "Epoch"; readonly wentBack: boolean }
    | { readonly type: "Keep"; readonly why: string | null }
    | { readonly type: "Open" }
    | { readonly type: "Refused"; readonly why: string | null }
    | { readonly type: "Reset"; readonly why: string | null }
    | { readonly type: "Work"; readonly why: string | null }
  type Timer = "Again" | "Quiet"
  type Effect =
    | { readonly type: "CatchUp" }
    | { readonly type: "Ask"; readonly since: string }
    | { readonly type: "Keep"; readonly delta: number; readonly moved: string }
    | { readonly type: "Piece"; readonly delta: number }
    | { readonly type: "Moved"; readonly moved: string }
    | { readonly type: "ResetLog" }
    | { readonly type: "Unread"; readonly why: string }
    | { readonly type: "Say"; readonly said: Said }
    | { readonly type: "Bar"; readonly bar: Pulled }
    | { readonly type: "Began" }
    | { readonly type: "Settle"; readonly work: "Before" | "After" }
    | { readonly type: "Landed"; readonly last: boolean }
    | { readonly type: "Replaced" }
    | { readonly type: "Ended"; readonly ended: "Whole" | "Cut" | "Refused"; readonly first: boolean }
    | { readonly type: "Compact" }
    | { readonly type: "Wait"; readonly timer: Timer; readonly ms: number; readonly arming: number }
    | { readonly type: "Clear"; readonly timer: Timer }
  const TIMER = d.oneOf<Timer>({ Again: null, Quiet: null })
  const MOVE = { delta: d.num, moved: d.str }
  // The event that says an effect failed, as the core names it (`Failure`), its why the host's.
  type Failing = { readonly kind: string; readonly arg: string }
  // Each effect beside its failure event, read apart: an effect this shell cannot read is reported failed by it.
  const Printed = d.json(d.arr(d.obj<{ f: unknown; failed: Failing | null }>({ f: d.unknown, failed: d.nullable(d.obj<Failing>({ kind: d.str, arg: d.str })) })))
  const EffectOf = d.sum<Effect, "type">("type", {
        CatchUp: {},
        Ask: { since: d.str },
        Keep: MOVE,
        Piece: { delta: d.num },
        Moved: { moved: d.str },
        ResetLog: {},
        Unread: { why: d.str },
        Say: {
          said: d.sum<Said, "type">("type", {
            Epoch: { wentBack: d.bool },
            Keep: { why: d.nullable(d.str) },
            Open: {},
            Refused: { why: d.nullable(d.str) },
            Reset: { why: d.nullable(d.str) },
            Work: { why: d.nullable(d.str) },
          }),
        },
        Bar: { bar: d.sum<Pulled, "type">("type", { Piece: { size: d.num, weight: d.num }, Pulled: {} }) },
        Began: {},
        Settle: { work: d.oneOf({ Before: null, After: null }) },
        Landed: { last: d.bool },
        Replaced: {},
        Ended: { ended: d.oneOf({ Whole: null, Cut: null, Refused: null }), first: d.bool },
        Compact: {},
        Wait: { timer: TIMER, ms: d.num, arming: d.num },
        Clear: { timer: TIMER },
      })

  // The events the machine hears, as `pulls.rs` reads them: a kind and its one argument.
  type Took = "Nothing" | "Frames"
  type Event =
    | { readonly type: "Restored" | "CaughtUp"; readonly arg: Took }
    | { readonly type: "WasOpen" | "Want" | "Wake" | "Hidden" | "Compact" | "Reset" }
    | { readonly type: "Settled"; readonly arg: "Done" | "Failed" }
    | { readonly type: "Heard"; readonly arg: string }
    | { readonly type: "Answered" | "Failed"; readonly arg: string }
    | { readonly type: "Appended"; readonly arg: "Kept" | "BeganAgain" | "NotKept" }
    // The arming in the text: one cleared after it fired moves nothing.
    | { readonly type: "Due"; readonly arg: Timer }
    | { readonly type: "Compacted"; readonly arg: "Done" | "Behind" | "Failed" }
    | { readonly type: "ResetLogged"; readonly arg: "Done" | "Behind" | "Failed" }

  // How a landing settled: it landed, or a later epoch replaced it before it did.
  type Settled = "Landed" | "Replaced"
  type Landing = { readonly once: Promise<Settled>; readonly done: (how: Settled) => void }
  const awaited = (): Landing => {
    let done = (_how: Settled): void => {}
    const once = new Promise<Settled>(resolve => (done = resolve))
    return { once, done }
  }

  // The event as the core reads it: a kind and its one argument.
  const named = (e: Event): Failing => ({ kind: e.type, arg: "arg" in e ? e.arg : "" })

  // A store with no work of its own around a landing.
  export const NO_OWN: Own = {
    settle: () => Promise.resolve(),
    landed: () => Promise.resolve(),
    restored: () => Promise.resolve(),
    firstWhole: () => {},
    replaced: () => {},
    husked: () => [],
    swept: () => Promise.resolve([]),
  }

  export const of = (spec: Spec, fx: Effects): T => {
    const { name, held } = spec
    const own = spec.own ?? NO_OWN
    // Its objects carry their literals, so it holds no print and husks none.
    const log = replicalog.of(name, spec.device, spec.holds)
    const told = (why: string | null): void => fx.told({ type: "Unread", why })
    const asideTold = (what: string | null): void => fx.told({ type: "Aside", what })
    const row = (r: Row, why: string | null): void => fx.told({ type: "Row", row: r, why })

    // Each step after the last asked, alone.
    let turn: Promise<unknown> = Promise.resolve()
    const exclusive = <R>(f: () => Promise<R>): Promise<R> => {
      const run = turn.then(f, f)
      turn = run.catch(() => {})
      return run
    }

    const reader: replicalog.Reader = {
      load: (snapshot, frames) => fx.moved(held.load(snapshot, frames)),
      apply: bytes => fx.moved(held.apply(bytes)),
      form: spec.form,
    }

    // What waits on a pull: the next pull to begin (`pending`), and the one that runs (`current`).
    type Waiter = (whole: boolean) => void
    let pending: Waiter[] = []
    let current: Waiter[] = []
    let landing = awaited()
    const timers: { [T in Timer]: ReturnType<typeof setTimeout> | undefined } = { Again: undefined, Quiet: undefined }
    // A reset's failure, said by the reset that asked for it.
    let resetFailed: readonly string[] = []

    // The machine's answer to `e`, in the store's turn: each effect performed in order, and an event an effect causes
    // stepped after the effects of the step that caused it, so no effect a step decided is performed over a state a
    // later event made. Every way a performed effect ends is an event: one that throws, or that this shell cannot read,
    // is reported by the failure event the core printed beside it, so nothing leaves the machine waiting on an event
    // that never comes. A step the machine refuses moved nothing, and is said; once it moved, nothing it answers throws
    // (a frame that did not print is a keep that failed, heard in the same call).
    type Heard = { readonly e: Failing; readonly text: string; readonly at: number }
    const queued: Heard[] = []
    let draining = false
    const report = (e: Event, text = "", at = 0): Promise<void> => reported(named(e), text, at)
    const reported = async (e: Failing, text: string, at: number): Promise<void> => {
      queued.push({ e, text, at })
      if (draining) return
      draining = true
      try {
        for (let next = queued.shift(); next !== undefined; next = queued.shift()) await step(next.e, next.text, next.at)
      } finally {
        draining = false
      }
    }
    const step = async (e: Failing, text: string, at: number): Promise<void> => {
      let printed: readonly { readonly f: unknown; readonly failed: Failing | null }[]
      try {
        const verifying = performance.now()
        const read = Printed(held.pull(e.kind, e.arg, text, at))
        if (e.kind === "Answered") measure(`${name}:verify`, verifying)
        if (read.type === "Error") throw new Error(`its effects did not read (${read.e})`)
        printed = read.v
      } catch (x: unknown) {
        return row("pull", `this tab's pull of it heard what it could not take (${e.kind}: ${lo.reason(x)})`)
      }
      for (const { f, failed } of printed) {
        try {
          const read = EffectOf(f)
          if (read.type === "Error") throw new Error(`an effect did not read (${read.e})`)
          const effect = read.v
          await perform(effect, effect.type === "Keep" || effect.type === "Piece" ? held.frame(effect.delta) : null)
        } catch (x: unknown) {
          const why = lo.reason(x)
          if (failed === null) row("host", `a step of its pull failed on this device (${why})`)
          else await reported(failed, why, 0)
        }
      }
    }
    // A turn of its own: what an answer, a timer or another tab says.
    const later = (e: Event, text = "", at = 0): void => void exclusive(() => report(e, text, at))

    // A frame kept on the device, and how, as the machine hears it.
    type Kept = { readonly how: "Kept" | "BeganAgain" | "NotKept"; readonly why: string }
    const appended = async (bytes: Uint8Array): Promise<Kept> => {
      if (!idb.available()) return { how: "Kept", why: "" }
      const done = await log.append(bytes)
      return done.type === "Error" ? { how: "NotKept", why: done.e } : { how: done.v === "BeganAgain" ? "BeganAgain" : "Kept", why: "" }
    }
    // In the store's turn. The machine hears how where it was not simply kept, or where the frame is this tab's own
    // (`own`), which the machine did not ask for.
    const append = async (bytes: Uint8Array, own: boolean): Promise<Kept> => {
      const kept = await appended(bytes)
      if (own || kept.how !== "Kept") await report({ type: "Appended", arg: kept.how }, kept.why)
      return kept
    }

    const catchUp = async (): Promise<void> => {
      if (!idb.available()) return report({ type: "CaughtUp", arg: "Nothing" })
      const kept = await log.since()
      if (kept.type === "Error") {
        told(kept.e)
        return report({ type: "CaughtUp", arg: "Nothing" })
      }
      const took = await log.take(kept.v, reader)
      if (took.type === "Error") told(took.e)
      else if (took.v.unread !== null) asideTold(took.v.unread)
      return report({ type: "CaughtUp", arg: took.type === "Val" && took.v.taken ? "Frames" : "Nothing" })
    }

    const compacting = (folded: readonly replicalog.Part[]): ReturnType<replicalog.T["compact"]> =>
      log.compact(frames => frames.forEach(f => fx.moved(held.apply(f.bytes))), () => held.snapshot(), own.husked, own.swept, folded)

    const compactNow = async (): Promise<void> => {
      if (!idb.available()) return report({ type: "Compacted", arg: "Done" })
      const done = await compacting([])
      if (done.type === "Val" && done.v === "Done") phases.mark(`${name} snapshot written`)
      return report({ type: "Compacted", arg: done.type === "Error" ? "Failed" : done.v })
    }

    const resetLog = async (): Promise<void> => {
      if (!idb.available()) return report({ type: "ResetLogged", arg: "Done" })
      const done = await log.reset(() => held.snapshot())
      return done.type === "Error" ? report({ type: "ResetLogged", arg: "Failed" }, done.e) : report({ type: "ResetLogged", arg: done.v })
    }

    // The store's writes in a turn its caller holds.
    const turnOf: Turn = {
      stepped: async step => {
        const [delta, said] = [step.delta, step.moved]
        step.free()
        fx.moved(said)
        await keptOwn(delta)
      },
      compact: () => report({ type: "Compact" }),
    }

    const ask = (since: string): void => {
      phases.mark(`${name} asked`)
      const asking = performance.now()
      spec.ask(since).then(
        text => (measure(`${name}:pull`, asking), later({ type: "Answered", arg: since }, text, spec.now())),
        () => later({ type: "Failed", arg: since }),
      )
    }

    // The fact that the box's copy is open, kept on the device: a throw is the step's failure.
    const keepOpen = async (): Promise<void> => {
      if (!idb.available()) return
      const kept = await log.holdOpen()
      if (kept.type === "Error") throw new Error(`this device did not keep that the box's copy of ${name} is not closed (${kept.e})`)
    }

    const say = (s: Said): void | Promise<void> => {
      switch (s.type) {
        case "Epoch":
          return fx.told({ type: "Epoch", wentBack: s.wentBack })
        case "Keep":
          return row("keep", s.why === null ? null : `a move of it was not kept on this device (${s.why}); the next load takes it again from the box`)
        case "Open":
          fx.told({ type: "Open" })
          return keepOpen()
        case "Refused":
          return row("refused", s.why === null ? null : `the box's answer for it does not read on this device (${s.why}); it is asked again once the box moves, or the copy is reset`)
        case "Work":
          return row("work", s.why === null ? null : `its own work around a landing failed on this device (${s.why}); the pull is asked again after a wait`)
        case "Reset":
          if (s.why === null) {
            told(null)
            asideTold(null)
            resetFailed = []
          } else resetFailed = [`the reset was not kept: ${s.why}`]
          return
      }
    }

    const perform = async (f: Effect, frame: Uint8Array | null): Promise<void> => {
      switch (f.type) {
        case "CatchUp":
          return catchUp()
        case "Ask":
          return ask(f.since)
        case "Keep":
          fx.moved(f.moved)
          if (frame !== null) await append(frame, false)
          return
        case "Piece":
          if (frame !== null) await append(frame, false)
          return
        case "Moved":
          return fx.moved(f.moved)
        case "ResetLog":
          return resetLog()
        case "Unread":
          return fx.unread(f.why)
        case "Say":
          return say(f.said)
        case "Bar":
          return fx.bars(f.bar)
        case "Began":
          current = [...current, ...pending]
          pending = []
          return
        case "Settle":
          // In this turn: no other step reads or writes the store until the work is done.
          await (f.work === "Before" ? own.settle(turnOf) : own.landed(turnOf))
          return report({ type: "Settled", arg: "Done" })
        case "Landed":
          return landing.done("Landed")
        case "Replaced": {
          const was = landing
          landing = awaited()
          was.done("Replaced")
          own.replaced()
          fx.replaced()
          return
        }
        case "Ended": {
          const ended = current
          current = []
          if (f.ended === "Whole" && f.first) own.firstWhole()
          const whole = f.ended === "Whole"
          return ended.forEach(w => w(whole))
        }
        case "Compact":
          return compactNow()
        case "Wait":
          clearTimeout(timers[f.timer])
          timers[f.timer] = setTimeout(() => later({ type: "Due", arg: f.timer }, String(f.arming)), f.ms)
          return
        case "Clear":
          clearTimeout(timers[f.timer])
          timers[f.timer] = undefined
          return
      }
    }

    // What earlier loads set aside as unread, read again: what reads is folded into the core and kept by a compaction, and
    // a part of an earlier form is dropped and said. Whether anything was taken into the core.
    const rereadAside = async (): Promise<boolean> => {
      const again = await log.reread(reader)
      if (again.type === "Error") {
        row("keep", `parts of it set aside by an earlier load were not read again on this device (${again.e}); the next load tries again`)
        return false
      }
      if (again.v.dropped > 0) row("dropped", `${again.v.dropped} of its parts set aside by an earlier load are of a form no build reads, and are dropped`)
      if (again.v.folded.length === 0) return false
      const kept = await compacting(again.v.folded)
      if (kept.type === "Error") row("keep", `parts of it set aside by an earlier load were read again but not kept on this device (${kept.e}); the next load reads them again`)
      return true
    }

    // One read of the device's log per page: the core loaded from it, before anything reads the store.
    const restored = once.of(async (): Promise<void> => {
      const restoring = performance.now()
      await exclusive(async (): Promise<void> => {
        phases.mark(`${name} restore`)
        let took: Took = "Nothing"
        if (idb.available()) {
          const open = await log.heldOpen()
          if (open.type === "Val" && open.v) await report({ type: "WasOpen" })
          const kept = await log.read()
          phases.mark(`${name} restore read`)
          let named = false
          if (kept.type === "Error") told(kept.e)
          else {
            const read = await log.take(kept.v, reader)
            phases.mark(`${name} restore taken`)
            if (read.type === "Error") told(read.e)
            else {
              const again = await rereadAside()
              if (read.v.taken || again) took = "Frames"
              if (read.v.unread !== null) {
                asideTold(read.v.unread)
                named = true
              }
            }
          }
          const aside = await log.aside()
          if (aside.type === "Val") {
            // A copy this device has no write in is not kept for an earlier build: the box gives it again.
            if (aside.v.earlier && spec.holds === "BoxAlone") {
              const gone = await log.dropEarlier()
              if (gone.type === "Error") row("keep", `an earlier build's copy of it was not let go on this device (${gone.e}); the next load tries again`)
            }
            // What an earlier load set aside, where this one set nothing aside of its own to name.
            if (!named && aside.v.unread) asideTold("parts of it, from an earlier load")
          }
        }
        await report({ type: "Restored", arg: took })
      })
      await own.restored()
      phases.mark(`${name} restored`)
      measure(`${name}:restore`, restoring)
      // Another tab's append is read in this tab's turn.
      log.heard(() => later({ type: "Wake" }))
    })

    const waiting = (): Promise<boolean> => new Promise<boolean>(done => (pending = [...pending, done]))
    const want = async (): Promise<boolean> => {
      await restored.get()
      const ended = waiting()
      await exclusive(() => report({ type: "Want" }))
      return ended
    }

    // The log read, then `first` in the same turn (what it answers stops the reset), then the store started over in the
    // core and kept in one transaction (`replicalog.reset`); the pull that follows is what the reset waits on.
    const reset = async (first: () => Promise<readonly string[]>): Promise<readonly string[]> => {
      await restored.get()
      const ended = waiting()
      const stopped = await exclusive(async (): Promise<readonly string[] | null> => {
        await catchUp()
        const no = await first()
        if (no.length > 0) return no
        await report({ type: "Reset" })
        return null
      })
      // A reset stopped begins no pull: its wait is the next pull's.
      if (stopped !== null) return stopped
      await ended
      return resetFailed
    }

    // A replaced landing is waited on again through the one that replaced it; a landed one ends the wait, even empty.
    const whole = (): Promise<void> => (held.heard() ? Promise.resolve() : landing.once.then(how => (how === "Landed" ? undefined : whole())))

    const keptOwn = async (frame: Uint8Array): Promise<void> => {
      const kept = await append(frame, true)
      if (kept.how === "NotKept") throw new Error(`this device did not keep a move of ${name} (${kept.why})`)
    }

    return {
      want,
      wanted: () => held.wanted(),
      earlier: () => restored.get().then(() => log.aside().then(a => a.type === "Val" && a.v.earlier)),
      earlierCopy: () =>
        restored
          .get()
          .then(() => log.earlier())
          .then(copy => (copy.type === "Val" ? copy.v : Promise.reject(new Error(`the earlier copy of ${name} does not read (${copy.e})`)))),
      dropEarlier: () =>
        restored
          .get()
          .then(() => log.dropEarlier())
          .then(dropped => (dropped.type === "Val" ? undefined : Promise.reject(new Error(`the earlier copy of ${name} was not let go (${dropped.e})`)))),
      heard: box => later({ type: "Heard", arg: JSON.stringify(box) }),
      reset: () => reset(async () => []),
      resetAfter: reset,
      sync: { restored, landed: () => held.heard(), whole },
      exclusive: f => restored.get().then(() => exclusive(f)),
      caughtUp: () => restored.get().then(() => exclusive(catchUp)),
      read: catchUp,
      kept: async frame => {
        await keptOwn(frame)
        fx.moved(held.apply(frame))
      },
      stepped: turnOf.stepped,
      shown: on => (on ? Promise.resolve() : restored.get().then(() => exclusive(() => report({ type: "Hidden" })))),
      compact: () => restored.get().then(() => exclusive(() => report({ type: "Compact" }))),
      everWhole: () => held.ever_whole(),
      keep: async frame => {
        const kept = await appended(frame)
        later({ type: "Appended", arg: kept.how }, kept.why)
      },
      behind: s => log.behind(s),
      turn: turnOf,
    }
  }
}
export default replicasync
