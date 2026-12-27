// What this device tells the box about the answers it holds and could not finish, on a route no store's fate touches.

import type { DeviceReport, Holding, PhoneApp, UnmadeEntry } from "../wire/generated/wire"
import type clock from "../algebra/clock"
import http from "../wire/http"
import source from "../algebra/source"
import payload from "../wire/generated/payload"

export namespace report {
  // The journal's two readings, as the report asks them: how many decisions stand in each place, and the oldest that
  // could not be made. A decision's fields are none of the report's: `of` copies the named ones and no other.
  type Decisions = {
    readonly counts: () => Promise<Holding>
    readonly unmade: () => Promise<readonly UnmadeEntry[]>
    readonly changed: (f: () => void) => void
  }

  // What the page last said of the phone app around it: its value, and each change of it.
  type Phone = {
    readonly state: () => PhoneApp
    readonly subscribe: (f: () => void) => unknown
    readonly dispatch: (app: PhoneApp) => void
  }

  export const phone = (): Phone => source.create<PhoneApp, PhoneApp>({ type: "Unheard" }, (_, next) => next)

  type Effects = {
    readonly phone: Phone
    readonly decisions: Decisions
    readonly build: () => Promise<DeviceReport["build"]>
    readonly post: (r: DeviceReport) => Promise<unknown>
    readonly timers: clock.Timers
  }

  const QUIET_MS = 2000
  const EVERY_MS = 15 * 60_000
  const MOST_UNMADE = 8
  const MOST_ERROR = 300

  export const ZEROS: Holding = { kept: 0, unmade: 0, spelled: 0, signed: 0, sent: 0, awaiting_trust: 0 }

  const holds = (h: Holding): boolean => Object.values(h).some(n => n > 0)

  export const naive = (ms: number): string => new Date(ms).toISOString().slice(0, 23)

  export const of = (
    build: DeviceReport["build"],
    at: number,
    h: Holding,
    unmade: readonly UnmadeEntry[],
    app: PhoneApp,
  ): DeviceReport => ({
    app,
    build: { version: build.version, build: build.build },
    at: naive(at),
    holding: {
      kept: h.kept,
      unmade: h.unmade,
      spelled: h.spelled,
      signed: h.signed,
      sent: h.sent,
      awaiting_trust: h.awaiting_trust,
    },
    unmade: unmade.slice(0, MOST_UNMADE).map(u => ({
      class: u.class,
      store: u.store,
      since: u.since,
      tries: u.tries,
      error: [...u.error].slice(0, MOST_ERROR).join(""),
    })),
  })

  // Sent on load, two seconds after the counts or the phone app's word last changed, and every fifteen minutes while any
  // count is not zero or the last report found the box unreachable, so the report of zeros that follows the last non-zero
  // one is never lost. One report at a time, so the box hears them in the order they were made.
  export const start = (fx: Effects): void => {
    let quiet: number | null = null
    let beat: number | null = null
    const later = (ms: number): number => fx.timers.set(() => void send().catch(() => {}), ms)
    let sending: Promise<void> = Promise.resolve()
    const send = (): Promise<void> => (sending = sending.then(once, once))
    // The word the box took or may yet take: the app telling it again sends nothing.
    let posted: string | null = null
    // The counts moved since the last report read them.
    let owed = false
    const once = async (): Promise<void> => {
      owed = false
      const [build, counts, unmade] = await Promise.all([fx.build(), fx.decisions.counts(), fx.decisions.unmade()])
      const app = fx.phone.state()
      posted = JSON.stringify(app)
      const reached = await fx.post(of(build, fx.timers.now(), counts, unmade, app)).then(
        () => true,
        (e: unknown) => {
          posted = null
          return !http.unanswered(e)
        },
      )
      if (beat !== null) fx.timers.clear(beat)
      beat = holds(counts) || !reached ? later(EVERY_MS) : null
    }
    const soon = (): void => {
      if (quiet !== null) fx.timers.clear(quiet)
      // A word the app told while a report was being made may be in that report already.
      quiet = fx.timers.set(() => {
        if (owed || JSON.stringify(fx.phone.state()) !== posted) void send().catch(() => {})
      }, QUIET_MS)
    }
    fx.decisions.changed(() => {
      owed = true
      soon()
    })
    fx.phone.subscribe(() => {
      if (JSON.stringify(fx.phone.state()) !== posted) soon()
    })
    void send().catch(() => {})
  }

  const post = (r: DeviceReport): Promise<unknown> => http.acted("/api/devices/report", r, 10_000)

  const about = (): Promise<DeviceReport["build"]> =>
    http.get("/api/about", payload.AboutPayload).then(a => ({ version: a.version, build: a.build }))

  // The worker has no window: its own timers.
  export const live = (decisions: Decisions, phone: Phone): Effects => ({
    phone,
    decisions,
    build: about,
    post,
    timers: { now: () => Date.now(), set: (k, ms) => Number(setTimeout(k, ms)), clear: h => clearTimeout(h) },
  })
}
export default report
