// The worker reads the stores' stream and tells the page whether a store's heads moved, which readers of the Inbox's cards wake on.

import { test } from "node:test"
import assert from "node:assert/strict"

import storeevents from "../src/stores/storeevents"

const frame = (store: string, heads: readonly string[]): string => JSON.stringify({ store, heads })

test("a store's frame moves it only when its heads differ from that store's last frame, the order they come in is no difference, and a frame this build cannot read is none", () => {
  const read = storeevents.reader()
  const frames = [frame("inbox", ["a"]), frame("lines", ["x"]), frame("inbox", ["a"]), frame("inbox", ["a", "b"]), frame("inbox", ["b", "a"]), frame("lines", ["x"])]
  assert.deepEqual(frames.map(f => read(f)?.box), ["Same", "Same", "Same", "Moved", "Same", "Same"])
  assert.equal(read(frame("nowhere", [])), null)
})
