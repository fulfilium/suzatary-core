// Zones a device may be in (west and east of UTC, with daylight saving), and a check run with this device set to each and to UTC.

import type time from "../src/app/time"

export const ZONES = ["America/New_York", "Europe/London", "Europe/Berlin", "UTC"] as const

export const everywhere = (check: (zone: string) => void): void => {
  const was = process.env.TZ
  try {
    for (const zone of ZONES) {
      process.env.TZ = zone
      check(zone)
    }
  } finally {
    process.env.TZ = was
  }
}

/** `t` on a zone's wall clock, to the minute, as the browser's own calendar prints it: `2026-09-04 11:32`. */
export const minute = (z: time.Zone, t: number): string => new Intl.DateTimeFormat("sv-SE", { timeZone: z.name, dateStyle: "short", timeStyle: "short" }).format(t)
