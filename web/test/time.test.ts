// An instant reads the same on every device: naive is UTC, an offset is honoured, and this device's zone never enters.

import { test } from "node:test"
import assert from "node:assert/strict"

import time from "../src/app/time"
import { forAll } from "./gen"
import { everywhere } from "./zones"

test("the harness moves this device between the zones", () => {
  const offsets: number[] = []
  everywhere(() => void offsets.push(new Date(Date.UTC(2026, 9, 6, 12)).getTimezoneOffset()))
  assert.deepEqual(offsets, [240, -60, -120, 0])
})

test("an instant written by moment reads back as itself, whatever this device's zone", () =>
  everywhere(() =>
    forAll(300, r => {
      const t = Date.UTC(2000, 0, 1) + r.int(2 ** 30) * 1000 + r.int(1000)
      assert.equal(Date.parse(`${time.moment(t)}Z`), t)
    }),
  ))

const NEW_YORK: time.Zone = { name: "America/New_York" }

test("the owner's day across New York's fall-back is twenty-five hours, on a device in any zone", () =>
  everywhere(() => {
    assert.equal(time.date(NEW_YORK, Date.UTC(2026, 10, 2, 4, 30)), "2026-11-01", "23:30 EST is still Sunday")
    assert.equal(time.date(NEW_YORK, Date.UTC(2026, 10, 2, 5)), "2026-11-02")
    assert.equal(time.minute(NEW_YORK, Date.UTC(2026, 10, 1, 5, 30)), "2026-11-01 01:30", "the first half past one, EDT")
    assert.equal(time.minute(NEW_YORK, Date.UTC(2026, 10, 1, 6, 30)), "2026-11-01 01:30", "and the second, EST")
  }))

// The offset in force at `t`: the last that starts at or before it.
const inForce = (os: readonly time.Offset[], t: number): number => os.filter(o => o.from <= t).at(-1)?.minutes ?? NaN

test("a change is found to the minute, even when the scan starts between minutes", () => {
  const change = Date.UTC(2026, 10, 1, 6)
  const os = time.offsets(NEW_YORK, change - 400 * 86_400_000 + 4_899, change + 86_400_000)
  assert.equal(os.find(o => o.from === change)?.minutes, -300)
  assert.equal(inForce(os, change + 4_899), -300, "seconds after the change read at the new offset")
})

test("law: the offsets read the owner's wall clock, every day of ten years and every minute a change starts", () => {
  const to = Date.UTC(2026, 10, 16)
  const from = to - 10 * 365 * 86_400_000
  for (const name of ["America/Santiago", "America/New_York", "Africa/Casablanca", "Australia/Lord_Howe", "Asia/Kolkata", "UTC"]) {
    const z = time.zoneOf(name)
    assert.ok(z !== null, name)
    const os = time.offsets(z, from, to)
    const reads = (t: number): string => new Date(t + inForce(os, t) * 60_000).toISOString().slice(0, 16).replace("T", " ")
    for (let t = from; t <= to; t += 86_400_000) assert.equal(reads(t), time.minute(z, t), `${name} at ${new Date(t).toISOString()}`)
    for (const o of os.slice(1)) {
      assert.equal(reads(o.from), time.minute(z, o.from), `${name}: the change at ${new Date(o.from).toISOString()}`)
      assert.notEqual(inForce(os, o.from - 60_000), o.minutes, `${name}: a change starts where the offset moves`)
    }
  }
})
