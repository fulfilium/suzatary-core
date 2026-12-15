// The header's rules are the views module's. Each is held to the TypeScript that decided it before, frozen here: the
// stale banner, the unsent toast's step and the live line's words, over generated inputs, through the module the
// browser loads.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"

import rehearsal from "../src/pages/rehearsal"
import time from "../src/app/time"
import { when } from "../src/view/format"
import type { Bar, NavView, OnscreenEvent, OnscreenFold, OutboxStepped, ShellAsk, StaleBanner, StreamLink, Tab, Unsent, UnsentOutbox } from "../src/wire/generated/pages"
import { forAll, type Rng } from "./gen"

type Views = { readonly ask: (json: string) => string; readonly Onscreen: new () => { step: (e: string) => string | undefined; ask: (q: string) => string } }
const built = process.env["SUZATARY_VIEWS_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_VIEWS_WASM is unset — run scripts/web-test.sh")
const views = createRequire(import.meta.url)(`${built}/nodejs/views.js`) as Views
const ask = <A>(q: ShellAsk): A => JSON.parse(views.ask(JSON.stringify(q)))

// ---- the rules as they stood in `shell/stale.ts`, `shell/outbox.ts` and `shell/chrome.ts`, frozen ----

type Live = "unknown" | "on" | "off"
type Why = { type: "Offline" } | { type: "Unheard"; since: number } | { type: "Old"; since: number }
const HIDDEN: StaleBanner = { type: "Hidden" }
const wasLive = (l: StreamLink): Live => (l.type === "Quiet" ? "unknown" : l.type === "Off" ? "off" : "on")
const wasWhy = (live: Live, f: OnscreenFold): Why | null =>
  f.type !== "Shown"
    ? null
    : f.by.type === "Cached"
      ? { type: "Old", since: f.by.fetchedAt }
      : f.by.reader.type === "Local"
        ? live === "off" ? { type: "Offline" } : null
        : f.by.fresh === "Fresh" && live !== "off" ? null : { type: f.by.fresh === "Fresh" ? "Unheard" : "Old", since: f.by.reader.fetchedAt }
const wasSaid = (w: Why, zone: time.Zone): string =>
  w.type === "Offline"
    ? "Offline: what you see is what this device holds, and a change made elsewhere may not be here yet."
    : w.type === "Unheard"
      ? `Stale since ${when(w.since, zone)} — no live updates, so a change since then would not have reached this page.`
      : `Stale since ${when(w.since, zone)} — this is the last fold this browser saw.`
const wasBanner = (l: StreamLink, f: OnscreenFold, zone: time.Zone): StaleBanner => {
  const why = wasWhy(wasLive(l), f)
  return why === null ? HIDDEN : { type: "Shown", text: wasSaid(why, zone) }
}
const wasLine = (l: StreamLink): { className: string; meaning: string } =>
  l.type === "Quiet"
    ? { className: "live", meaning: "connecting…" }
    : l.type === "Connected"
      ? { className: "live on", meaning: "live — connected to the chain" }
      : l.type === "Named"
        ? { className: "live on", meaning: `live — heads ${l.heads.length === 0 ? "nothing" : [...l.heads.slice(0, 3).map(n => `${[...n].slice(0, 12).join("")}…`), ...(l.heads.length > 3 ? [`${l.heads.length - 3} more`] : [])].join(", ")}` }
        : { className: "live off", meaning: "no live updates" }

const wasNav = (bar: Bar, waiting: number, open: boolean, picks: readonly { name: string; here: boolean }[]): NavView => {
  const link = (t: Tab) => ({ label: t.label, href: t.href, active: t.active, count: t.route.type === "inbox" ? waiting : 0 })
  return { tabs: bar.shown.map(link), more: { on: bar.more.some(t => t.active), open, picks: picks.map(p => ({ ...p, label: p.name === "life" ? "My todos" : p.name })), places: bar.more.filter(t => t.part === "Places").map(link), app: bar.more.filter(t => t.part === "App").map(link), theme: "auto" } }
}

const LATE_MS = 5000
type Was = { readonly since: ReadonlyMap<string, number>; readonly told: ReadonlyMap<string, Unsent> }
type WasSaid = { readonly type: "Quiet" } | { readonly type: "Said"; readonly text: string; readonly about: { readonly type: "Refused"; readonly todo: string } | { readonly type: "Several" } }
const plural = (n: number, one: string, many: string): string => (n === 1 ? one : many.replace("#", String(n)))
const sentence = (refused: number, trust: number, late: number): string =>
  [
    refused === 0 ? "" : plural(refused, "A change was refused. Open its todo to see why.", "# changes were refused. Open their todos to see why."),
    trust === 0 ? "" : plural(trust, "A change waits for this device to be trusted, in Settings.", "# changes wait for this device to be trusted, in Settings."),
    late === 0 ? "" : plural(late, "A change is still on its way. It goes through once the connection is back.", "# changes are still on their way. They go through once the connection is back."),
  ].filter(s => s !== "").join(" ")
const wasStep = (t: Was, unsent: ReadonlyMap<string, Unsent>, now: number): { t: Was; said: WasSaid; next: number } => {
  const since = new Map([...unsent].filter(([, u]) => u === "Sending").map(([k]): [string, number] => [k, t.since.get(k) ?? now]))
  const due = [...unsent].filter(([k, u]) => t.told.get(k) !== u && (u !== "Sending" || now - (since.get(k) ?? now) >= LATE_MS))
  const told = new Map([...t.told].filter(([k, u]) => unsent.get(k) === u))
  for (const [k, u] of due) told.set(k, u)
  const count = (u: Unsent): number => due.filter(([, v]) => v === u).length
  const [only, ...rest] = due
  const said: WasSaid =
    due.length === 0
      ? { type: "Quiet" }
      : { type: "Said", text: sentence(count("Refused"), count("AwaitingTrust"), count("Sending")), about: only !== undefined && rest.length === 0 && only[1] === "Refused" ? { type: "Refused", todo: only[0] } : { type: "Several" } }
  const next = Math.min(...[...since].filter(([k]) => unsent.get(k) === "Sending" && told.get(k) !== "Sending").map(([, at]) => at + LATE_MS))
  return { t: { since, told }, said, next }
}

// ---- generated inputs ----

const ZONES: readonly time.Zone[] = ["UTC", "Europe/London", "America/New_York", "Pacific/Chatham"].map(name => ({ name }))
const AT = "2026-05-01T08:30:00Z"
const instant = (r: Rng): number => (r.bool(0.1) ? 0 : Date.now() - r.int(3 * 365 * 86_400_000))
const link = (r: Rng): StreamLink =>
  r.pick<() => StreamLink>([
    () => ({ type: "Quiet" }),
    () => ({ type: "Connected" }),
    () => ({ type: "Named", heads: r.array(r.int(6), () => r.string("0123456789abcdef", 1 + r.int(20))) }),
    () => ({ type: "Off" }),
  ])()
const events = (r: Rng): readonly OnscreenEvent[] => {
  const local: OnscreenEvent = { type: "Local", entries: [], at: AT, next: null, heads: ["a1"], fresh: r.pick(["Fresh", "Stale"] as const), order: "Unknown" }
  const cached: OnscreenEvent = { type: "Cached", fold: { at: AT, fetchedAt: instant(r), entries: [] } }
  const boxed: OnscreenEvent = { type: "Box", payload: { at: AT, heads: ["a1"], read: {}, entries: [], failed: [], next: null }, fetchedAt: instant(r), order: "Unknown" }
  return r.pick<readonly OnscreenEvent[]>([[], [local], [cached], [boxed], [boxed, { type: "Stale" }]])
}
const stepped = (events: readonly OnscreenEvent[]): { readonly machine: InstanceType<Views["Onscreen"]>; readonly fold: OnscreenFold } => {
  const machine = new views.Onscreen()
  let fold: OnscreenFold = { type: "Unloaded" }
  for (const e of events) {
    const moved = machine.step(JSON.stringify(e))
    if (moved !== undefined) fold = JSON.parse(moved)
  }
  return { machine, fold }
}

const STATES: readonly Unsent[] = ["Sending", "AwaitingTrust", "Refused"]
const TODOS = ["a", "b", "c"]
const unsentOf = (r: Rng): Map<string, Unsent> => new Map(TODOS.filter(() => r.bool(0.7)).map((k): [string, Unsent] => [k, r.pick(STATES)]))
const askOutbox = (outbox: UnsentOutbox, unsent: ReadonlyMap<string, Unsent>, now: number): OutboxStepped =>
  ask({ type: "Outbox", outbox, unsent: Object.fromEntries(unsent), now })
const EMPTY: UnsentOutbox = { since: {}, told: {} }

// The count the law runs at: the committed one is what the suite can afford; 20,000 was run once before this change
// was ready, since a script of steps can pass thousands of cases and fail on an order it rarely draws.
const CASES = Number(process.env["SUZATARY_HEADER_CASES"] ?? 300)

test("law: the stale banner, in every zone, says what the TypeScript that decided it said", () => {
  forAll(CASES, r => {
    const { machine, fold: now } = stepped(events(r))
    const l = link(r)
    const zone = r.pick(ZONES)
    const offsets = [...rehearsal.offsetsOf(zone)]
    const banner = JSON.parse(machine.ask(JSON.stringify({ type: "Banner", link: l, offsets }))) as StaleBanner
    assert.deepEqual(banner, wasBanner(l, now, zone), JSON.stringify({ l, now, zone: zone.name }))
  })
})

test("law: the outbox's step says, remembers and wakes as the TypeScript did, whatever the walk", () => {
  forAll(CASES, r => {
    let was: Was = { since: new Map(), told: new Map() }
    let held = EMPTY
    for (let now = 0; now < 40; now += 1 + r.int(3)) {
      const unsent = unsentOf(r)
      const at = now * 1000 + r.int(1000)
      const old = wasStep(was, unsent, at)
      const out = askOutbox(held, unsent, at)
      assert.deepEqual(out.said, old.said, `said at ${at}`)
      assert.deepEqual(new Map(Object.entries(out.outbox.told)), old.t.told, "what was told")
      assert.deepEqual(new Map(Object.entries(out.outbox.since)), old.t.since, "when each was first seen")
      assert.deepEqual(out.next, Number.isFinite(old.next) ? { type: "At", ms: old.next, exact: true } : { type: "Never" }, "the next wake")
      was = old.t
      held = out.outbox
    }
  })
})

test("law: a todo is told of a state at most once while it stands in it, and no line names an object", () => {
  forAll(CASES, r => {
    let held = EMPTY
    let was = new Map<string, Unsent>()
    const told = new Map<string, number>()
    for (let now = 0; now < 40; now += 1) {
      const unsent = unsentOf(r)
      for (const k of TODOS) if (unsent.get(k) !== was.get(k)) told.set(k, 0)
      const out = askOutbox(held, unsent, now * 1000)
      for (const [k, u] of Object.entries(out.outbox.told)) if (held.told[k] !== u) told.set(k, (told.get(k) ?? 0) + 1)
      if (out.said.type === "Said") assert.ok(!/[0-9a-f]{8}/.test(out.said.text), out.said.text)
      for (const [k, n] of told) assert.ok(n <= 1, `${k} told ${n} times`)
      held = out.outbox
      was = unsent
    }
  })
})

test("an act on its way is said only once it is late, and an act taken before then says nothing", () => {
  const sending = new Map<string, Unsent>([["pack-bags", "Sending"]])
  const early = askOutbox(EMPTY, sending, 0)
  assert.deepEqual(early.said, { type: "Quiet" })
  assert.deepEqual(early.next, { type: "At", ms: LATE_MS, exact: true })
  assert.deepEqual(askOutbox(early.outbox, new Map(), 1000).said, { type: "Quiet" }, "taken in time")
  const late = askOutbox(early.outbox, sending, LATE_MS)
  assert.equal(late.said.type === "Said" && late.said.about.type, "Several")
  assert.deepEqual(late.next, { type: "Never" }, "nothing left to wait for once said")
})

test("law: the live line says what it said, and the heads it names are the sentence's", () => {
  forAll(CASES, r => {
    const l = link(r)
    const header = ask<{ live: unknown }>({ type: "Header", bar: { shown: [], more: [] }, standing: { waiting: 0, picks: [], open: false, theme: "auto" }, link: l })
    assert.deepEqual(header.live, wasLine(l))
  })
})

test("law: the bar and the More sheet are drawn from the desk's tabs as they were", () => {
  forAll(CASES, r => {
    const tab = (): Tab => {
      const route = r.pick<Tab["route"]>([{ type: "inbox", open: null }, { type: "settings", at: { type: "Top" } }, { type: "about" }])
      return { label: r.string("abcdefg", 1 + r.int(8)), href: `#/${route.type}`, route, part: r.pick(["Places", "App"] as const), active: r.bool(0.2) }
    }
    const bar: Bar = { shown: r.array(1 + r.int(5), tab), more: r.array(r.int(5), tab) }
    const [waiting, open] = [r.int(5), r.bool()]
    const picks = r.array(r.int(3), () => ({ name: r.pick(["life", "suzatary"]), here: r.bool() }))
    const header = ask<{ nav: NavView }>({ type: "Header", bar, standing: { waiting, picks, open, theme: "auto" }, link: { type: "Quiet" } })
    assert.deepEqual(header.nav, wasNav(bar, waiting, open, picks))
  })
})

test("/api/me is parsed once: no login is this box's own node, a login with no actor reads, one with an actor writes", () => {
  const login = (login: string, actor: string | null) => ask({ type: "Login", login, actor })
  assert.deepEqual(login("", null), { type: "Box" })
  assert.deepEqual(login("", "ada"), { type: "Box" }, "the box's node never writes, whatever an answer claims")
  assert.deepEqual(login("reader@example.invalid", null), { type: "Reads", login: "reader@example.invalid" })
  assert.deepEqual(login("ada@example.invalid", "ada"), { type: "Writes", login: "ada@example.invalid", actor: "ada" })
})
