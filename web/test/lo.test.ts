// lo's laws: a functor, a monad, a fold that rebuilds.

import { test } from "node:test"
import assert from "node:assert/strict"

import lo from "../src/algebra/lo"
import { forAll, loState } from "./gen"
import type { Rng } from "./gen"

const gen = (r: Rng) => loState(r, () => r.int(100))
const f = (n: number) => n * 3
const g = (n: number) => n - 7
const k = (n: number): lo.T<number> => (n % 2 === 0 ? lo.val(n / 2) : lo.error(`odd ${n}`))
const h = (n: number): lo.T<number> => (n > 50 ? lo.loading : lo.val(n + 1))
const self = <A>(l: lo.T<A>) => lo.fold<A, lo.T<A>>(l, { loading: () => lo.loading, error: lo.error, val: lo.val })

test("law: map preserves identity and composition", () =>
  forAll(300, r => {
    const l = gen(r)
    assert.deepEqual(lo.map(l, x => x), l)
    assert.deepEqual(lo.map(l, x => f(g(x))), lo.map(lo.map(l, g), f))
  }))

test("law: bind has val as unit on both sides and is associative", () =>
  forAll(300, r => {
    const n = r.int(100)
    const l = gen(r)
    assert.deepEqual(lo.bind(lo.val(n), k), k(n))
    assert.deepEqual(lo.bind(l, lo.val), l)
    assert.deepEqual(lo.bind(lo.bind(l, k), h), lo.bind(l, x => lo.bind(k(x), h)))
  }))

test("law: an arm without a value passes through map and bind as the same object", () =>
  forAll(200, r => {
    const l = gen(r)
    if (l.type !== "Val") {
      assert.ok(Object.is(lo.map(l, f), l))
      assert.ok(Object.is(lo.bind(l, k), l))
    }
  }))

test("law: folding with the constructors rebuilds the value", () =>
  forAll(300, r => {
    const l = gen(r)
    assert.deepEqual(self(l), l)
  }))

test("law: withDefault takes back what val put in, and is natural in map", () =>
  forAll(300, r => {
    const n = r.int(100)
    const l = gen(r)
    const v = lo.withDefault(l, null)
    assert.equal(lo.withDefault(lo.val(n), null), n)
    assert.deepEqual(lo.withDefault(lo.map(l, f), null), v === null ? null : f(v))
  }))

test("of turns a promise into a value, never a rejection", async () => {
  assert.deepEqual(await lo.of(Promise.resolve(1)), lo.val(1))
  assert.deepEqual(await lo.of(Promise.reject(new Error("refused"))), lo.error("refused"))
})
