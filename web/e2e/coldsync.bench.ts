/**
 * Measures a new device's first load of the conversations on the lines server's generated store over Lighthouse's
 * Fast 4G (`SUZATARY_COLDSYNC_NET=none` for the box's own speed): every request the page and its workers make, the
 * worker's measures and marks, and how many pulled bytes the first screen's conversations rest on, until the stream's
 * first round is drawn (or, with `SUZATARY_COLDSYNC_PAGE=conversations`, every row of the list shows its words, or
 * with `inbox`, the Inbox is drawn, its first card and its last dated beside it) and until no read of the box's API
 * is left open. Each pass then opens the page again, on the store the first opening kept, and times that draw and
 * first card and its requests too; for the Inbox it then answers one card at the box's terminal while the page is open,
 * and records what that one change costs on the wire. No gate runs it: `SUZATARY_COLDSYNC=<file> scripts/web-e2e.sh coldsync` does, by name, and writes
 * each pass's record and table to `<file>`; `SUZATARY_LINES_RATE` slows the page's CPU,
 * `SUZATARY_E2E_PROPOSING=40` files the Inbox's cards in that many conversations, and
 * `SUZATARY_COLDSYNC_TABS=2` loads a second tab of the device beside the measured one, at the same instant.
 *
 * Size the pieces to the link, or fetch the skeleton by conversation, only when this bench shows that the first piece
 * takes more than a tenth of the time to the first draw, or that the list is complete more than two seconds after the
 * stream ends.
 */

import assert from "node:assert/strict"
import { readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"

import type { Conditions, Page, Wired } from "./cdp"
import { FAST_4G, PHONE, STEP_MS, WORKER_MARKS, atTheTerminal, suite, trustThisDevice, FORGET_DEVICE } from "./harness"
import { BULK } from "./longtasks"

const LINES_BASE = process.env["E2E_BASE_LINES"] ?? ""
const LINES_INSTANCE = process.env["E2E_LINES_INSTANCE"] ?? ""
const OUT = process.env["SUZATARY_COLDSYNC"] ?? ""
const PASSES = Number(process.env["SUZATARY_COLDSYNC_PASSES"] ?? "1")
// The page's CPU slowed this many times, as `bigstore.test.ts` slows it.
const RATE = Number(process.env["SUZATARY_LINES_RATE"] ?? "1")
// How many tabs of the device load at once; the first is measured.
const TABS = Number(process.env["SUZATARY_COLDSYNC_TABS"] ?? "1")
const NET: Conditions | null = process.env["SUZATARY_COLDSYNC_NET"] === "none" ? null : FAST_4G
const PAGE = ((p: string | undefined): "conversations" | "inbox" | "secretary" => (p === "conversations" || p === "inbox" ? p : "secretary"))(process.env["SUZATARY_COLDSYNC_PAGE"])
// What the page draws first: the stream's first round, or every row of the list with its words.
const ROW = `document.querySelectorAll(".chatsections .chatrow")`
const LIST = `(${ROW}.length > 1 && document.querySelector(".chatsections .chatrow.unheld") === null)`
const SEARCH = process.env["SUZATARY_COLDSYNC_SEARCH"] ?? ""
// A search's answer replaces the list: its first answer drawn, whatever it covered.
const FOUND = `(document.querySelector(".chathit, .chatbody .chatsaid, .chatbody .empty") !== null)`
// The Inbox is drawn once its title shows and nothing waits.
const INBOX = `(document.querySelector("#view .pagetitle") !== null && document.querySelector("#view .pagewaiting") === null)`
const CARDS = `document.querySelectorAll(".proposals > *").length`
const MEASURED = SEARCH !== "" ? FOUND : PAGE === "conversations" ? LIST : PAGE === "inbox" ? INBOX : BULK

const app = await suite("coldsync", PHONE)

// The lines server's log (`scripts/e2e-servers.sh`'s `launch`), where each skeleton piece logs its parts' times.
const BOX_LOG = join(dirname(dirname(LINES_INSTANCE)), "lines.log")
const logged = (): string => readFileSync(BOX_LOG, "utf8")
const piecesSince = (from: number): string[] =>
  logged()
    .slice(from)
    .split("\n")
    .filter((l) => l.includes("skeleton piece"))
    .map((l) => l.replace(/^.*?skeleton piece/, "skeleton piece").replace(/\u001b\[[0-9;]*m/g, ""))

const route = (url: string): string => {
  const path = url.split("?")[0] ?? url
  if (path.startsWith("/api/stores/lines/skeleton")) return "lines skeleton"
  if (path.startsWith("/api/stores/lines/content")) return "lines content"
  const store = /^\/api\/stores\/([^/]+)\/objects/.exec(path)
  if (store !== null) return `${store[1]} objects`
  if (/^\/api\/[^/]+\/(skeleton|content)/.test(path)) return "chain skeleton"
  if (path === "/api/secretary/drawn") return "cards drawn"
  if (path.startsWith("/api/")) return `other: ${path.replace(/[0-9a-f]{64}/g, "<hash>")}`
  return "shell"
}

const drawnRequests = (wired: readonly Wired[]): number => wired.filter((w) => route(w.url) === "cards drawn").length

// Requests by route: how many, their bytes, the time from the first sent to the last ended, the sum of each one's own
// time, and the most out at once.
type Route = {
  readonly requests: number
  readonly bytes: number
  readonly decoded: number
  readonly spanMs: number
  readonly wireMs: number
  readonly mostAtOnce: number
  readonly beforeDraw: number
  readonly bytesBeforeDraw: number
  // The objects the requests named by `hashes`, all and those ended before the draw.
  readonly objects: number
  readonly objectsBeforeDraw: number
}
const named = (url: string): number => (new URL(url, "http://x").searchParams.get("hashes") ?? "").split(",").filter((h) => h !== "").length
const routes = (wired: readonly Wired[], drawnAt: number): Record<string, Route> => {
  const by = new Map<string, Wired[]>()
  for (const w of wired) by.set(route(w.url), [...(by.get(route(w.url)) ?? []), w])
  return Object.fromEntries(
    [...by].map(([name, ws]) => {
      const edges = ws.flatMap((w) => [[w.sent, 1] as const, [w.ended, -1] as const]).sort((a, b) => a[0] - b[0] || a[1] - b[1])
      let out = 0
      let most = 0
      for (const [, d] of edges) most = Math.max(most, (out += d))
      const before = ws.filter((w) => w.ended <= drawnAt)
      return [
        name,
        {
          requests: ws.length,
          bytes: ws.reduce((k, w) => k + w.bytes, 0),
          decoded: ws.reduce((k, w) => k + w.decoded, 0),
          spanMs: Math.round(Math.max(...ws.map((w) => w.ended)) - Math.min(...ws.map((w) => w.sent))),
          wireMs: Math.round(ws.reduce((k, w) => k + (w.ended - w.sent), 0)),
          mostAtOnce: most,
          beforeDraw: before.length,
          bytesBeforeDraw: before.reduce((k, w) => k + w.bytes, 0),
          objects: ws.reduce((k, w) => k + named(w.url), 0),
          objectsBeforeDraw: before.reduce((k, w) => k + named(w.url), 0),
        },
      ]
    }),
  )
}

// In every worker before its own script: its measures summed by name as they are taken, since a tab keeps only the
// latest of each name (`measure.KEPT`); read back as \`self.__summed\`.
const SUMMED = `(() => {
  const by = (self.__summed = {})
  new PerformanceObserver((list) => {
    for (const m of list.getEntries()) {
      const b = (by[m.name] ??= { count: 0, ms: 0, bytes: 0 })
      b.count += 1
      b.ms += m.duration
      b.bytes += m.detail !== null && typeof m.detail === "object" && typeof m.detail.bytes === "number" ? m.detail.bytes : 0
    }
  }).observe({ type: "measure" })
})()`
const MEASURES = `({ origin: performance.timeOrigin, by: self.__summed })`
type Measures = { readonly origin: number; readonly by: Record<string, { count: number; ms: number; bytes: number }> }

// The conversations the stream drew rounds of, by their links.
const DRAWN = `[...new Set([...document.querySelectorAll(".streamround .streammeta a")].map((a) => decodeURIComponent(/secretary\\/([^/?#&@]+)/.exec(a.getAttribute("href"))?.[1] ?? "")))]`

const SKELETON = `(async () => {
  const nodes = []
  for (let since = ""; ; ) {
    const a = await fetch("/api/stores/lines/skeleton" + (since === "" ? "" : "?since=" + since)).then((r) => r.json())
    for (const n of a.nodes) {
      const json = JSON.stringify(n)
      nodes.push({ conversation: n.header.conversation ?? "", json: json.length, names: (json.match(/[0-9a-f]{64}/g) ?? []).length * 66, size: n.size })
    }
    if (a.rest === 0) return nodes
    since = a.frontier.digest
  }
})()`
// A node's bytes as JSON, those of the names it holds (its own, its parents', its keys'), and its content's size.
type Node = { readonly conversation: string; readonly json: number; readonly names: number; readonly size: number }

// Written into every document before its scripts: when the first row and what the bench measures are drawn, and the
// last instant a row waited for its words.
const DRAWN_AT = `(() => {
  const asks = (window.__asks = {})
  new PerformanceObserver((list) => {
    for (const m of list.getEntries()) if (m.name.startsWith("ask:") || m.name.endsWith(":batched")) asks[m.name] = (asks[m.name] ?? 0) + 1
  }).observe({ type: "measure" })
  const tick = () => {
    if (window.__rowAt === undefined && ${ROW}.length > 1) window.__rowAt = performance.now()
    const cards = ${CARDS}
    if (cards > 0) window.__cardAt ??= performance.now()
    if (cards !== (window.__cards?.count ?? 0)) window.__cards = { count: cards, at: performance.now() }
    if (window.__drawnAt === undefined && ${MEASURED}) window.__drawnAt = performance.now()
    if (document.querySelector(".chatsections .chatrow.unheld") !== null) window.__unheldAt = performance.now()
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
})()`

// The device's store deleted, from a file of the origin so no page of the app holds it open.
const forget = async (): Promise<void> => {
  await app.page.navigate(`${LINES_BASE}/manifest.webmanifest`)
  await app.page.evaluate(FORGET_DEVICE)
}

const QUIET_MS = 5000
// A read of the box's API that ends: the events and the presence stay open, or come again, as long as the page does.
const ends = (url: string): boolean => url.startsWith("/api/") && !url.endsWith("/events") && !url.endsWith("/presence")
const reads = (open: readonly string[]): string[] => open.filter((r) => ends(r.slice(r.indexOf(" ") + 1)))

type Pass = {
  readonly page: string
  // The list's first row beside the pinned one, where the page drew one before the measure; the last instant a row
  // waited for its words; and when the skeleton's last piece came.
  readonly rowMs: number | null
  readonly unheldMs: number | null
  readonly skeletonMs: number
  // The page's readings of the list and of a search until the cold load ended.
  readonly asks: Record<string, number>
  readonly drawnMs: number
  // The Inbox's first card, and the last instant the number of its cards changed.
  readonly cardMs: number | null
  // The same two for the page opened again on what the first opening kept.
  readonly again: { readonly drawnMs: number; readonly cardMs: number | null }
  readonly againRoutes: Record<string, Route>
  // What went over the wire when one card was answered elsewhere while the Inbox was open.
  readonly oneCard: Record<string, Route> | null
  // The requests for drawn cards each opening sent.
  readonly cardRequests: { readonly first: number; readonly again: number }
  readonly cards: { readonly count: number; readonly at: number } | null
  readonly endedMs: number
  readonly routes: Record<string, Route>
  readonly worker: Measures["by"]
  readonly marks: Record<string, number>
  readonly protocols: readonly string[]
  readonly box: readonly string[]
  readonly waterfall: readonly (readonly [string, number, number, number])[]
  readonly firstScreen: { readonly conversations: number; readonly of: number; readonly skeletonBytes: number; readonly nameBytes: number; readonly skeletonOfDrawn: number; readonly contentBytes: number; readonly contentOfDrawn: number }
}

const pass = async (n: number, others: readonly Page[]): Promise<Pass> => {
  await trustThisDevice(app.page, LINES_BASE, LINES_INSTANCE)
  await app.page.attachWorkers()
  await app.page.network(NET)
  const journal = await app.page.journal()
  const stop = await app.page.wire()
  const from = logged().length
  try {
    const loaded = Promise.all(others.map((o) => o.navigate(`${LINES_BASE}/?cold${n}#/${PAGE}`)))
    await app.page.navigate(`${LINES_BASE}/?cold${n}#/${PAGE}`)
    await loaded
    if (SEARCH !== "") {
      await app.page.waitFor(`window.__rowAt !== undefined && document.querySelector("#chatsearch") !== null`, { timeout: STEP_MS })
      await app.page.type("#chatsearch", SEARCH)
    }
    await app.page.waitFor(`window.__drawnAt !== undefined`, { timeout: STEP_MS })
    const origin = await app.page.evaluate<number>(`performance.timeOrigin`)
    const drawnAt = origin + (await app.page.evaluate<number>(`window.__drawnAt`))
    const rowAt = await app.page.evaluate<number | null>(`window.__rowAt ?? null`)
    const unheldAt = await app.page.evaluate<number | null>(`window.__unheldAt ?? null`)
    // Ended once no read of the box's API is out for `QUIET_MS`: a prefetch sends its answers one after another.
    const ended = async (): Promise<void> => {
      const deadline = Date.now() + STEP_MS
      for (let quietSince = Date.now(); Date.now() - quietSince < QUIET_MS && Date.now() < deadline; ) {
        if (reads(journal.inFlight()).length > 0) quietSince = Date.now()
        await new Promise((done) => setTimeout(done, 100))
      }
      assert.deepEqual(reads(journal.inFlight()), [], "the load ended")
    }
    await ended()
    const wired = stop()
    const cardMs = await app.page.evaluate<number | null>(`window.__cardAt === undefined ? null : Math.round(window.__cardAt)`)
    const cards = await app.page.evaluate<Pass["cards"]>(`window.__cards === undefined ? null : { count: window.__cards.count, at: Math.round(window.__cards.at) }`)
    const asks = await app.page.evaluate<Record<string, number>>(`window.__asks`)
    const drawn = await app.page.evaluate<string[]>(DRAWN)
    const endedAt = Math.max(...wired.filter((w) => ends(w.url)).map((w) => w.ended))
    const worker = await app.page.inWorker<Measures>("prodromework", MEASURES)
    const marks = await app.page.inWorker<Record<string, number>>("prodromework", WORKER_MARKS)
    const box = piecesSince(from)
    const stopAgain = await app.page.wire()
    await app.page.navigate(`${LINES_BASE}/?again${n}#/${PAGE}`)
    await app.page.waitFor(`window.__drawnAt !== undefined`, { timeout: STEP_MS })
    await ended()
    const again = await app.page.evaluate<Pass["again"]>(`({ drawnMs: Math.round(window.__drawnAt), cardMs: window.__cardAt === undefined ? null : Math.round(window.__cardAt) })`)
    const wiredAgain = stopAgain()
    const cardRequests = { first: drawnRequests(wired), again: drawnRequests(wiredAgain) }
    const againRoutes = routes(wiredAgain, (await app.page.evaluate<number>(`performance.timeOrigin`)) + again.drawnMs)
    const oneCard = PAGE === "inbox" ? await answeredElsewhere(ended) : null
    await app.page.network(null)
    const nodes = await app.page.evaluate<Node[]>(SKELETON)
    const of = new Set(drawn)
    const ofDrawn = nodes.filter((x) => x.conversation === "" || of.has(x.conversation))
    return {
      page: PAGE,
      rowMs: rowAt === null ? null : Math.round(rowAt),
      unheldMs: unheldAt === null ? null : Math.round(unheldAt),
      asks,
      skeletonMs: Math.round(Math.max(...wired.filter((w) => route(w.url) === "lines skeleton").map((w) => w.ended)) - origin),
      drawnMs: Math.round(drawnAt - origin),
      cardMs,
      again,
      againRoutes,
      oneCard,
      cardRequests,
      cards,
      endedMs: Math.round(endedAt - origin),
      routes: routes(wired, drawnAt),
      protocols: [...new Set(wired.map((w) => `${w.from} ${w.protocol}`))],
      box,
      waterfall: wired
        .filter((w) => w.url.startsWith("/api/"))
        .sort((a, b) => a.sent - b.sent)
        .map((w) => [w.url.slice(0, 60), Math.round(w.sent - origin), Math.round(w.ended - origin), w.bytes] as const),
      worker: worker.by,
      marks: Object.fromEntries(Object.entries(marks).map(([k, v]) => [k, Math.round(worker.origin + v - origin)])),
      firstScreen: {
        conversations: drawn.length,
        of: new Set(nodes.map((x) => x.conversation)).size - 1,
        skeletonBytes: nodes.reduce((k, x) => k + x.json, 0),
        nameBytes: nodes.reduce((k, x) => k + x.names, 0),
        skeletonOfDrawn: ofDrawn.reduce((k, x) => k + x.json, 0),
        contentBytes: nodes.reduce((k, x) => k + x.size, 0),
        contentOfDrawn: ofDrawn.reduce((k, x) => k + x.size, 0),
      },
    }
  } finally {
    await app.page.network(null)
    await Promise.all(others.map((o) => o.navigate("about:blank")))
  }
}

// The first card dismissed at the box's terminal; its wire is counted until the card is gone and no read is out.
const answeredElsewhere = async (ended: () => Promise<void>): Promise<Record<string, Route>> => {
  const card = await app.page.evaluate<{ conversation: string; proposal: string }>(`({ ...document.querySelector(".proposal[data-conversation]").dataset })`)
  const stop = await app.page.wire()
  atTheTerminal(["secretary", "dismiss", card.conversation, card.proposal, "--reason", "measured"], LINES_INSTANCE)
  await app.page.waitFor(`document.querySelector('.proposal[data-conversation="${card.conversation}"][data-proposal="${card.proposal}"]') === null`, { timeout: STEP_MS })
  await ended()
  return routes(stop(), Date.now())
}

const brief = (by: Record<string, Route>): string =>
  Object.entries(by)
    .filter(([name]) => name !== "shell")
    .map(([name, r]) => `${name} ${r.requests} requests ${r.bytes} bytes (${r.decoded} decoded)`)
    .join("; ")

const table = (p: Pass): string => {
  const kb = (b: number): string => `${Math.round(b / 1000)} KB`
  const rows = Object.entries(p.routes)
    .sort((a, b) => b[1].decoded - a[1].decoded)
    .map(([name, r]) => `| ${name} | ${r.requests} (${r.beforeDraw} before the draw) | ${r.objects} (${r.objectsBeforeDraw}) | ${kb(r.bytes)} (${kb(r.bytesBeforeDraw)}) | ${kb(r.decoded)} | ${r.mostAtOnce} | ${r.spanMs} | ${r.wireMs} |`)
  const w = (name: string): string => {
    const m = p.worker[name]
    return m === undefined ? "none" : `${Math.round(m.ms)} ms over ${m.count}`
  }
  return [
    p.page === "conversations"
      ? `list's first row drawn ${p.rowMs ?? "with its words"} ms, every row's words ${p.drawnMs} ms, the skeleton whole ${p.skeletonMs} ms, the last row waiting for its words ${p.unheldMs ?? "never"} ms, cold load ended ${p.endedMs} ms after the document started`
      : p.page === "inbox"
      ? `Inbox drawn ${p.drawnMs} ms, its first card ${p.cardMs ?? "never"} ms, the last of its ${p.cards?.count ?? 0} cards ${p.cards?.at ?? "never"} ms, cold load ended ${p.endedMs} ms after the document started`
      : `first round drawn ${p.drawnMs} ms, cold load ended ${p.endedMs} ms after the document started`,
    "| route | requests | objects named (before the draw) | bytes on the wire (before the draw) | decoded | most at once | span ms | sum of each request's ms |",
    "|---|---|---|---|---|---|---|---|",
    ...rows,
    `protocols: ${p.protocols.join(", ")}`,
    `the page's readings until the cold load ended: ${Object.entries(p.asks).map(([k, n]) => `${k} ${n}`).join(", ")}`,
    `opened again: drawn ${p.again.drawnMs} ms, first card ${p.again.cardMs ?? "never"} ms`,
    `opened again, the wire: ${brief(p.againRoutes)}`,
    ...(p.oneCard === null ? [] : [`one card answered elsewhere, the wire: ${brief(p.oneCard)}`]),
    `requests for drawn cards: ${p.cardRequests.first} at the first opening, ${p.cardRequests.again} at the second`,
    ...p.box,
    `worker: decode ${w("http:decode")}; the core's piece ${w("lines:piece")}; the piece's frame kept ${w("lines:kept")}; content verified ${w("content:admit")}; content kept and held ${w("content:kept")}`,
    `first screen: ${p.firstScreen.conversations} of ${p.firstScreen.of} conversations drawn; the skeleton's nodes ${kb(p.firstScreen.skeletonBytes)} as JSON (names ${kb(p.firstScreen.nameBytes)} of it), ${kb(p.firstScreen.skeletonOfDrawn)} of it theirs and the structure; content ${kb(p.firstScreen.contentBytes)}, ${kb(p.firstScreen.contentOfDrawn)} of it theirs`,
  ].join("\n")
}

app.scene("a new device's first load of the conversations, measured", async () => {
  const each: Pass[] = []
  const unobserve = await app.page.beforeEveryDocument(DRAWN_AT)
  const unsum = await app.page.beforeEveryWorker(SUMMED)
  await app.page.cold(true)
  await app.page.throttle(RATE)
  const others: Page[] = []
  for (let t = 1; t < TABS; t += 1) {
    const o = await app.tab()
    await o.cold(true)
    await o.throttle(RATE)
    await o.attachWorkers()
    await o.network(NET)
    others.push(o)
  }
  try {
    for (let n = 0; n < PASSES; n += 1) {
      await forget()
      const p = await pass(n, others)
      each.push(p)
      console.log(table(p))
      console.log(JSON.stringify(p))
    }
  } finally {
    await app.page.throttle(1)
    await app.page.cold(false)
    await unobserve()
    await unsum()
  }
  if (OUT !== "") writeFileSync(OUT, `${JSON.stringify({ net: NET, passes: each }, null, 2)}\n${each.map(table).join("\n\n")}\n`)
})
