// A cold start reads the owner's days in the zone the box last named, and a stored name that is no zone is UTC.

import { test } from "node:test"
import assert from "node:assert/strict"

import ownerme from "../src/app/ownerme"

test("a stored zone name is a zone only where Intl reads it as one", () => {
  assert.deepEqual(ownerme.parse("America/New_York"), { name: "America/New_York" })
  assert.deepEqual(ownerme.parse("Europe/Berlin"), { name: "Europe/Berlin" })
  for (const junk of [null, "", "Mars/Olympus", "-4", "<script>"]) assert.equal(ownerme.parse(junk), null, String(junk))
})

test("stored junk is no answer", () => {
  const store = new Map<string, string>([["suzatary.me", "{not an answer"]])
  Object.assign(globalThis, { window: { localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) } } })
  assert.equal(ownerme.recall(), null)
})
