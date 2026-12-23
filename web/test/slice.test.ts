// The browser suite's division into shards and lanes (../e2e/slice.ts).

import { test } from "node:test"
import assert from "node:assert/strict"

import { dealer } from "../e2e/slice"

const upTo = (n: number): number[] => Array.from({ length: n }, (_, i) => i + 1)

/** The scenes of `count` that the run sliced as `slices` holds. */
const held = (slices: string, count: number): number[] => {
  const mine = dealer(slices)
  return upTo(count).filter(() => mine())
}

test("the cells of lanes and then shards hold every scene once", () => {
  for (const lanes of upTo(3))
    for (const shards of upTo(4))
      for (const count of [0, ...upTo(13)]) {
        const cells = upTo(lanes).flatMap((k) => upTo(shards).flatMap((j) => held(`${k}/${lanes} ${j}/${shards}`, count)))
        assert.deepEqual(cells.sort((a, b) => a - b), upTo(count), `${lanes} lanes, ${shards} shards, ${count} scenes`)
      }
})

test("a run with no slice holds every scene, and a slice that is none is refused", () => {
  assert.deepEqual(held("", 3), [1, 2, 3])
  for (const bad of ["0/2", "3/2", "1", "a/b"]) assert.throws(() => dealer(bad))
})
