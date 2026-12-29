// A line to the box that its program ends as it hears an answer asks nothing more.

import { test } from "node:test"
import assert from "node:assert/strict"

import sources from "../src/prosopon/sources"
import inboxstore from "../src/stores/inboxstore"
import { chained } from "./gen"

test("a letter ended by the word that answers it is never posted again", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  let posted = 0
  let told = 0
  const box = inboxstore.apart(sources.over(() => (posted++, Promise.resolve(new Response("{}")))))
  const stop = box({ type: "Send", letter: [], needs: { readings: [], holds: "everything" } }, 0, () => {
    told++
    stop()
  })
  for (let turn = 0; turn < 20; turn++) {
    await chained()
    t.mock.timers.tick(1_000)
  }
  assert.deepEqual({ told, posted }, { told: 1, posted: 1 })
})
