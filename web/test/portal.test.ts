// portal's laws: only the app's own message sets the screenshot setting, a message without it leaves a page a browser's, and the
// one request a page makes reaches the shell's one method as a boolean.

import { test } from "node:test"
import assert from "node:assert/strict"

import portal from "../src/app/portal"

test("a message from the app that holds the setting says it, and any other leaves the page a browser's", () => {
  const sent = (screenshots: unknown) => JSON.stringify({ pushToken: "a-token", screenshots })
  assert.deepEqual(portal.heard(sent(true), true), { type: "Shell", screenshots: "allowed" })
  assert.deepEqual(portal.heard(sent(false), true), { type: "Shell", screenshots: "blocked" })
  for (const [data, app] of [
    [sent(true), false],
    [{ screenshots: true }, true],
    [JSON.stringify({ pushToken: "a-token" }), true],
    [sent("false"), true],
    [sent(null), true],
    ["not json", true],
  ] as const)
    assert.deepEqual(portal.heard(data, app), portal.browser, JSON.stringify(data))
})

test("a request reaches the shell's method as a boolean, and a page with no shell asks nothing", () => {
  const asked: unknown[] = []
  const page = { [portal.BRIDGE]: { allowScreenshots: (allow: unknown) => asked.push(allow) } }
  portal.ask("blocked", page)
  portal.ask("allowed", page)
  assert.deepEqual(asked, [false, true])
  portal.ask("blocked", {})
  assert.deepEqual(asked, [false, true])
})

test("a wipe asks the shell to forget, and a page with no shell asks nothing", () => {
  let forgot = 0
  portal.forget({ [portal.BRIDGE]: { forget: () => void forgot++ } })
  portal.forget({})
  portal.forget({ [portal.BRIDGE]: {} })
  assert.equal(forgot, 1)
})
