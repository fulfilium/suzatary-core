// pushtoken's law: only the app's own message carries a token.

import { test } from "node:test"
import assert from "node:assert/strict"

import portal from "../src/app/portal"
import pushtoken from "../src/app/pushtoken"

test("only a message with no source window and an empty origin, of the app's shape, carries a token", () => {
  const says = (allowed: boolean, token: pushtoken.Token): string => JSON.stringify({ allowed, token })
  const sent = says(true, { type: "Held", token: "a-token" })
  const window = {}
  assert.equal(portal.fromApp(null, ""), true)
  for (const [source, origin] of [
    [window, ""],
    [null, "https://elsewhere.example"],
    [window, "https://elsewhere.example"],
  ] as const)
    assert.equal(portal.fromApp(source, origin), false, `${String(source)} ${origin}`)
  assert.equal(pushtoken.heard(sent, false), null)
  for (const data of [{ token: "a-token" }, "not json", JSON.stringify({ save: 1 })])
    assert.equal(pushtoken.heard(data, true), null, JSON.stringify(data))
  for (const allowed of [true, false])
    for (const token of [{ type: "Held", token: "a-token" }, { type: "Awaited" }, { type: "Denied", e: "no answer" }] as const)
      assert.deepEqual(pushtoken.heard(says(allowed, token), true), { type: "Phone", allowed, token, version: null })
  for (const data of [{ allowed: true, pushToken: "a-token" }, { allowed: true }, { allowed: true, token: { type: "Denied" } }])
    assert.deepEqual(pushtoken.heard(JSON.stringify(data), true), { type: "Outdated" }, JSON.stringify(data))
})
