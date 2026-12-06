// The page used to read the stores' stream; the worker does, and tells the page whether the box moved a store's heads, which
// readers of the Inbox's cards wake on.

import { test } from "node:test"
import assert from "node:assert/strict"

import storeevents from "../src/stores/storeevents"

const frame = (store: string, heads: readonly string[]): string => JSON.stringify({ store, heads })

test("a store's frame moves it only when its heads differ from that store's last frame, and a frame this build cannot read is none", () => {
  const read = storeevents.reader()
  const boxes = [
    frame("inbox", ["a"]),
    frame("lines", ["x"]),
    frame("inbox", ["a"]),
    frame("inbox", ["a", "b"]),
    frame("lines", ["x"]),
  ].map(f => read(f)?.box)
  assert.deepEqual(boxes, ["Same", "Same", "Same", "Moved", "Same"])
  assert.equal(read(frame("nowhere", [])), null)
  assert.equal(read("not json"), null)
})
