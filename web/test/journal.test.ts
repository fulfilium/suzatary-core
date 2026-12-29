// A decision the device holds waits until its instant, and a hidden page ends the wait.

import { test } from "node:test"
import assert from "node:assert/strict"

import idb from "../src/app/idb"
import d from "../src/wire/decoder"
import { journal } from "../src/prodrome/journal"
import decisions from "../src/stores/decisions"
import { fakeIndexedDB } from "./fakeidb"

type W = string
const DB: idb.Db = { name: "journal-test", version: 1, store: "rows", upgrade: db => void db.createObjectStore("rows") }
const open = (now: () => number) => journal.of<"inbox", W>(DB, d.oneOf<"inbox">({ inbox: null }), d.str, now)

test("a decision kept with a hold reads back with it, and release frees the holds it names and answers their stores", async () => {
  fakeIndexedDB()
  const j = open(() => 1_000)
  await j.keep("inbox", "answer(a)", { type: "Until", at: 6_000 })
  await j.keep("inbox", "answer(b)", { type: "Free" })
  const held = (await j.all()).map(e => e.hold)
  assert.deepEqual(held.map(h => h.type).sort(), ["Free", "Until"])
  assert.deepEqual(await j.release(e => e.decision === "answer(b)"), [])
  assert.deepEqual(await j.release(() => true), ["inbox"])
  assert.deepEqual((await j.all()).map(e => e.hold.type), ["Free", "Free"])
})

test("the journal says when the earliest hold ends, and not for one already over", async () => {
  fakeIndexedDB()
  let now = 1_000
  const j = open(() => now)
  let rang = 0
  j.due(() => {
    rang += 1
    now = 1_030
  })
  await j.keep("inbox", "answer(a)", { type: "Until", at: 1_030 })
  assert.equal(rang, 0)
  await new Promise(r => setTimeout(r, 60))
  assert.equal(rang, 1, "the hold's end was said once")
  now = 2_000
  await j.keep("inbox", "answer(b)", { type: "Until", at: 1_500 })
  await new Promise(r => setTimeout(r, 30))
  assert.equal(rang, 1, "a hold already over sets no timer")
})

test("the rows read in the order they were kept, and a decision kept twice keeps its place", async () => {
  fakeIndexedDB()
  const j = open(() => 0)
  const said = ["d", "b", "e", "a", "c"].map(x => `answer(${x})`)
  for (const decision of [...said, "answer(d)"]) await j.keep("inbox", decision, { type: "Free" })
  assert.deepEqual((await j.rows("inbox")).map(e => e.decision), said)
})

test("a row an earlier build kept is kept free when the database moves to its next version, and an answer to a card is set aside", async () => {
  const fake = fakeIndexedDB()
  const before: idb.Db = { ...decisions.DATABASE, version: 1, upgrade: db => void db.createObjectStore(decisions.STORE) }
  await idb.within(before, "readwrite", async s => {
    await idb.done(s.put({ store: "inbox", decision: "answer(a)", tried: { type: "Untried" } }, "k"))
    await idb.done(s.put({ store: "asks", decision: "ask(b)", tried: { type: "Untried" } }, "l"))
  })
  idb.reset()
  const j = journal.of(decisions.DATABASE, decisions.Place, d.str, () => 0)
  assert.deepEqual(
    (await j.all()).map(e => [e.hold, e.serial, e.store, e.spelled]),
    [[{ type: "Free" }, 2, { type: "Asks" }, []]],
  )
  assert.deepEqual(
    [...fake.rows(decisions.DB, decisions.ANSWERS)],
    [["k", { hold: { type: "Free" }, store: { type: "Inbox" }, decision: "answer(a)", tried: { type: "Untried" }, serial: 1, spelled: [] }]],
  )
})
