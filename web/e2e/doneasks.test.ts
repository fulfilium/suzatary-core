/**
 * Photographs of a box ask's states, and the place of what stands below a fact's and a watch's row across them. `E2E_ASKS_SWITCH` is the file the fixture
 * box reads at each pass of its executor: empty answers, `hold` leaves each ask waiting, `refuse <words>` declines it.
 * The pictures go to `$SUZATARY_SHOTS`, else a temp directory.
 */

import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"

import { PHONE, WRITE_BASE, converse, suite, PICTURES } from "./harness"

const app = await suite("doneasks")


const switchFile = process.env["E2E_ASKS_SWITCH"] ?? ""
const box = (setting: string): void => writeFileSync(switchFile, setting)

const painted = (): Promise<unknown> =>
  app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 150))))`)

/** The condition, with the tab told each time it is polled that the network is back, which makes it hand over and pull. */
const nudged = (condition: string): Promise<unknown> =>
  app.page.waitFor(`(window.dispatchEvent(new Event("online")), ${condition})`, { timeout: 60000 })

const shot = async (name: string): Promise<void> => {
  await painted()
  await app.page.screenshot(join(PICTURES, `phone-light-doneask-${name}.png`))
}

app.scene("a fact's and a receipt's Forget at rest, waiting and done before the page reads again", async () => {
  await app.resize(PHONE)
  box("")
  await converse(app.page, WRITE_BASE, "remember that I take calls after ten")
  await app.page.waitFor(`document.querySelector(".receipt .act.forget") !== null`, { timeout: 20000 })
  await shot("receipt-rest")
  const round = await app.page.evaluate<string>("location.hash")
  await app.page.click(".receipt a")
  await app.page.waitFor(`document.querySelector(".memoryfacts .prosopon-item-press:not(.prosopon-item-spent)") !== null`, { timeout: 20000 })
  await shot("fact-rest")
  // From the page's own top, as for the watch below.
  const calloutTop = (): Promise<number> => app.page.evaluate<number>(`document.querySelector(".memorypage .callout").getBoundingClientRect().top - document.querySelector(".memorypage").getBoundingClientRect().top`)
  const resting = await calloutTop()
  box("refuse No such fact.")
  await app.page.click(".memoryfacts .prosopon-item-press:not(.prosopon-item-spent)")
  await nudged(`document.querySelector(".memoryfacts")?.textContent.includes("No such fact.")`)
  await shot("fact-refused")
  box("hold")
  await app.page.click(".memoryfacts .prosopon-item-press:not(.prosopon-item-spent)")
  await app.page.waitFor(`document.querySelector(".memoryfacts")?.textContent.includes("Forgetting")`, { timeout: 20000 })
  await shot("fact-waiting")
  assert.equal(await calloutTop(), resting, "a fact on its way moves what stands below it")
  const release = await app.page.holdRequests(["/api/secretary/memory"])
  try {
    box("")
    await app.page.waitFor(`document.querySelector(".memoryfacts li") !== null && !document.querySelector(".memoryfacts").textContent.includes("Forgetting") && document.querySelector(".memoryfacts .prosopon-item-press") === null`, { timeout: 20000 })
    await shot("fact-done")
  } finally {
    await release()
  }
  await app.page.navigate(`${WRITE_BASE}/${round}`)
  await app.page.waitFor(`document.querySelector(".receipt")?.dataset.state === "forgotten"`, { timeout: 20000 })
  await shot("receipt-done")
})

app.scene("a watch's Stop watching at rest, waiting, refused and done before the watches are read again", async () => {
  await app.resize(PHONE)
  box("")
  await app.page.navigate(`${WRITE_BASE}/#/mail`)
  // "Asking the box again" stands above the switch while the page shows its cached reading; the resting height is the one after it goes.
  await app.page.waitFor(`document.querySelector(".watchlist .prosopon-item-press:not(.prosopon-item-spent)") !== null && document.querySelector(".mailpage .stale") === null`, { timeout: 20000 })
  await shot("watch-rest")
  // From the page's own top: the sync bar above the page comes and goes by itself and moves the whole page.
  const switchTop = (): Promise<number> => app.page.evaluate<number>(`document.querySelector(".facets").getBoundingClientRect().top - document.querySelector(".mailpage").getBoundingClientRect().top`)
  const resting = await switchTop()
  box("refuse The box holds no such watch.")
  await app.page.click(".watchlist .prosopon-item-press:not(.prosopon-item-spent)")
  await nudged(`document.querySelector(".watchlist")?.textContent.includes("The box holds no such watch.")`)
  await shot("watch-refused")
  assert.equal(await switchTop(), resting, "a refusal in the watch row moves the account switch")
  box("hold")
  await app.page.click(".watchlist .prosopon-item-press:not(.prosopon-item-spent)")
  await nudged(`document.querySelector(".watchlist")?.textContent.includes("Cancelling")`)
  await shot("watch-waiting")
  assert.equal(await switchTop(), resting, "a watch on its way moves the account switch")
  const release = await app.page.holdRequests(["/api/mail/watches"])
  try {
    box("")
    await nudged(`document.querySelector(".watchlist li") !== null && !document.querySelector(".watchlist").textContent.includes("Cancelling") && document.querySelector(".watchlist .prosopon-item-press") === null`)
    await shot("watch-done")
  } finally {
    await release()
  }
})
