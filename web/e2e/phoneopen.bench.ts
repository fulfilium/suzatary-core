/**
 * Measures what a phone does on opening one todo from the list at 412 px: the requests the page and its workers make,
 * the stream connections open before and after, and the page programs running. Its first case holds the lines' skeleton
 * and not their content, and the open must ask for none; no gate runs it: `scripts/web-e2e.sh phoneopen` does, by name.
 */

import assert from "node:assert/strict"

import { BASE, openTodo, suite, ROWS } from "./harness"
import cast from "../test/cast"

const app = await suite("phoneopen", [412, 900])
const { todos } = cast.world

const QUIET_MS = 3000
const streams = (open: readonly string[]): string[] => open.filter((r) => r.includes("events"))

const opening = async (holdsContent: boolean): Promise<void> => {
  await app.page.attachWorkers()
  const journal = await app.page.journal()
  const release = holdsContent ? null : await app.page.holdRequests(["/api/stores/lines/content"])
  await app.page.navigate(`${BASE}/?holds=${holdsContent ? "all" : "skeleton"}#/`)
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 20000 })
  await new Promise((done) => setTimeout(done, QUIET_MS))
  const contentOf = (open: readonly string[]): string[] => open.filter((r) => r.includes("/lines/content"))
  const before = { content: contentOf(journal.inFlight()), streams: streams(journal.inFlight()), running: await app.page.evaluate<string>(`document.getElementById("view").dataset.running ?? "?"`) }
  const stop = await app.page.wire()
  await openTodo(app.page, todos.agents.id)
  await app.page.waitFor(`document.querySelector(".prosopon-tile .todoview .todobody") !== null`, { timeout: 20000 })
  await new Promise((done) => setTimeout(done, QUIET_MS))
  const wired = stop()
  const after = { streams: streams(journal.inFlight()), running: await app.page.evaluate<string>(`document.getElementById("view").dataset.running ?? "?"`) }
  const by = (from: string): string[] => wired.filter((w) => w.from === from).map((w) => w.url.replace(/\?.*$/, ""))
  const content = contentOf(journal.inFlight())
  // Content reads the open began: none, whatever the device held.
  const asked = content.filter((r) => !before.content.includes(r))
  if (release !== null) await release()
  assert.deepEqual(asked, [], "the open asked for no content")
  console.log(
    `phone open of one todo, ${holdsContent ? "the device holding the lines whole" : "the device holding the skeleton, not the content"}: ${JSON.stringify({
      contentHeld: content.length,
      contentAsked: asked.length,
      requests: { page: by("page").length, worker: by("worker").length },
      urls: { page: by("page"), worker: by("worker") },
      streams: { before: before.streams.length, after: after.streams.length, open: after.streams },
      programs: { before: before.running, after: after.running },
    })}`,
  )
}

// The device holding nothing first, so the first case's holds only the skeleton.
app.scene("a phone opening one todo, the device holding the skeleton, not the content", () => opening(false))
app.scene("a phone opening one todo", () => opening(true))
