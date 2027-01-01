/**
 * A list too long to keep whole is still the one the next visit draws first, in the order it was left: on a server
 * whose todos carry long reasons and serve goals, the page is reloaded with the box out of reach and the device's
 * objects gone, so only the kept copy can draw its rows.
 */

import assert from "node:assert/strict"

import { FORGET_COPY, PHONE, ROWS, chainLanded, everyTodo, required, shownTodos, suite, trustThisDevice } from "./harness"

const LONG_BASE = required("E2E_BASE_LONG")
const LONG_INSTANCE = required("E2E_LONG_INSTANCE")

const app = await suite("longlist", PHONE)

const COPY = `window.localStorage.getItem("suzatary.fold.life")`

// The first five actions as drawn: each its todo, with the lines under it that say what it does for its goals.
const FIRST = `[...document.querySelectorAll("${ROWS}")].slice(0, 5).map((row) => [
  row.querySelector(".prosopon-unfolds-title").getAttribute("data-todo"),
  ...[...row.querySelectorAll(".goalline")].map((line) => line.textContent),
])`

app.scene("a long list is the one the next visit draws first", async () => {
  await trustThisDevice(app.page, LONG_BASE, LONG_INSTANCE)
  await app.page.navigate(`${LONG_BASE}/#/`)
  await app.page.waitFor(chainLanded("life"), { timeout: 60000 })
  await app.page.waitFor(`${COPY} !== null`)
  // Each of the five has its goal lines, so the prices and works have arrived.
  await app.page.waitFor(`(() => { const rows = ${FIRST}; return rows.length === 5 && rows.every((row) => row.length > 1) })()`)
  const first = await app.page.evaluate<string[][]>(FIRST)
  const left = (await everyTodo(app.page)).sort()

  await app.page.evaluate(FORGET_COPY)
  await app.page.failRequests(["/api/", "/events"])
  try {
    await app.page.reload()
    await app.page.waitFor(`document.querySelector("${ROWS}") !== null`)
    assert.deepEqual(await app.page.evaluate<string[][]>(FIRST), first)
    await everyTodo(app.page)
    assert.deepEqual((await shownTodos(app.page)).sort(), left)
  } finally {
    await app.page.resumeRequests()
  }
})
