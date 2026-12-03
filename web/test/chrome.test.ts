import { test } from "node:test"
import assert from "node:assert/strict"

import app from "../src/app/app"
import time from "../src/app/time"
import type login from "../src/app/login"
import stale from "../src/shell/stale"
import chrome from "../src/shell/chrome"
import type shell from "../src/app/shell"
import excluded from "../src/stores/excluded"
import onscreen from "../src/app/store"
import { address, forAll, type Rng } from "./gen"
import type { Tab } from "../src/wire/generated/pages"

const said: chrome.SaidHeads = heads => heads.join(", ")
const left = (objects: excluded.T): excluded.Left => ({ ...excluded.UNTOLD, objects, said: "an object" })

const event = (r: Rng): app.Event =>
  r.pick<() => app.Event>([
    () => ({ type: "Push", to: address(r) }),
    () => ({ type: "Pinned", chain: r.pick(["life", "suzatary"]) }),
    () => ({ type: "Met", me: r.pick<login.Met>([{ type: "Box" }, { type: "Reads", login: "reader@example.invalid" }, { type: "Writes", login: "ada@example.invalid", actor: "ada" }]), served: r.pick([[], ["life"], ["life", "suzatary"]]), categories: [], zone: time.UTC }),
    () => ({ type: "Waiting", waiting: { count: r.int(5), unplaced: {} } }),
    () => ({ type: "More", open: r.bool() }),
    () => ({ type: "Opened" }),
    () => ({ type: "Heard", heads: r.pick([["a1"], ["a1", "b2"]]) }),
    () => ({ type: "GaveUp" }),
    () => ({ type: "Build", line: r.pick<shell.Line>([{ type: "None" }, { type: "Ready", version: "0.18.0" }]) }),
  ])()
// The desk's bar with the inbox or the secretary lit.
const bar = (lit: "inbox" | "secretary"): readonly Tab[] => [
  { label: "Inbox", href: "#/inbox", route: { type: "inbox", open: null }, part: "Bar", active: lit === "inbox" },
  { label: "Secretary", href: "#/secretary", route: { type: "secretary", refs: [], topics: [], focus: false }, part: "Bar", active: lit === "secretary" },
]
const seen = (r: Rng): Omit<chrome.Seen, "said"> => ({
  door: r.pick<chrome.Seen["door"]>([{ type: "None" }, { type: "Header", shows: {} }]),
  bar: r.pick([null, bar("inbox"), bar("secretary")]),
  fold: r.pick<() => onscreen.Fold>([
    () => onscreen.UNLOADED,
    () => ({ type: "Shown", entries: [], at: "t", by: { type: "Now", reader: { type: "Box", fetchedAt: r.int(1e9) }, heads: ["a1"], next: null, fresh: r.pick(["Fresh", "Stale"] as const) } }),
    () => ({ type: "Shown", entries: [], at: "t", by: { type: "Now", reader: { type: "Local" }, heads: ["a1"], next: null, fresh: r.pick(["Fresh", "Stale"] as const) } }),
    () => ({ type: "Shown", entries: [], at: "t", by: { type: "Cached", fetchedAt: r.int(1e9) } }),
  ])(),
  excluded: r.pick([excluded.UNTOLD, left([{ name: "a1", why: "not held", resting: ["b2"] }]), { ...excluded.UNTOLD, chains: [{ chain: "suzatary", why: "a hole" }], said: "a chain" }]),
  theme: r.pick(["auto", "light", "dark"] as const),
})
const walk = (r: Rng): app.App => r.array(r.int(30), () => event(r)).reduce(app.step, app.initial(address(r), "life"))

test("law: a drawn shell is a function of App — plain data, the same for equal Apps, whatever else the tab holds", () => {
  forAll(300, r => {
    const a = walk(r)
    const s = seen(r)
    const drawn = chrome.of(a, { ...s, said })
    assert.deepEqual(JSON.parse(JSON.stringify(drawn)), drawn, "the chrome is data: no node, no function")
    assert.deepEqual(chrome.of(structuredClone(a), { ...structuredClone(s), said }), drawn)
    for (let i = 0; i < 5; i += 1) app.dispatch(event(r))
    assert.deepEqual(chrome.of(a, { ...s, said }), drawn, "the tab's own App moving changes nothing drawn from another")
  })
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
  // A login that writes: the conversation offers no door to the secretary, so leaving for it and coming back each move
  // the door, and nothing else that did not move is painted.
  const a = app.step(app.initial("#/inbox", "life"), { type: "Met", me: { type: "Writes", login: "ada@example.invalid", actor: "ada" }, served: ["life"], categories: [], zone: time.UTC })
  const fold = { said: null, fold: onscreen.UNLOADED, excluded: excluded.UNTOLD, theme: "auto" as const, door: { type: "Header", shows: {} } as const, bar: bar("inbox") }
  const loaded: onscreen.Fold = { type: "Shown", entries: [], at: "t", by: { type: "Cached", fetchedAt: 0 } }
  paint(chrome.of(a, fold))
  paint(chrome.of(app.step(a, { type: "Waiting", waiting: { count: 0, unplaced: {} } }), fold))
  paint(chrome.of(app.step(a, { type: "Push", to: "#/secretary/default" }), { ...fold, door: { type: "None" }, bar: bar("secretary") }))
  paint(chrome.of(a, { ...fold, fold: loaded }))
  paint(chrome.of(a, { ...fold, fold: loaded, excluded: left([{ name: "a1", why: "not held", resting: [] }]) }))
  assert.deepEqual(painted, ["nav", "beside", "live", "stale", "excluded", "signing", "build", "nav", "beside", "nav", "beside", "stale", "excluded"])
})

test("the banner is down while the fold is loaded and heard, and always for this browser's own fold while the stream is up", () => {
  forAll(300, r => {
    const a = walk(r)
    const s = seen(r)
    const b = chrome.of(a, { ...s, said: null }).stale
    const f = s.fold
    const live = app.live(a)
    const local = f.type === "Shown" && f.by.type === "Now" && f.by.reader.type === "Local"
    const down = !onscreen.loaded(f) || (local ? live !== "off" : onscreen.fresh(f) && live !== "off")
    assert.equal(b.type === "Hidden", down)
    if (b.type === "Shown" && f.type === "Shown") assert.equal(b.why.type, local ? "Offline" : onscreen.fresh(f) ? "Unheard" : "Old")
  })
})

test("an act on its way raises no banner, and no banner names an object", () => {
  forAll(200, r => {
    const pending: onscreen.Fold = { type: "Shown", entries: [], at: "t", by: { type: "Now", reader: { type: "Local" }, heads: ["2f09bafc200d", "4405434d438f"], next: null, fresh: "Stale" } }
    assert.deepEqual(stale.of(r.pick(["on", "unknown"] as const), pending), { type: "Hidden" })
    const b = stale.of("off", pending)
    assert.ok(b.type === "Shown")
    assert.ok(!/[0-9a-f]{8}/.test(stale.said(b.why)), stale.said(b.why))
  })
})

test("the live line names no heads before the views module has loaded, and the module's sentence after", () => {
  const named = app.step(app.initial("#/inbox", "life"), { type: "Heard", heads: ["a1", "b2"] })
  const fold = { fold: onscreen.UNLOADED, excluded: excluded.UNTOLD, theme: "auto" as const, door: { type: "None" } as const, bar: null }
  assert.equal(chrome.of(named, { ...fold, said: null }).live.meaning, "live — connected to the chain")
  assert.equal(chrome.of(named, { ...fold, said: heads => heads.join("+") }).live.meaning, "live — heads a1+b2")
})
