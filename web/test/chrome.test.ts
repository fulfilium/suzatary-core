import { test } from "node:test"
import assert from "node:assert/strict"

import chrome from "../src/shell/chrome"

const whole = (waiting: number): chrome.Chrome => ({
  nav: { tabs: [{ label: "Inbox", href: "#/inbox", stands: "Away", count: waiting }], more: { on: false, open: false, picks: [], places: [], app: [], theme: "auto" } },
  stale: { type: "Hidden" },
})

test("a part is painted only when its value moved", () => {
  const painted: string[] = []
  const paint = chrome.painter({
    nav: () => void painted.push("nav"),
    stale: () => void painted.push("stale"),
  })
  paint(whole(0))
  assert.deepEqual(painted, ["nav", "stale"], "the first draw paints every part")
  painted.length = 0
  paint(whole(0))
  assert.deepEqual(painted, [], "an equal chrome paints nothing, so a tip heard never rebuilds the nav under a finger")
  paint({ ...whole(0), stale: { type: "Shown", text: "Offline" } })
  assert.deepEqual(painted, ["stale"])
})
