/**
 * Photographs of a box ask's states on the controls that ask it: a watch's Cancel at rest and waiting, a fact's and a
 * receipt's Forget at rest, waiting and done before the page reads again, and a fact's Forget refused. `E2E_ASKS_SWITCH` is the file the fixture box
 * reads at each pass of its executor: empty answers, `hold` leaves each ask waiting, `refuse <words>` declines it. The
 * pictures go to `$SUZATARY_SHOTS` beside the gallery's, or else a temp directory.
 */

import { mkdirSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { PHONE, WRITE_BASE, converse, suite } from "./harness"

const app = await suite("doneasks")

const OUT = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots")
mkdirSync(OUT, { recursive: true })

const switchFile = process.env["E2E_ASKS_SWITCH"] ?? ""
const box = (setting: string): void => writeFileSync(switchFile, setting)

const painted = (): Promise<unknown> =>
  app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 150))))`)

/** The condition, with the tab told each time it is polled that the network is back, which makes it hand over and pull. */
const nudged = (condition: string): Promise<unknown> =>
  app.page.waitFor(`(window.dispatchEvent(new Event("online")), ${condition})`, { timeout: 60000 })

const shot = async (name: string): Promise<void> => {
  await painted()
  await app.page.screenshot(join(OUT, `phone-light-doneask-${name}.png`))
}

app.scene("a fact's and a receipt's Forget at rest, waiting and done before the page reads again", async () => {
  await app.resize(PHONE)
  box("")
  await converse(app.page, WRITE_BASE, "remember that I take calls after ten")
  await app.page.waitFor(`document.querySelector(".receipt .act.forget") !== null`, { timeout: 20000 })
  await shot("receipt-rest")
  const round = await app.page.evaluate<string>("location.hash")
  await app.page.click(".receipt a")
  await app.page.waitFor(`document.querySelector(".memoryfact .act.forget") !== null`, { timeout: 20000 })
  await shot("fact-rest")
  box("refuse No such fact.")
  await app.page.click(".memoryfact .act.forget")
  await nudged(`document.querySelector(".memoryfact .memorydoing .problem") !== null`)
  await shot("fact-refused")
  box("hold")
  await app.page.click(".memoryfact .act.forget")
  await app.page.waitFor(`document.querySelector(".memorydoing")?.textContent.includes("Forgetting")`, { timeout: 20000 })
  await shot("fact-waiting")
  const release = await app.page.holdRequests(["/api/secretary/memory"])
  try {
    box("")
    await app.page.waitFor(`document.querySelector(".memoryfact") !== null && document.querySelector(".memoryfact .memorydoing") === null && document.querySelector(".memoryfact .act.forget") === null`, { timeout: 20000 })
    await shot("fact-done")
  } finally {
    await release()
  }
  await app.page.navigate(`${WRITE_BASE}/${round}`)
  await app.page.waitFor(`document.querySelector(".receipt")?.dataset.state === "forgotten"`, { timeout: 20000 })
  await shot("receipt-done")
})

app.scene("a watch's Cancel at rest, waiting, refused and done before the watches are read again", async () => {
  await app.resize(PHONE)
  box("")
  // A tab that loaded a conversation first hears the box's answers; one loaded on the home page or the mail page did not.
  await converse(app.page, WRITE_BASE, "remember that I like tea")
  await app.page.evaluate(`location.hash = "#/mail"`)
  await app.page.waitFor(`document.querySelector(".watchrow .act-cancel") !== null`, { timeout: 20000 })
  await shot("watch-rest")
  box("refuse The box holds no such watch.")
  await app.page.click(".watchrow .act-cancel")
  await nudged(`document.querySelector(".watchrow .watchdoing .problem") !== null`)
  await shot("watch-refused")
  box("hold")
  await app.page.click(".watchrow .act-cancel")
  await nudged(`document.querySelector(".watchrow .watchdoing")?.textContent.includes("Cancelling")`)
  await shot("watch-waiting")
  const release = await app.page.holdRequests(["/api/mail/watches"])
  try {
    box("")
    await nudged(`document.querySelector(".watchrow") !== null && document.querySelector(".watchrow .watchdoing") === null && document.querySelector(".watchrow .act-cancel") === null`)
    await shot("watch-done")
  } finally {
    await release()
  }
})
