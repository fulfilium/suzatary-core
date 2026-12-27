// The report's privacy boundary: what a device tells the box names classes, stores, counts and the core's error, and no
// field of a decision, whatever the decisions hold.

import { test } from "node:test"
import assert from "node:assert/strict"

import report from "../src/stores/report"
import type { Holding, UnmadeEntry } from "../src/wire/generated/wire"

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
