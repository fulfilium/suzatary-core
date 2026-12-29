// A value a person typed is held by the page's mount only while the page may send it again.

import { test } from "node:test"
import assert from "node:assert/strict"

import type { Secret } from "../src/wire/generated/pages"
import typed from "../src/pages/typed"

const field = (keep: string | null): Secret => ({ type: "Field", field: "secret/setup/0", keep })
const again: Secret = { type: "Kept", kept: "setup/0" }
const holding = (): typed.T => {
  const t = typed.create()
  assert.deepEqual(t.sent(field("setup/0"), name => `typed in ${name}`), { value: "typed in secret/setup/0" })
  return t
}

test("a value sent without a name to keep it under is not kept", () => {
  const t = typed.create()
  assert.deepEqual(t.sent(field(null), () => "a value"), { value: "a value" })
  assert.equal(t.sent(again, () => "a value"), null)
})

test("a field that is not on the page sends nothing and keeps nothing", () => {
  const t = typed.create()
  assert.equal(t.sent(field("setup/0"), () => null), null)
  assert.equal(t.sent(again, () => null), null)
})

test("a kept value is sent once more, and is then gone", () => {
  const t = holding()
  assert.deepEqual(t.sent(again, () => ""), { value: "typed in secret/setup/0" })
  assert.equal(t.sent(again, () => ""), null)
})

test("a kept value is gone once it is forgotten, or the page goes off screen", () => {
  const forgotten = holding()
  forgotten.forget("setup/0")
  assert.equal(forgotten.sent(again, () => ""), null)
  const hidden = holding()
  hidden.clear()
  assert.equal(hidden.sent(again, () => ""), null)
})
