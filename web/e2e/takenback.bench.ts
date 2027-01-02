/**
 * How long a conversation of cards the box took back takes to open: the processor time of the page's longest task and of
 * every task from the press to the page at rest, four openings, then pictures of it. No gate runs it:
 * `SUZATARY_TAKENBACK=<dir> scripts/web-e2e.sh takenback` does, by name.
 */

import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"

import { PHONE, suite, trustThisDevice } from "./harness"
import { OBSERVE, settle } from "./longtasks"
import { TASKS, heaviestOf, tasksOf } from "./trace"

const ENDED_BASE = process.env["E2E_BASE_ENDED"] ?? ""
const ENDED_INSTANCE = process.env["E2E_ENDED_INSTANCE"] ?? ""
const OUT = process.env["SUZATARY_TAKENBACK"] ?? ""
const RUNS = 4
const OPEN = "takenback:open"
const PLACED_AT_ALL = `performance.getEntriesByName("transcript:placed").length > 0`

const app = await suite("takenback", PHONE)

app.scene("a conversation of taken back cards opens, timed, and is drawn", async () => {
  await trustThisDevice(app.page, ENDED_BASE, ENDED_INSTANCE)
  const unobserve = await app.page.beforeEveryDocument(OBSERVE)
  try {
    const hash = "#/secretary/taken-back"
    // The first opening fetches the conversation, so the timed ones read what the device holds.
    await app.page.navigate(`${ENDED_BASE}/${hash}`)
    await settle(app.page, PLACED_AT_ALL, 120000)
    const runs: { longest: number; whole: number }[] = []
    for (let run = 0; run < RUNS; run += 1) {
      await app.page.navigate("about:blank")
      await app.page.navigate(`${ENDED_BASE}/#/`)
      await settle(app.page, `document.querySelector("#view") !== null`, 60000)
      const stop = await app.page.trace(TASKS)
      await app.page.evaluate(`performance.mark(${JSON.stringify(OPEN)}); location.hash = ${JSON.stringify(hash)}`)
      await settle(app.page, PLACED_AT_ALL, 120000)
      const tasks = tasksOf(await stop(), OPEN)
      runs.push({ longest: heaviestOf(tasks)?.cpuMs ?? 0, whole: tasks.reduce((sum, t) => sum + t.cpuMs, 0) })
    }
    const drawn = await app.page.evaluate<{ cards: number; height: number }>(
      `({ cards: document.querySelectorAll("#view .proposal").length, height: document.scrollingElement.scrollHeight })`,
    )
    console.log(`takenback: ${JSON.stringify({ runs, drawn })}`)
    if (OUT !== "") {
      writeFileSync(join(OUT, "times.json"), `${JSON.stringify({ runs, drawn }, null, 2)}\n`)
      await app.page.screenshot(join(OUT, "opened.png"))
    }
    assert.ok(drawn.cards > 0, "the conversation draws its cards")
  } finally {
    await unobserve()
  }
})
