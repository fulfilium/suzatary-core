// portal's law: a wipe reaches the shell's one method, and a page with no shell asks nothing.

import { test } from "node:test"
import assert from "node:assert/strict"

import portal from "../src/app/portal"

test("a wipe asks the shell to forget, and a page with no shell asks nothing", () => {
  let forgot = 0
  portal.forget({ [portal.BRIDGE]: { forget: () => void forgot++ } })
  portal.forget({})
  portal.forget({ [portal.BRIDGE]: {} })
  assert.equal(forgot, 1)
})
