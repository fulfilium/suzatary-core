/**
 * Every page at phone width draws what the box answers, with no problem and no exception. It asks nothing of the data,
 * so it is also the one scene of the live half's smoke (`SUZATARY_E2E_LIVE`), over a copy of the owner's data tree.
 * The tree half runs it over a fixture of each state a store can be in. A store with no todo to open skips that page.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { OBSERVE } from "./longtasks";
import { boxBusyMs, logSize, requestLines } from "./requesttimes";
import { BASE, PHONE, required, reveal, row, suite } from "./harness";

const app = await suite("pages", PHONE, "Reads");

/** Every destination a person reaches from the shell's navigation; a todo of the list is added by the scene. */
const PAGES = [
  "#/",
  "#/inbox",
  "#/typst",
  "#/mail",
  "#/chain",
  "#/secretary",
  "#/secretary/memory",
  "#/briefings",
  "#/calendar",
  "#/usage",
  "#/about",
  "#/settings",
] as const;

const TITLED = `document.querySelector("#view .pagetitle") !== null && document.querySelector("#view .pagewaiting") === null`;

/** A store the scene runs over; `claim` is true on the Todos page of a fixture of it, and null for the live copy or the large store. */
interface State {
  readonly name: string;
  readonly base: string;
  readonly claim: string | null;
  /** The server's log of each request, where `SUZATARY_E2E_TRACE_REQUESTS=1` makes it hold them. */
  readonly log: string | undefined;
}

const LIVE = process.env.SUZATARY_E2E_LIVE !== undefined && process.env.SUZATARY_E2E_LIVE !== "";

const TRACED = process.env.SUZATARY_E2E_TRACE_REQUESTS === "1";

/**
 * `SUZATARY_E2E_PAGES_LINES=1` runs the scene over the large store of the lines fixture alone, at the size
 * `SUZATARY_E2E_TODOS_UPKEEP` and the other `SUZATARY_E2E_*` knobs of `scripts/web-e2e.sh` give it, to measure a load
 * the live copy shows.
 */
const LARGE = process.env.SUZATARY_E2E_PAGES_LINES === "1";

const STATES: readonly State[] = LIVE
  ? [{ name: "the live copy", base: BASE, claim: null, log: TRACED ? process.env.E2E_LIVE_LOG : undefined }]
  : LARGE
    ? [{ name: "the large store", base: required("E2E_BASE_LINES"), claim: null, log: TRACED ? required("E2E_LINES_LOG") : undefined }]
    : [
        { name: "the cast", base: BASE, claim: null, log: undefined },
        { name: "nothing needing attention", base: required("E2E_BASE_CALM"), claim: `document.querySelector(".pastline, .todo-next .rowdue") === null`, log: undefined },
        { name: "one todo", base: required("E2E_BASE_LONE"), claim: `document.querySelectorAll(".todo-next .prosopon-unfolds").length === 1`, log: undefined },
        { name: "no open todo", base: required("E2E_BASE_SETTLED"), claim: `document.querySelector(".nothingnow") !== null`, log: undefined },
        { name: "a copy, as the live smoke serves one", base: required("E2E_BASE_COPIED"), claim: null, log: undefined },
      ];

/** The Todos page has read once it shows a todo or says it holds none. */
const READ = `document.querySelector(".todospane [data-todo], .nothingnow") !== null || document.querySelector("#view .empty") !== null`;

/** How long a page's blocks may take to arrive, from the navigation. */
const BLOCKS_MS = 120000;

/** The box's block requests the journal holds so far, asked and answered. */
interface Blocks {
  readonly asked: () => number;
  readonly answered: () => number;
}

/** The blocks the page shows as their source, which the box has neither drawn nor refused. */
const UNDRAWN = `document.querySelectorAll(".answerblockwrap:not(:has(.answerrefused)) .answerblock.assource").length`;

/**
 * Milliseconds from `started` to the moment the page shows every block drawn or refused, every block request it made
 * is answered and none has been made for 0.3 s, or null if that did not come within `BLOCKS_MS`: a page draws before its
 * blocks come, so the draw's time says nothing of them.
 */
async function blocksArrived(blocks: Blocks, askedBefore: number, answeredBefore: number, started: number): Promise<number | null> {
  const SETTLED_MS = 300;
  let quietSince = Date.now();
  let seen = blocks.asked();
  for (;;) {
    await new Promise((resolve) => setTimeout(resolve, 50));
    const asked = blocks.asked();
    if (asked !== seen || blocks.answered() - answeredBefore < asked - askedBefore || (await app.page.evaluate<number>(UNDRAWN)) > 0) {
      seen = asked;
      quietSince = Date.now();
    } else if (Date.now() - quietSince >= SETTLED_MS) return quietSince - started;
    if (Date.now() - started > BLOCKS_MS) return null;
  }
}

/** The longest a task may run before the phases line counts it. */
const LONG_MS = 200;

/**
 * As a page expression, for the page's realm and the core's worker's: what each performance measure since `startedAt`
 * (epoch ms) came to, as `<name> <n>x <ms> ms` largest first. A reload moves a realm's clock, so each reads against its
 * own time origin.
 */
const summed = (startedAt: number): string => `(() => {
  const since = ${startedAt} - performance.timeOrigin
  const sums = new Map()
  for (const m of performance.getEntriesByType("measure")) {
    if (m.startTime < since) continue
    const s = sums.get(m.name) ?? { count: 0, ms: 0 }
    sums.set(m.name, { count: s.count + 1, ms: s.ms + m.duration })
  }
  return [...sums].sort((a, b) => b[1].ms - a[1].ms).map(([name, s]) => name + " " + s.count + "x " + Math.round(s.ms) + " ms")
})()`;

/** As a page expression: the long tasks over `LONG_MS` that `OBSERVE` kept since `startedAt`, as a count and their total ms. */
const longSince = (startedAt: number): string => `(() => {
  const since = ${startedAt} - performance.timeOrigin
  const long = (window.__long ?? []).filter(([at, ms]) => at >= since && ms > ${LONG_MS})
  return { long: long.length, longMs: Math.round(long.reduce((n, [, ms]) => n + ms, 0)) }
})()`;

/**
 * Run in every worker before its own script: a timer every 10 ms that keeps how late each tick came as [epoch ms, ms
 * late], so the late ticks sum to the time the worker's thread did not run its timers, whether it ran something else or
 * the box gave it no core.
 */
const PROBE = `(() => {
  self.__late = []
  // A timer made before the worker's script runs never fires, so it is made when the first question comes.
  self.addEventListener("message", function arm() {
    self.removeEventListener("message", arm)
    let last = Date.now()
    setInterval(() => {
      const now = Date.now()
      if (now - last > 10) self.__late.push([now, now - last - 10])
      last = now
    }, 10)
  })
})()`;

/** As a worker expression: the ms the probe kept as late from `since` to `until` (epoch ms). */
const lateIn = (since: number, until: number): string =>
  `(self.__late ?? []).filter(([at]) => at >= ${since} && at <= ${until}).reduce((n, [, ms]) => n + ms, 0)`;

/** One answered question of the page's lane, in ms: its type, the time before it started, the time it waited for a turn, and how long after the draw it was answered, 0 if before. */
interface Answered {
  readonly type: string;
  readonly total: number;
  readonly queued: number;
  readonly turned: number;
  readonly after: number;
}

/** As a worker expression: the page-lane questions that came from `since` to `until` (epoch ms) and have been answered, and the slowest of them. */
const questionsIn = (since: number, until: number): string => `(() => {
  const origin = performance.timeOrigin
  const kept = performance.getEntriesByName("question:Page").filter((m) => origin + m.startTime >= ${since} && origin + m.startTime <= ${until})
  const slowest = kept.reduce((a, m) => (a === null || m.duration > a.duration ? m : a), null)
  return {
    count: kept.length,
    slowest: slowest === null ? null : { type: slowest.detail.type, total: Math.round(slowest.duration), queued: Math.round(slowest.detail.queued), turned: Math.round(slowest.detail.turned), after: Math.max(0, Math.round(origin + slowest.startTime + slowest.duration - ${until})) },
  }
})()`;

/** The box's 1-minute load average now. */
const loadNow = (): string => (readFileSync("/proc/loadavg", "utf8").split(" ")[0] as string);

/** The window of a route, in epoch ms, with where its box log stood and the load when it began. */
interface Window {
  readonly started: number;
  readonly drew: number;
  readonly logged: number;
  readonly loadAtStart: string;
}

/**
 * Two lines on where the time from the navigation to the draw went, for a slow page to be told from a busy box. The
 * first: the page's slowest question in the worker, by the time it waited before it started, the time it waited for a
 * turn after, and the time it ran. The second: the time the box was answering a request (a ceiling for the wait on it, as
 * requests the page does not wait on count too), the time the worker's thread was late to its timers, and the box's load.
 */
async function timeline(state: State, hash: string, w: Window): Promise<void> {
  const wall = w.drew - w.started;
  const worker = <T>(expression: string): Promise<T | null> => app.page.inWorker<T>("prodromework", expression).catch(() => null);
  const asked = await worker<{ count: number; slowest: Answered | null }>(questionsIn(w.started, w.drew));
  const late = await worker<number>(lateIn(w.started, w.drew));
  const slowest = asked?.slowest ?? null;
  const question =
    slowest === null
      ? "no page question answered in the window"
      : `${asked?.count} page questions, slowest ${slowest.type} ${slowest.total} ms: waited ${slowest.queued} ms to start, ${slowest.turned} ms for a turn, ran ${slowest.total - slowest.queued - slowest.turned} ms${slowest.after > 0 ? `, answered ${slowest.after} ms after the draw` : ""}`;
  const box = state.log === undefined ? "not logged" : `${Math.round(boxBusyMs(state.log, w.logged, w.started, w.drew))} ms`;
  console.log(`pages: ${hash} timeline of ${wall} ms: ${question}`);
  console.log(`pages: ${hash} timeline box answering ${box}, worker thread late ${late === null ? "unknown" : Math.round(late)} ms, load 1m ${w.loadAtStart} at the start, ${loadNow()} at the end`);
}

/**
 * What the page at `hash` shows that says it failed: a problem drawn in the view, or an exception it threw. One line
 * says how long the page took from the navigation to its draw, so a slow run names its page.
 */
async function failures(state: State, hash: string, thrown: () => string[], blocks: Blocks, drawn = TITLED): Promise<string[]> {
  const before = thrown().length;
  const askedBefore = blocks.asked();
  const answeredBefore = blocks.answered();
  const logged = state.log === undefined ? 0 : logSize(state.log);
  const loadAtStart = loadNow();
  const started = Date.now();
  await app.page.navigate(`${state.base}/${hash}`);
  try {
    await app.page.waitFor(drawn, { timeout: 60000 });
  } catch {
    console.log(`pages: ${hash} never drew in ${Date.now() - started} ms, ${blocks.asked() - askedBefore} block requests`);
    return [`${hash}: never drew`];
  }
  const drew = Date.now();
  console.log(`pages: ${hash} drew in ${drew - started} ms, ${blocks.asked() - askedBefore} block requests`);
  const phases = await app.page.evaluate<string[]>(summed(started));
  const long = await app.page.evaluate<{ long: number; longMs: number }>(longSince(started));
  // A measurement only: a page whose core's worker is not running says so and is not failed for it.
  const worker = await app.page.inWorker<string[]>("prodromework", summed(started)).catch(() => ["no core worker"]);
  console.log(`pages: ${hash} phases ${phases.join(", ") || "none"}`);
  console.log(`pages: ${hash} long tasks over ${LONG_MS} ms ${long.long}x ${long.longMs} ms`);
  console.log(`pages: ${hash} worker phases ${worker.join(", ") || "none"}`);
  const arrived = await blocksArrived(blocks, askedBefore, answeredBefore, started);
  console.log(`pages: ${hash} last block arrived after ${arrived ?? "more than " + BLOCKS_MS} ms, ${blocks.answered() - answeredBefore} of ${blocks.asked() - askedBefore} block requests answered`);
  await timeline(state, hash, { started, drew, logged, loadAtStart });
  if (state.log !== undefined) for (const line of requestLines(state.log, logged)) console.log(`pages: ${hash} box requests ${line}`);
  if (arrived === null) return [`${hash}: its blocks did not all arrive`];
  const problems = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll("#view .problem")].filter((p) => !p.hidden && p.textContent.trim() !== "").map((p) => p.textContent.trim())`,
  );
  return [...problems, ...thrown().slice(before)].map((said) => `${hash}: ${said}`);
}

for (const state of STATES) {
  app.scene(`every page draws at phone width with no problem and no exception over ${state.name}`, async () => {
    const unobserve = await app.page.beforeEveryDocument(OBSERVE);
    const unprobe = await app.page.beforeEveryWorker(PROBE);
    try {
      await pagesOver(state);
    } finally {
      await unprobe();
      await unobserve();
    }
  });
}

async function pagesOver(state: State): Promise<void> {
  const journal = await app.journal();
  const thrown = (): string[] => journal.lines().filter((line) => / exception /.test(line));
  const blocks: Blocks = {
    asked: () => journal.lines().filter((line) => /> GET \/api\/secretary\/conversations\/[^/]+\/blocks\//.test(line)).length,
    answered: () => journal.lines().filter((line) => /(\. done|! net::ERR_ABORTED, canceled, as Fetch) \/api\/secretary\/conversations\/[^/]+\/blocks\//.test(line)).length,
  };
  const failed: string[] = [];
  for (const hash of PAGES) failed.push(...(await failures(state, hash, thrown, blocks)));
  await app.page.navigate(`${state.base}/#/`);
  await app.page.waitFor(READ, { timeout: 60000 });
  if (state.claim !== null) assert.equal(await app.page.evaluate<boolean>(state.claim), true, `the fixture is not ${state.name}`);
  const todo = await app.page.evaluate<string | null>(`document.querySelector(".todospane [data-todo]")?.dataset.todo ?? null`);
  if (todo === null) {
    console.log(`pages: over ${state.name} there is no todo to open, so no todo page was opened; the other ${PAGES.length} pages were checked`);
  } else {
    // A todo's page has no title of its own at phone width. Its history comes with the box's page, for every todo.
    failed.push(...(await failures(state, `#/todo/${encodeURIComponent(todo)}`, thrown, blocks, `document.querySelector(".todoview .history") !== null`)));
  }
  assert.deepEqual(failed, []);
}

/**
 * A row of a store that prices, at phone width: its title takes the whole row and wraps to two lines, uncut, and what it
 * does stands under it, each goal on a line of its own. The owner saw the title cut to three words by a
 * label of ids beside it.
 */
app.scene("a priced row's title wraps uncut at phone width, and each goal it serves stands under it", async () => {
  if (LIVE || LARGE) return;
  await app.page.navigate(`${required("E2E_BASE_PLANNED")}/#/`);
  await reveal(app.page, "roof");
  await app.page.waitFor(`document.querySelector('${row("roof")} .goalline') !== null`, { timeout: 60000 });
  const drawn = await app.page.evaluate<{ lines: number; cut: boolean; under: boolean; moves: string[]; apart: boolean }>(`(() => {
    const line = document.querySelector('${row("roof")}')
    const title = line.querySelector(".rowtitle")
    const goals = [...line.querySelectorAll(".goalline")]
    const high = parseFloat(getComputedStyle(title).lineHeight)
    return {
      lines: Math.round(title.getBoundingClientRect().height / high),
      cut: title.scrollHeight > title.clientHeight + 1,
      under: goals[0].getBoundingClientRect().top >= title.getBoundingClientRect().bottom - 1,
      moves: goals.map((g) => g.querySelector(".goalname").textContent),
      apart: (([a, b]) => b.getBoundingClientRect().top >= a.getBoundingClientRect().bottom - 1)(goals),
    }
  })()`);
  assert.equal(drawn.lines, 2, "the title wraps to two lines");
  assert.equal(drawn.cut, false, "the title is not cut");
  assert.equal(drawn.under, true, "what it does stands under the title");
  assert.deepEqual(drawn.moves, ["The house keeps out the weather", "The garden is ready for spring"]);
  assert.equal(drawn.apart, true, "each goal stands on a line of its own");
});
