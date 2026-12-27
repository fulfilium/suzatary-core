// The report's privacy boundary: what a device tells the box names classes, stores, counts and the core's error, and no
// field of a decision, whatever the decisions hold.

import { test } from "node:test"
import assert from "node:assert/strict"

import report from "../src/stores/report"
import http from "../src/wire/http"
import type { Holding, PhoneApp, UnmadeEntry } from "../src/wire/generated/wire"

const NOTE = "ask the landlord about the deposit"
const SEALED = "c2VhbGVkLXZhbHVlLWJ5dGVz"

test("a report made from decisions that hold a note and a sealed value contains neither", () => {
  const counts: Holding = { ...report.ZEROS, unmade: 1, kept: 2 }
  const held = {
    class: "unreadable",
    store: "inbox",
    since: "2026-12-14T05:50:00.000",
    tries: 3,
    error: "the inbox does not read: object 9f2c",
    note: NOTE,
    sealed: SEALED,
  } as UnmadeEntry
  const sent = JSON.stringify(report.of({ version: "2.1.499", build: "abcd123" }, 0, counts, [held], { type: "Browser" }))
  assert.ok(sent.includes("9f2c"), "the core's error is carried")
  for (const secret of [NOTE, SEALED]) assert.ok(!sent.includes(secret), `the report holds ${secret}`)
})

test("the phone app's word is sent when it changes, and again after the box refused it", async () => {
  const posted: string[] = []
  let refuses = false
  const due: (() => void)[] = []
  const phone = report.phone()
  report.start({
    phone,
    decisions: { counts: async () => report.ZEROS, unmade: async () => [], changed: () => {} },
    build: async () => ({ version: "2.1.499", build: "abcd123" }),
    post: async r => {
      posted.push(r.app.type)
      if (refuses) throw new http.ApiError("not trusted", 403)
    },
    timers: { now: () => 0, set: k => due.push(k), clear: () => void due.pop() },
  })
  const told = async (app: PhoneApp): Promise<void> => {
    phone.dispatch(app)
    due.splice(0).forEach(k => k())
    await new Promise(done => setTimeout(done, 0))
  }
  await new Promise(done => setTimeout(done, 0))
  refuses = true
  await told({ type: "Outdated" })
  refuses = false
  await told({ type: "Outdated" })
  await told({ type: "Outdated" })
  assert.deepEqual(posted, ["Unheard", "Outdated", "Outdated"])
})

test("a word the app tells while the first report is being made is sent once", async () => {
  const posted: string[] = []
  const due: (() => void)[] = []
  const phone = report.phone()
  report.start({
    phone,
    decisions: { counts: async () => report.ZEROS, unmade: async () => [], changed: () => {} },
    build: async () => ({ version: "2.1.499", build: "abcd123" }),
    post: async r => void posted.push(r.app.type),
    timers: { now: () => 0, set: k => due.push(k), clear: () => void due.pop() },
  })
  phone.dispatch({ type: "Browser" })
  await new Promise(done => setTimeout(done, 0))
  due.splice(0).forEach(k => k())
  await new Promise(done => setTimeout(done, 0))
  assert.deepEqual(posted, ["Browser"])
})
