// Instants and the owner's days. An instant is a point in time, written naive and UTC by definition, as every `at` on
// the chain is; the Rust core reads one (`prodrome_data::instant::parse_iso`). A day is the owner's, read in the
// zone the instance names; this device's zone never enters either.

export namespace time {
  const MINUTE_MS = 60_000
  const HOUR_MS = 60 * MINUTE_MS
  const DAY_MS = 24 * HOUR_MS

  // A named zone, `America/New_York`, as `/api/me` hands it over: the owner's, which moves when the owner does.
  export type Zone = { readonly name: string }

  export const UTC: Zone = { name: "UTC" }

  /** Epoch milliseconds: the one read of the clock. */
  export const now = (): number => Date.now()

  const naive = (t: number): string => new Date(t).toISOString().slice(0, 23)

  // To the millisecond, what a replica folds and seals at: truncated to the second, "now" would be up to a second
  // in the past, and an event the box authored a moment ago (it carries microseconds) would not yet be believed.
  export const moment = (t: number = now()): string => naive(Math.floor(t))

  const faces = new Map<string, Intl.DateTimeFormat>()
  const face = (z: Zone): Intl.DateTimeFormat => {
    const known = faces.get(z.name)
    if (known !== undefined) return known
    const made = new Intl.DateTimeFormat("en-US", {
      timeZone: z.name, hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit",
    })
    faces.set(z.name, made)
    return made
  }

  // A name is a zone only where this browser's Intl reads it as one; the face it makes is the one every reading of the
  // zone uses after, so the browser loads the zone's rules once.
  export const zoneOf = (name: string): Zone | null => {
    try {
      face({ name })
      return { name }
    } catch {
      return null
    }
  }

  // The owner's wall clock at `t`, as an instant whose UTC fields read it.
  const wall = (z: Zone, t: number): number => {
    const parts = face(z).formatToParts(t)
    const part = (type: string): number => Number(parts.find(p => p.type === type)?.value ?? NaN)
    return Date.UTC(part("year"), part("month") - 1, part("day"), part("hour"), part("minute"), part("second"), ((t % 1000) + 1000) % 1000)
  }

  // The zone's offset from UTC at `t`, in minutes, as the browser names it (`GMT+05:30`, or `GMT` for none):
  // one string for each reading, where the wall clock's face is seven parts.
  const offsetFaces = new Map<string, Intl.DateTimeFormat>()
  const offsetAt = (z: Zone, t: number): number => {
    const known = offsetFaces.get(z.name) ?? new Intl.DateTimeFormat("en-US", { timeZone: z.name, timeZoneName: "longOffset" })
    offsetFaces.set(z.name, known)
    const m = /GMT(?:([+-])(\d\d):(\d\d)(?::(\d\d))?)?$/.exec(known.format(t))
    if (m === null) return Math.round((wall(z, t) - t) / MINUTE_MS)
    const [, sign, h = "0", min = "0", sec = "0"] = m
    return (sign === "-" ? -1 : 1) * Math.round(Number(h) * 60 + Number(min) + Number(sec) / 60)
  }

  // A zone's offsets from UTC over [from, to], in minutes, each from the instant it starts: read by the day, and each
  // change found to the minute, so a reader of the offsets alone (a Rust page) needs no zone database of its own.
  export type Offset = { readonly from: number; readonly minutes: number }
  export const offsets = (z: Zone, from: number, to: number): readonly Offset[] => {
    const at = (t: number): number => offsetAt(z, t)
    const out: Offset[] = [{ from, minutes: at(from) }]
    for (let t = from + DAY_MS; t < to + DAY_MS; t += DAY_MS) {
      const was = out[out.length - 1]?.minutes
      if (at(t) === was) continue
      // Offsets change on whole minutes, so the search runs on the minute grid and ends on the change itself.
      let [lo, hi] = [Math.floor((t - DAY_MS) / MINUTE_MS) * MINUTE_MS, Math.ceil(t / MINUTE_MS) * MINUTE_MS]
      while (hi - lo > MINUTE_MS) {
        const mid = lo + Math.floor((hi - lo) / 2 / MINUTE_MS) * MINUTE_MS
        if (at(mid) === was) lo = mid
        else hi = mid
      }
      out.push({ from: hi, minutes: at(hi) })
    }
    return out
  }

  /** The owner's day at `t`, `YYYY-MM-DD`: what a date input's `min` and a deadline compare against. */
  export const date = (z: Zone, t: number = now()): string => naive(wall(z, t)).slice(0, 10)

  /** `t` on the owner's clock, to the minute: `2026-09-04 11:32`. */
  export const minute = (z: Zone, t: number): string => naive(wall(z, t)).slice(0, 16).replace("T", " ")
}
export default time
