import { test } from "node:test"
import assert from "node:assert/strict"

import app from "../src/app/app"
import time from "../src/app/time"

test("who writes is heard once per change of actor, and not on a repeat or on anything else in App", () => {
  let heard = 0
  const stop = app.hear(app.actor, () => (heard += 1))
  app.dispatch({ type: "Met", me: { type: "Writes", login: "ada@example.invalid", actor: "ada" }, served: [], zone: time.UTC })
  app.dispatch({ type: "Met", me: { type: "Writes", login: "ada@example.invalid", actor: "ada" }, served: ["life"], zone: time.UTC })
  app.dispatch({ type: "Waiting", waiting: { count: 4, unplaced: {} } })
  app.dispatch({ type: "Unmet" })
  stop()
  app.dispatch({ type: "Met", me: { type: "Writes", login: "ada@example.invalid", actor: "ada" }, served: [], zone: time.UTC })
  assert.equal(heard, 2)
  app.dispatch({ type: "Unmet" })
})
