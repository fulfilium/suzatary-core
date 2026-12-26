// pushtoken's law: only the app's own message carries a token.

import { test } from "node:test"
import assert from "node:assert/strict"

import portal from "../src/app/portal"
import pushtoken from "../src/app/pushtoken"

test("only a message with no source window and an empty origin, of the app's shape, carries a token", () => {
  const sent = JSON.stringify({ pushToken: "a-token", allowed: true })
  const window = {}
  assert.equal(portal.fromApp(null, ""), true)
  for (const [source, origin] of [
    [window, ""],
    [null, "https://elsewhere.example"],
    [window, "https://elsewhere.example"],
  ] as const)
    assert.equal(portal.fromApp(source, origin), false, `${String(source)} ${origin}`)
  assert.deepEqual(pushtoken.heard(sent, true), { type: "Allowed", token: "a-token" })
  assert.equal(pushtoken.heard(sent, false), null)
  for (const data of [{ pushToken: "a-token" }, "not json", JSON.stringify({ save: 1 }), JSON.stringify({ allowed: "yes" })])
    assert.equal(pushtoken.heard(data, true), null, JSON.stringify(data))
  assert.deepEqual(pushtoken.heard(JSON.stringify({ pushToken: "a-token" }), true), { type: "Outdated", token: "a-token" })
  for (const held of ["", 7, "x".repeat(pushtoken.MOST + 1)])
    assert.deepEqual(pushtoken.heard(JSON.stringify({ pushToken: held, allowed: false }), true), { type: "Refused", token: null }, String(held))
})
