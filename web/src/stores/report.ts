// What this device tells the box about the answers it holds and could not finish, on a route no store's fate touches.

import type { DeviceReport, Holding, UnmadeEntry } from "../wire/generated/wire"
import type clock from "../algebra/clock"
import http from "../wire/http"
import payload from "../wire/generated/payload"

export namespace report {
  // The journal's two readings, as the report asks them: how many decisions stand in each place, and the oldest that
  // could not be made. A decision's fields are none of the report's: `of` copies the named ones and no other.
  export type Decisions = {
    readonly counts: () => Promise<Holding>
    readonly unmade: () => Promise<readonly UnmadeEntry[]>
    readonly changed: (f: () => void) => void
  }

  export type Effects = {
    readonly decisions: Decisions
    readonly build: () => Promise<DeviceReport["build"]>
    readonly post: (r: DeviceReport) => Promise<unknown>
    readonly timers: clock.Timers
  }

  export const QUIET_MS = 2000
  export const EVERY_MS = 15 * 60_000
  export const MOST_UNMADE = 8
  export const MOST_ERROR = 300

  export const ZEROS: Holding = { kept: 0, unmade: 0, spelled: 0, signed: 0, sent: 0, awaiting_trust: 0 }

  // No journal yet: nothing is held, and nothing changes.
  export const noDecisions: Decisions = { counts: () => Promise.resolve(ZEROS), unmade: () => Promise.resolve([]), changed: () => {} }

  export const holds = (h: Holding): boolean => Object.values(h).some(n => n > 0)

  export const naive = (ms: number): string => new Date(ms).toISOString().slice(0, 23)

  export const of = (build: DeviceReport["build"], at: number, h: Holding, unmade: readonly UnmadeEntry[]): DeviceReport => ({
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

  // Sent on load, two seconds after the counts last changed, and every fifteen minutes while any count is not zero or the
  // last report found the box unreachable, so the report of zeros that follows the last non-zero one is never lost.
  export const start = (fx: Effects): void => {
    let quiet: number | null = null
    let beat: number | null = null
    const later = (ms: number): number => fx.timers.set(() => void send().catch(() => {}), ms)
    const send = async (): Promise<void> => {
      const [build, counts, unmade] = await Promise.all([fx.build(), fx.decisions.counts(), fx.decisions.unmade()])
      const reached = await fx.post(of(build, fx.timers.now(), counts, unmade)).then(
        () => true,
        (e: unknown) => !http.unanswered(e),
      )
      if (beat !== null) fx.timers.clear(beat)
      beat = holds(counts) || !reached ? later(EVERY_MS) : null
    }
    fx.decisions.changed(() => {
      if (quiet !== null) fx.timers.clear(quiet)
      quiet = later(QUIET_MS)
    })
    void send().catch(() => {})
  }

  export const post = (r: DeviceReport): Promise<unknown> => http.acted("/api/devices/report", r, 10_000)

  export const about = (): Promise<DeviceReport["build"]> =>
    http.get("/api/about", payload.AboutPayload).then(a => ({ version: a.version, build: a.build }))

  // The worker has no window: its own timers. `noDecisions` stands where the journal will, until it lands.
  export const live = (): Effects => ({
    decisions: noDecisions,
    build: about,
    post,
    timers: { now: () => Date.now(), set: (k, ms) => Number(setTimeout(k, ms)), clear: h => clearTimeout(h) },
  })
}
export default report
