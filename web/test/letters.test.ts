// A line to the box that its program ends, as it hears an answer or before the answer is read, asks nothing more.

import { test, type TestContext } from "node:test"
import assert from "node:assert/strict"

import sources from "../src/prosopon/sources"
import inboxstore from "../src/stores/inboxstore"
import { chained } from "./gen"

type Ended = { readonly told: number; readonly posted: number }

// What a line told and posted in twenty seconds, given what ends it: the word it tells, or the reading of its answer.
const ended = async (t: TestContext, by: "Told" | "Read"): Promise<Ended> => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  let posted = 0
  let told = 0
  const answer = (): Response =>
    new Response(
      new ReadableStream({
        pull: body => {
          if (by === "Read") stop()
          body.enqueue(new TextEncoder().encode("{}"))
          body.close()
        },
      }, { highWaterMark: 0 }),
    )
  const box = inboxstore.asked(sources.over(() => (posted++, Promise.resolve(answer()))))
  const stop = box({ type: "Send", letter: [], needs: { readings: [], holds: "everything" } }, 0, () => {
    told++
    if (by === "Told") stop()
  })
  for (let turn = 0; turn < 20; turn++) {
    await chained()
    t.mock.timers.tick(1_000)
  }
  return { told, posted }
}

test("a letter ended by the word that answers it is never posted again", async t => {
  assert.deepEqual(await ended(t, "Told"), { told: 1, posted: 1 })
})

test("a letter ended while its answer is read tells nothing and is never posted again", async t => {
  assert.deepEqual(await ended(t, "Read"), { told: 0, posted: 1 })
})

test("a line that listens is at the other end again as soon as its program took an answer, and until it ends", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  const news: ((answer: Response) => void)[] = []
  const line = inboxstore.listening(sources.over(() => new Promise(go => void news.push(go))))
  let told = 0
  const stop = line({ type: "Send", letter: [], needs: { readings: [], holds: "everything" } }, 0, () => {
    if (++told === 3) stop()
  })
  for (const asked of [1, 2, 3]) {
    assert.equal(news.length, asked)
    news[asked - 1]!(new Response("{}"))
    await chained()
    t.mock.timers.tick(1)
  }
  t.mock.timers.tick(20_000)
  assert.deepEqual({ told, posted: news.length }, { told: 3, posted: 3 })
})
