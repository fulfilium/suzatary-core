// The header's rules are the views module's. Each is held to the TypeScript that decided it before, frozen here: the
// stale banner and the live line's words, over generated inputs, through the module the
// browser loads.

import { test } from "node:test"
import assert from "node:assert/strict"

import rehearsal from "../src/pages/rehearsal"
import time from "../src/app/time"
import type { Bar, Held, NavView, OnscreenEvent, OnscreenFold, OutboxAsk, OutboxStepped, ShellAsk, StaleBanner, StreamLink, Tab, UnsentOutbox } from "../src/wire/generated/pages"
import { required } from "./built"
import { authoredAs, entry, forAll, type Rng } from "./gen"
import { minute } from "./zones"

type Views = { readonly ask: (json: string) => string; readonly Onscreen: new () => { step: (e: string) => string | undefined; ask: (q: string) => string } }
const views = required("SUZATARY_VIEWS_WASM", "views") as Views
const ask = <A>(q: ShellAsk): A => JSON.parse(views.ask(JSON.stringify(q)))

// ---- the rules as they stood in `shell/stale.ts`, `shell/outbox.ts` and `shell/chrome.ts`, frozen ----

type Live = "unknown" | "on" | "off"
type Why = { type: "Offline" } | { type: "Unheard"; since: number } | { type: "Old"; since: number }
const when = (ms: number, zone: time.Zone): string => {
  if (ms === 0) return "an unknown time"
  const [d, hm] = minute(zone, ms).split(" ")
  return `${hm ?? ""} on ${d ?? ""}`
}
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
  const local: OnscreenEvent = { type: "Local", entries: [], at: AT, next: null, heads: ["a1"], fresh: r.pick(["Fresh", "Stale"] as const), order: "Unknown", writes: { read: {}, waiting: [], refused: [] } }
  const cached: OnscreenEvent = { type: "Cached", fold: { at: AT, fetchedAt: instant(r), entries: [] } }
  const boxed: OnscreenEvent = { type: "Box", chain: "life", payload: { at: AT, read: { life: ["a1"] }, entries: [], failed: [], next: null }, fetchedAt: instant(r), order: "Unknown" }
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

const NAMES = ["a", "b", "c"]
const STANDINGS: readonly Held["standing"][] = [{ type: "Sending" }, { type: "AwaitingTrust" }, { type: "Refused", why: "no" }, { type: "Kept" }, { type: "AwaitingCopy" }, { type: "Unmade" }, { type: "Unwritable", why: "no", typed: ["w"] }]
const going = (h: Held): boolean => h.standing.type === "Sending" || h.standing.type === "Kept" || h.standing.type === "AwaitingCopy"
const heldOf = (r: Rng): Held[] => NAMES.filter(() => r.bool(0.7)).map((name): Held => ({ store: r.pick<Held["store"]>([{ type: "Lines" }, { type: "Inbox" }, { type: "Chain", chain: "life", todo: "x" }, { type: "NewTodo", body: "x" }]), name, standing: r.pick(STANDINGS) }))
const askOutbox = (outbox: UnsentOutbox, held: Held[], now: number, rows: OutboxAsk["rows"] = []): OutboxStepped => ask({ type: "Outbox", outbox, held, chain: "life", rows, now })
const EMPTY: UnsentOutbox = { since: {} }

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

test("law: the outbox marks a write on its way once it is late and any other at once, counting exactly what it marks", () => {
  forAll(CASES, r => {
    let state = EMPTY
    const first = new Map<string, number>()
    for (let now = 0; now < 40; now += 1 + r.int(3)) {
      const held = heldOf(r)
      const at = now * 1000 + r.int(1000)
      for (const k of [...first.keys()]) if (!held.some(h => h.name === k && going(h))) first.delete(k)
      for (const h of held) if (going(h) && !first.has(h.name)) first.set(h.name, at)
      const out = askOutbox(state, held, at)
      const marked = held.filter(h => !(h.store.type === "Chain" && h.standing.type === "Refused"))
      const shown = marked.filter(h => !going(h) || at - (first.get(h.name) ?? at) >= LATE_MS)
      assert.equal(out.mark.type === "Clear", shown.length === 0, `mark at ${at}`)
      if (out.mark.type === "Held") {
        const refused = shown.filter(h => h.standing.type === "Refused").length
        const unwritten = shown.filter(h => h.standing.type === "Unwritable").length
        const said = [[shown.length - refused - unwritten, "not sent yet"], [unwritten, "could not be written"], [refused, "refused"]].filter(([n]) => n !== 0).map(([n, w]) => `${n} ${w}`).join(", ")
        assert.equal(out.mark.said, said)
        assert.equal(out.mark.entries.length, shown.length)
      }
      assert.deepEqual(out.late, shown.filter(going).map(h => h.name))
      state = out.outbox
    }
  })
})

test("a write on its way is marked only once it is late, and one the box takes before then says nothing", () => {
  const sending: Held[] = [{ store: { type: "Lines" }, name: "a", standing: { type: "Sending" } }]
  const early = askOutbox(EMPTY, sending, 0)
  assert.deepEqual(early.mark, { type: "Clear" })
  assert.deepEqual(early.next, { type: "At", ms: LATE_MS, exact: true })
  assert.deepEqual(askOutbox(early.outbox, [], 1000).mark, { type: "Clear" }, "taken in time")
  const late = askOutbox(early.outbox, sending, LATE_MS)
  assert.deepEqual(late.next, { type: "Never" }, "nothing left to wait for once marked")
  assert.equal(late.mark.type === "Held" ? late.mark.said : "", "1 not sent yet")
})

test("a refused write is marked at once as refused, in the box's words; a refused todo act is left to the left-out panel", () => {
  const refused: Held[] = [{ store: { type: "Inbox" }, name: "a", standing: { type: "Refused", why: "no" } }]
  const out = askOutbox(EMPTY, refused, 0)
  assert.deepEqual(out.mark, { type: "Held", said: "1 refused", entries: [{ words: "Your answer to a card: the box refused it: no.", href: "#/inbox", typed: [], let_go: null }] })
  const act: Held[] = [{ store: { type: "Chain", chain: "life", todo: "pack-bags" }, name: "b", standing: { type: "Refused", why: "no" } }]
  assert.deepEqual(askOutbox(EMPTY, act, 0).mark, { type: "Clear" })
})

test("a change that waits for its list's first copy says so, and only once it has waited", () => {
  const held: Held[] = [{ store: { type: "Chain", chain: "life", todo: "packbags" }, name: "a", standing: { type: "AwaitingCopy" } }]
  assert.deepEqual(askOutbox(EMPTY, held, 0).mark, { type: "Clear" })
  const late = askOutbox({ since: { a: 0 } }, held, 1e9).mark
  assert.equal(late.type === "Held" ? late.entries[0]!.words : "", "A change to “packbags”: waits for the first copy from the box.")
})

test("a change is named by its todo's title where the tab shows that todo, and by the id for a todo of another chain", () => {
  forAll(100, r => {
    const row = entry(r)
    const titled = { ...row, authored: authoredAs({ kind: "decision" }, "Pack the bags") }
    const wordsIn = (chain: string): string => {
      const mark = askOutbox(EMPTY, [{ store: { type: "Chain", chain, todo: row.todo }, name: "a", standing: { type: "AwaitingTrust" } }], 0, [titled]).mark
      return mark.type === "Held" ? mark.entries[0]!.words.split(":")[0]! : ""
    }
    assert.equal(wordsIn("life"), "A change to “Pack the bags”")
    assert.equal(wordsIn("upkeep"), `A change to “${row.todo}”`)
  })
})

test("a change its list does not take is marked at once with why, the words typed for it and a way to let it go", () => {
  const held: Held[] = [{ store: { type: "NewTodo", body: "Pack" }, name: "a", standing: { type: "Unwritable", why: "too long", typed: ["Pack", "The blue one"] } }]
  assert.deepEqual(askOutbox(EMPTY, held, 0).mark, {
    type: "Held",
    said: "1 could not be written",
    entries: [{ words: "A new todo “Pack”: this device could not write it: too long.", href: "#/", typed: ["Pack", "The blue one"], let_go: "a" }],
  })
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
