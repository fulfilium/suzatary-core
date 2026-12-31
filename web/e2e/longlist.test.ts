/**
 * A list too long to keep whole is still the one the next visit draws first: on a server whose todos carry long
 * reasons, the page is reloaded with the box out of reach and the device's objects gone, so only the kept copy can draw
 * its rows.
 */

import assert from "node:assert/strict"

import { FORGET_COPY, PHONE, ROWS, chainLanded, everyTodo, required, shownTodos, suite, trustThisDevice } from "./harness"

const LONG_BASE = required("E2E_BASE_LONG")
const LONG_INSTANCE = required("E2E_LONG_INSTANCE")

const app = await suite("longlist", PHONE)

const COPY = `window.localStorage.getItem("suzatary.fold.life")`

app.scene("a long list is the one the next visit draws first", async () => {
  await trustThisDevice(app.page, LONG_BASE, LONG_INSTANCE)
  await app.page.navigate(`${LONG_BASE}/#/`)
  await app.page.waitFor(chainLanded("life"), { timeout: 60000 })
  await app.page.waitFor(`${COPY} !== null`)
  const left = (await everyTodo(app.page)).sort()

  await app.page.evaluate(FORGET_COPY)
  await app.page.failRequests(["/api/", "/events"])
  try {
    await app.page.reload()
    await app.page.waitFor(`document.querySelector("${ROWS}") !== null`)
    await everyTodo(app.page)
    // The same todos: their order comes from readings the box has yet to send.
    assert.deepEqual((await shownTodos(app.page)).sort(), left)
  } finally {
    await app.page.resumeRequests()
  }
})
