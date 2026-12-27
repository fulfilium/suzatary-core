// `once` and `shared`, the two ways a run's answer is kept, over random interleavings of calls and settlings.

import { test } from "node:test"
import assert from "node:assert/strict"

import once from "../src/algebra/once"
import { chained, forAllAsync } from "./gen"

// Runs the test settles by hand, each numbered by when it started.
const world = () => {
  const inFlight: { readonly n: number; readonly settle: (ok: boolean) => void }[] = []
  let runs = 0
  const run = (): Promise<number> =>
    new Promise<number>((ok, no) => {
      const n = ++runs
      inFlight.push({ n, settle: good => (good ? ok(n) : no(new Error(String(n)))) })
    })
  return { run, settle: (ok: boolean) => inFlight.shift()?.settle(ok), inFlight: () => inFlight.length, runs: () => runs }
}

test("law: once keeps a success and forgets a failure", async () => {
  await forAllAsync(200, async r => {
    const w = world()
    const o = once.of(w.run)
    let kept: number | null = null
    let run: Promise<number> | null = null
    for (let step = 0; step < 40; step += 1) {
      if (w.inFlight() > 0 && r.bool(0.4)) {
        const ok = r.bool(0.6)
        const n = w.runs()
        w.settle(ok)
        await chained()
        if (ok) kept = n
      } else if (w.inFlight() === 0 && r.bool(0.1)) {
        o.forget()
        kept = null
      } else {
        const before = w.runs()
        const starts = kept === null && w.inFlight() === 0
        const joined = w.inFlight() > 0
        const got = o.get()
        const answered = got.catch(() => null)
        if (joined) assert.equal(got, run, "a call during a run is that run's")
        run = got
        await chained()
        assert.equal(w.runs(), starts ? before + 1 : before, "a call runs only with nothing kept and nothing in flight")
        if (kept !== null) assert.equal(await answered, kept, "a kept success answers")
      }
      assert.ok(w.inFlight() <= 1, "one run at a time")
    }
  })
})

test("law: each key of `each` is a `once` of its own", async () => {
  await forAllAsync(200, async r => {
    const each = once.each<number>()
    const keys = ["a", "b", "c"]
    const worlds = keys.map(() => world())
    const alone = keys.map(() => world())
    const ones = alone.map(w => once.of(w.run))
    for (let step = 0; step < 60; step += 1) {
      const i = r.int(keys.length)
      const [k, w, a, one] = [keys[i], worlds[i], alone[i], ones[i]]
      assert.ok(k !== undefined && w !== undefined && a !== undefined && one !== undefined)
      if (r.bool(0.1)) {
        each.forget()
        for (const o of ones) o.forget()
      } else if (w.inFlight() > 0 && r.bool(0.5)) {
        const ok = r.bool(0.6)
        w.settle(ok)
        a.settle(ok)
        await chained()
      } else {
        const before = w.runs()
        const looked = each.held(k)
        assert.equal(w.runs(), before, "a look starts nothing")
        const got = each.get(k, w.run)
        got.catch(() => {})
        one.get().catch(() => {})
        if (looked !== undefined) assert.equal(got, looked)
      }
      assert.deepEqual(worlds.map(x => x.runs()), alone.map(x => x.runs()))
    }
  })
})

test("once: a run that throws before its promise is a failed run", async () => {
  let calls = 0
  const o = once.of((): Promise<number> => {
    calls += 1
    if (calls === 1) throw new Error("no")
    return Promise.resolve(calls)
  })
  assert.equal(await o.get().then(() => "ran", (e: unknown) => String(e)), "Error: no")
  assert.equal(await o.get(), 2)
})

test("law: shared joins a run in flight", async () => {
  await forAllAsync(200, async r => {
    const w = world()
    const s = once.shared(w.run)
    let idleCalls = 0
    let current: Promise<number> | null = null
    for (let step = 0; step < 40; step += 1) {
      if (w.inFlight() > 0 && r.bool(0.4)) {
        w.settle(r.bool(0.7))
        await chained()
        current = null
      } else {
        const p = s()
        p.catch(() => {})
        if (current === null) {
          idleCalls += 1
          current = p
        } else {
          assert.equal(p, current, "a call during a run joins it")
        }
      }
      assert.ok(w.inFlight() <= 1, "one run at a time")
    }
    assert.equal(w.runs(), idleCalls, "a run starts only for a call made while none was in flight")
  })
})
