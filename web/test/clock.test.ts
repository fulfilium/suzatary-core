// The clock as a source: a wake fires once at its instant, never on a period.

import { test } from "node:test"
import assert from "node:assert/strict"

import clock from "../src/algebra/clock"
import { forAll, type Rng } from "./gen"

// Timers over a clock this test moves: each `set` is one pending wake.
const fake = (from = 0) => {
  let now = from
  let id = 0
  const pending = new Map<number, { at: number; k: () => void }>()
  const fx: clock.Timers = { now: () => now, set: (k, ms) => (pending.set(++id, { at: now + ms, k }), id), clear: h => void pending.delete(h) }
  const run = (to: number): void => {
    for (;;) {
      const due = [...pending.entries()].filter(([, p]) => p.at <= to).sort((x, y) => x[1].at - y[1].at)[0]
      if (due === undefined) break
      pending.delete(due[0])
      now = due[1].at
      due[1].k()
    }
    now = to
  }
  // The clock goes on while no timer counts, so each waits that much longer.
  const sleep = (ms: number): void => {
    now += ms
    for (const p of pending.values()) p.at += ms
  }
  return { fx, run, sleep, pending: () => pending.size }
}

test("a wake fires once, at its instant, and re-arms past the furthest one timer reaches", () =>
  forAll(100, r => {
    const t = fake()
    let fired: number[] = []
    const at = 1 + r.int(2 ** 33)
    clock.wake(clock.at(at), () => fired.push(t.fx.now()), t.fx)
    t.run(at - 1)
    assert.deepEqual(fired, [])
    t.run(at + 10 * 2 ** 31)
    assert.deepEqual(fired, [at])
    assert.equal(t.pending(), 0, "nothing is left ticking")
    fired = []
    const cancel = clock.wake(clock.at(at), () => fired.push(t.fx.now()), t.fx)
    cancel()
    t.run(2 * at + 2 ** 34)
    assert.deepEqual(fired, [], "a disarmed wake never fires")
    clock.wake(clock.never, () => fired.push(0), t.fx)
    assert.equal(t.pending(), 0, "never arms nothing")
  }))

test("a wake that came due while the device slept fires once, as the page is shown", () => {
  const t = fake()
  const page = new EventTarget()
  const fired: number[] = []
  clock.seen(clock.at(1000), () => fired.push(t.fx.now()), page, t.fx)
  t.run(10)
  t.sleep(5000)
  page.dispatchEvent(new Event("visibilitychange"))
  t.run(t.fx.now())
  assert.deepEqual(fired, [5010])
  page.dispatchEvent(new Event("visibilitychange"))
  assert.equal(t.pending(), 0, "a wake that fired is not armed again")
})

const pacerStart = (r: Rng): clock.Pacer => ({ last: r.int(1_000_000), pace: clock.FIRST_PACE_MS * 2 ** r.int(7) })

test("an exact answer is waited for exactly, whatever the pacer, and resets it when it fires", () =>
  forAll(300, r => {
    const p = pacerStart(r)
    const n = clock.at(p.last + r.int(10_000))
    assert.deepEqual(clock.paced(n, p), n)
    assert.equal(clock.fired(n, p, p.last + 5).pace, clock.FIRST_PACE_MS)
    assert.deepEqual(clock.paced(clock.never, p), clock.never)
  }))

// A wake that finds nothing moved arms "now" again, as the shell does; the gaps are the pace.
const backingOff = (rounds: number): number[] => {
  const t = fake()
  const rearm = clock.pacer(t.fx)
  const fires: number[] = []
  const go = (): void => rearm(clock.at(t.fx.now(), false), () => void (fires.push(t.fx.now()), fires.length < rounds && go()))
  go()
  t.run(10_000_000)
  return fires.slice(1).map((f, i) => f - (fires[i] ?? 0))
}

test("a bound that comes back at once waits the pace after the last wake, doubling to the longest as each fires", () => {
  assert.deepEqual(backingOff(11), [1000, 2000, 4000, 8000, 16000, 32000, 60000, 60000, 60000, 60000])
  const far: clock.Pacer = { last: 0, pace: clock.LONGEST_PACE_MS }
  const n = clock.at(2 * clock.LONGEST_PACE_MS, false)
  assert.deepEqual(clock.paced(n, far), n, "a bound further off than the pace is waited for as it is")
  assert.equal(clock.fired(n, far, 2 * clock.LONGEST_PACE_MS).pace, clock.FIRST_PACE_MS, "and resets it")
})

test("arming again on every change of the store neither postpones a paced wake nor advances the pace", () =>
  forAll(200, r => {
    const t = fake()
    const rearm = clock.pacer(t.fx)
    const fires: number[] = []
    const near = (): clock.Next => clock.at(t.fx.now(), false)
    const k = (): void => void fires.push(t.fx.now())
    // One wake fires, so the next near bound waits the first pace after it.
    rearm(near(), k)
    t.run(0)
    assert.deepEqual(fires, [0])
    // Store changes before that wake is due, each arming the same near bound again.
    const changes = 1 + r.int(20)
    for (let i = 0, at = 0; i < changes; i++) {
      at += r.int(clock.FIRST_PACE_MS / 20)
      t.run(at)
      rearm(near(), k)
    }
    t.run(clock.FIRST_PACE_MS)
    assert.deepEqual(fires, [0, clock.FIRST_PACE_MS], "due a pace after the last wake, however often it was armed")
    // The pace doubled once, for the one wake it held back.
    rearm(near(), k)
    t.run(20 * clock.LONGEST_PACE_MS)
    assert.deepEqual(fires, [0, clock.FIRST_PACE_MS, 3 * clock.FIRST_PACE_MS])
  }))
