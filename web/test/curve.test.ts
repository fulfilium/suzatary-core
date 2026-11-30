// The laws of the curve: its window, the line drawn from the core's knots, and its colour at every height.

import { test } from "node:test"
import assert from "node:assert/strict"

import curve from "../src/todo/curve"
import fulfillment from "../src/todo/fulfillment"
import { forAll } from "./gen"
import time from "../src/app/time"
import type { Rng } from "./gen"

const NOW = 1_790_000_000
const H = 3600

class FakeNode {}
class FakeElement extends FakeNode {
  readonly attrs = new Map<string, string>()
  readonly kids: FakeNode[] = []
  constructor(readonly tag: string) {
    super()
  }
  setAttribute(k: string, v: string) {
    this.attrs.set(k, v)
  }
  appendChild(k: FakeNode) {
    this.kids.push(k)
  }
  addEventListener() {}
}
Object.assign(globalThis, {
  Node: FakeNode,
  document: {
    createElement: (tag: string) => new FakeElement(tag),
    createElementNS: (_: string, tag: string) => new FakeElement(tag),
    createTextNode: () => new FakeNode(),
  },
})

const all = (e: FakeElement): FakeElement[] => [e, ...e.kids.flatMap(k => (k instanceof FakeElement ? all(k) : []))]

// Values that land on the thresholds and times that repeat (a jump) as often as anything else.
const genValue = (r: Rng): number => (r.bool(0.2) ? r.pick([0.5, 0.7, 0, 1]) : r.int(1001) / 1000)

// The todo page's thirty days around a now anywhere in a year, the core's run through now: samples before now, now's own,
// and those after up to the window's end, times repeating (a jump) as often as anything else.
const genDrawn = (r: Rng): curve.Drawn => {
  const now = NOW + r.int(365 * 24) * H
  const window = { from: now - 15 * 24 * H, now, to: now + 15 * 24 * H }
  const times = (lo: number, hi: number): number[] =>
    r.array(r.int(15), () => lo + r.int(hi - lo + 1)).sort((a, b) => a - b).flatMap(t => (r.bool(0.1) ? [t, t] : [t]))
  const at = (t: number): curve.Sample => ({ t, v: genValue(r) })
  return { window, past: times(window.from, now - 1).map(at), now: at(now), after: [...times(now, window.to), window.to].map(at), label: "" }
}

const vertices = (path: string): [number, number][] =>
  [...path.matchAll(/[ML] (-?[\d.]+) (-?[\d.]+)/g)].map(m => [Number(m[1]), Number(m[2])])

test("law: the window is honoured: drawn from its start to its end", () => {
  forAll(500, (r, seed) => {
    const d = genDrawn(r)
    const w = d.window
    const width = 1 + r.int(400)
    const at = curve.x(w, width)
    assert.equal(at(w.from), 0, `seed ${seed}`)
    assert.ok(Math.abs(at(w.to) - width) < 1e-9, `seed ${seed}`)
    assert.ok(Math.abs(at(w.now) - (width * (w.now - w.from)) / (w.to - w.from)) < 1e-9, `seed ${seed}`)
    for (const p of [...d.past, d.now, ...d.after]) assert.ok(at(p.t) >= 0 && at(p.t) <= width + 1e-9, `seed ${seed}`)
  })
})

test("law: the line is drawn from the core's knots, every one a vertex in order, the halves meeting at now's value", () => {
  forAll(300, (r, seed) => {
    const d = genDrawn(r)
    const h = curve.halves(d)
    const vertex = (p: curve.Sample): [number, number] => [curve.x(d.window, curve.W)(p.t), curve.y(p.v)]
    const drawn = (curve.line(d, time.UTC) as unknown as FakeElement)
    const paths = new Map(all(drawn).filter(e => e.tag === "path").map(e => [e.attrs.get("class"), e.attrs.get("d") ?? ""]))
    const check = (said: string | undefined, ps: readonly curve.Sample[]): void => {
      assert.ok(said !== undefined, `seed ${seed}`)
      const vs = vertices(said)
      assert.equal(vs.length, ps.length, `seed ${seed}`)
      vs.forEach(([x, y], i) => {
        const [ex, ey] = vertex(ps[i] ?? { t: NaN, v: NaN })
        assert.ok(Math.abs(x - ex) <= 0.005 && Math.abs(y - ey) <= 0.005, `seed ${seed}: vertex ${i} at ${x},${y}, the knot at ${ex},${ey}`)
      })
    }
    check(paths.get("curveline ahead"), [d.now, ...d.after])
    if (d.past.length === 0) assert.equal(paths.has("curveline past"), false, `seed ${seed}`)
    else {
      assert.deepEqual(h.past, [...d.past, d.now], `seed ${seed}`)
      check(paths.get("curveline past"), h.past)
    }
  })
})

test("law: the stroke's colour at a height is the colour of the value there, red at 0 and green at 1", () => {
  assert.equal(curve.y(0), curve.H)
  assert.equal(curve.y(1), 0)
  const d: curve.Drawn = { window: { from: NOW - 360 * H, now: NOW, to: NOW + 360 * H }, past: [], now: { t: NOW, v: 0.4 }, after: [{ t: NOW + 360 * H, v: 0.9 }], label: "" }
  const els = all(curve.line(d, time.UTC) as unknown as FakeElement)
  const g = els.find(e => e.tag === "linearGradient")
  assert.ok(g !== undefined)
  assert.equal(g.attrs.get("gradientUnits"), "userSpaceOnUse")
  const [y1, y2] = [Number(g.attrs.get("y1")), Number(g.attrs.get("y2"))]
  const stops = g.kids.filter((k): k is FakeElement => k instanceof FakeElement)
  assert.equal(stops.length, curve.STOPS + 1)
  for (const s of stops) {
    const o = Number(s.attrs.get("offset"))
    // The height a stop sits at is the height of the value it is coloured by.
    assert.ok(Math.abs(y1 + o * (y2 - y1) - curve.y(o)) < 1e-9, `offset ${o}`)
    assert.equal(s.attrs.get("stop-color"), fulfillment.colour(o))
  }
  assert.deepEqual([stops[0]?.attrs.get("offset"), stops.at(-1)?.attrs.get("offset")], ["0", "1"])
  const dot = els.find(e => e.attrs.get("class") === "curvedot")
  assert.match(dot?.attrs.get("style") ?? "", new RegExp(`background:${fulfillment.colour(0.4).replace(/[()%.]/g, c => `\\${c}`)}`))
})

