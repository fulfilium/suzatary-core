// pushtoken's laws: only the app's own message carries a token, and what the page's reading takes holds its digest alone.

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

test("the page's reading takes the token as its SHA-256 digest", async () => {
  const phone = await pushtoken.app({ type: "Allowed", token: "abc" }, "App")
  assert.deepEqual(phone, { type: "Holding", digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" })
  assert.deepEqual(await pushtoken.app({ type: "Allowed", token: null }, "App"), { type: "Tokenless" })
  assert.deepEqual(await pushtoken.app(null, "Browser"), { type: "Browser" })
})
