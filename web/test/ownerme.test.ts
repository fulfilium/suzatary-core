// A cold start reads the owner's days in the zone the box last named, and a stored name that is no zone is UTC.

import { test } from "node:test"
import assert from "node:assert/strict"

import ownerme from "../src/app/ownerme"

test("a stored zone name is a zone only where Intl reads it as one", () => {
  assert.deepEqual(ownerme.parse("America/New_York"), { name: "America/New_York" })
  assert.deepEqual(ownerme.parse("Europe/Berlin"), { name: "Europe/Berlin" })
  for (const junk of [null, "", "Mars/Olympus", "-4", "<script>"]) assert.equal(ownerme.parse(junk), null, String(junk))
})

test("the last answer is kept and replaced by each fresh one", () => {
  const store = new Map<string, string>()
  Object.assign(globalThis, { window: { localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) } } })
  assert.equal(ownerme.recall(), null, "a device that never heard has nothing")
  const ada = { login: "ada@example.invalid", actor: "ada", chains: ["life"], zone: "Europe/London" }
  ownerme.remember(ada)
  assert.deepEqual(ownerme.recall(), ada)
  ownerme.remember({ ...ada, zone: "UTC" })
  assert.equal(ownerme.recall()?.zone, "UTC")
  store.set("suzatary.me", "{not an answer")
  assert.equal(ownerme.recall(), null, "stored junk is no answer")
})
