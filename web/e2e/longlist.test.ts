/**
 * A list too long to keep whole is still the one the next visit draws first: on the lines server's generated store, the
 * page is reloaded with the box out of reach and the device's objects gone, so only the kept copy can draw its rows.
 */

import assert from "node:assert/strict"

import { FORGET_COPY, PHONE, ROWS, chainLanded, everyTodo, required, shownTodos, suite, trustThisDevice } from "./harness"

const LINES_BASE = required("E2E_BASE_LINES")
const LINES_INSTANCE = required("E2E_LINES_INSTANCE")

const app = await suite("longlist", PHONE)

const COPY = `window.localStorage.getItem("suzatary.fold.life")`

app.scene("a long list is the one the next visit draws first", async () => {
  await trustThisDevice(app.page, LINES_BASE, LINES_INSTANCE)
  await app.page.navigate(`${LINES_BASE}/#/`)
  await app.page.waitFor(chainLanded("life"), { timeout: 60000 })
  await app.page.waitFor(`${COPY} !== null`)
  const left = await everyTodo(app.page)
  const size = await app.page.evaluate<number>(`${COPY}.length`)
  assert.ok(size < 350_000, `the kept copy is ${size} characters`)

  await app.page.evaluate(FORGET_COPY)
  await app.page.failRequests(["/api/", "/events"])
  try {
    await app.page.reload()
    await app.page.waitFor(`document.querySelector("${ROWS}") !== null`)
    await everyTodo(app.page)
    assert.deepEqual(await shownTodos(app.page), left)
  } finally {
    await app.page.resumeRequests()
  }
})
