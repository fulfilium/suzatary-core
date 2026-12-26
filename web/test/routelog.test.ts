import { test } from "node:test"
import assert from "node:assert/strict"

import routelog from "../src/shell/routelog"
import { address, forAll, type Rng } from "./gen"

// The browser moved to the log's own entry `at`.
const stepped = (l: routelog.Log, at: number): routelog.Log => routelog.to(l, at, l.entries[at] ?? "")

// A log a tab could hold: places gone to, replaced and moved over.
const walk = (r: Rng): routelog.Log =>
  r.array(r.int(12), () => r.int(4)).reduce<routelog.Log>(
    (l, k) =>
      k === 0 ? routelog.go(l, address(r))
      : k === 1 ? stepped(l, Math.max(0, l.at - 1))
      : k === 2 ? stepped(l, Math.min(l.entries.length - 1, l.at + 1))
      : routelog.replace(l, address(r)),
    routelog.of(address(r)),
  )

test("law: going to an address puts the reader at that address", () =>
  forAll(300, r => {
    const a = address(r)
    assert.equal(routelog.address(routelog.go(walk(r), a)), a)
  }))

test("law: back after going is the identity on the place, and forward goes there again", () =>
  forAll(300, r => {
    const l = walk(r)
    const x = address(r)
    const there = routelog.go(l, x)
    if (x === routelog.address(l)) return assert.equal(there, l)
    const back = stepped(there, there.at - 1)
    assert.equal(routelog.address(back), routelog.address(l))
    assert.equal(routelog.address(stepped(back, there.at)), x)
  }))

test("law: going somewhere drops what lay ahead; going where the reader is writes nothing", () =>
  forAll(300, r => {
    const l = walk(r)
    const x = address(r)
    const there = routelog.go(l, x)
    assert.equal(routelog.go(there, x), there)
    if (there === l) return
    assert.equal(there.entries.length, l.at + 2)
    assert.equal(there.at, there.entries.length - 1)
  }))

test("law: the browser moving to an entry the log wrote is the pointer moving there, and nothing else", () =>
  forAll(300, r => {
    const l = walk(r)
    const at = r.int(l.entries.length)
    const moved = stepped(l, at)
    assert.deepEqual(moved.entries, l.entries)
    assert.equal(moved.at, at)
  }))

test("law: an entry the log never wrote starts it again at that place", () =>
  forAll(200, r => {
    const l = walk(r)
    const x = address(r)
    const moved = routelog.to(l, l.entries.length + r.int(3), x)
    assert.equal(routelog.address(moved), x)
  }))
