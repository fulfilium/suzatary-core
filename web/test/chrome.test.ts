import { test } from "node:test"
import assert from "node:assert/strict"

import chrome from "../src/shell/chrome"
import excluded from "../src/stores/excluded"

const whole = (live: string): chrome.Chrome => ({
  nav: { tabs: [], more: { on: false, open: false, picks: [], places: [], app: [], theme: "auto" } },
  beside: { type: "None" },
  live: { className: "live", meaning: live },
  stale: { type: "Hidden" },
  excluded: excluded.UNTOLD,
  signing: { said: null },
  build: { type: "None" },
})

test("a part is painted only when its value moved", () => {
  const painted: string[] = []
  const paint = chrome.painter({
    nav: () => void painted.push("nav"),
    beside: () => void painted.push("beside"),
    live: () => void painted.push("live"),
    stale: () => void painted.push("stale"),
    excluded: () => void painted.push("excluded"),
    signing: () => void painted.push("signing"),
    build: () => void painted.push("build"),
  })
  paint(whole("connecting…"))
  assert.deepEqual(painted, ["nav", "beside", "live", "stale", "excluded", "signing", "build"], "the first draw paints every part")
  painted.length = 0
  paint(whole("connecting…"))
  assert.deepEqual(painted, [], "an equal chrome paints nothing, so a tip heard never rebuilds the nav under a finger")
  paint({ ...whole("no live updates"), stale: { type: "Shown", text: "Offline" } })
  assert.deepEqual(painted, ["live", "stale"])
})
