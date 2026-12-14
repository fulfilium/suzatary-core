/**
 * Every page at phone width draws what the box answers, with no problem and no exception. It asks nothing of the data,
 * so it is also the one scene of the live half's smoke (`SUZATARY_E2E_LIVE`), over a copy of the owner's data tree.
 * The tree half runs it over a fixture of each state a store can be in. A store with no todo to open skips that page.
 */

import assert from "node:assert/strict";

import { OBSERVE } from "./longtasks";
import { logSize, requestLines } from "./requesttimes";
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

/** A store the scene runs over; `claim` is true on the Todos page of a fixture of it, and null for the live copy. */
interface State {
  readonly name: string;
  readonly base: string;
  readonly claim: string | null;
}

const LIVE = process.env.SUZATARY_E2E_LIVE !== undefined && process.env.SUZATARY_E2E_LIVE !== "";

/** The live copy's server log, when `SUZATARY_E2E_TRACE_REQUESTS=1` makes it hold each request's time; a fixture's is not read. */
const REQUEST_LOG = process.env.SUZATARY_E2E_TRACE_REQUESTS === "1" ? process.env.E2E_LIVE_LOG : undefined;

const STATES: readonly State[] = LIVE
  ? [{ name: "the live copy", base: BASE, claim: null }]
  : [
      { name: "the cast", base: BASE, claim: null },
      { name: "nothing needing attention", base: required("E2E_BASE_CALM"), claim: `document.querySelector("#view .needs").textContent.startsWith("Nothing needs attention")` },
      { name: "one group", base: required("E2E_BASE_LONE"), claim: `document.querySelectorAll(".tree section.group").length === 1` },
      { name: "no open todo", base: required("E2E_BASE_SETTLED"), claim: `document.querySelector("#view .empty").textContent.startsWith("Nothing is open")` },
    ];

/** The Todos page has read once it shows a todo or says it holds none. */
const READ = `document.querySelector(".tree [data-todo]") !== null || document.querySelector("#view .empty") !== null`;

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
 * What the page at `hash` shows that says it failed: a problem drawn in the view, or an exception it threw. One line
 * says how long the page took from the navigation to its draw, so a slow run names its page.
 */
async function failures(base: string, hash: string, thrown: () => string[], blocks: Blocks, drawn = TITLED): Promise<string[]> {
  const before = thrown().length;
  const askedBefore = blocks.asked();
  const answeredBefore = blocks.answered();
  const logged = REQUEST_LOG === undefined ? 0 : logSize(REQUEST_LOG);
  const started = Date.now();
  await app.page.navigate(`${base}/${hash}`);
  try {
    await app.page.waitFor(drawn, { timeout: 60000 });
  } catch {
    console.log(`pages: ${hash} never drew in ${Date.now() - started} ms, ${blocks.asked() - askedBefore} block requests`);
    return [`${hash}: never drew`];
  }
  console.log(`pages: ${hash} drew in ${Date.now() - started} ms, ${blocks.asked() - askedBefore} block requests`);
  const phases = await app.page.evaluate<string[]>(summed(started));
  const long = await app.page.evaluate<{ long: number; longMs: number }>(longSince(started));
  // A measurement only: a page whose core's worker is not running says so and is not failed for it.
  const worker = await app.page.inWorker<string[]>("prodromework", summed(started)).catch(() => ["no core worker"]);
  console.log(`pages: ${hash} phases ${phases.join(", ") || "none"}`);
  console.log(`pages: ${hash} long tasks over ${LONG_MS} ms ${long.long}x ${long.longMs} ms`);
  console.log(`pages: ${hash} worker phases ${worker.join(", ") || "none"}`);
  const arrived = await blocksArrived(blocks, askedBefore, answeredBefore, started);
  console.log(`pages: ${hash} last block arrived after ${arrived ?? "more than " + BLOCKS_MS} ms, ${blocks.answered() - answeredBefore} of ${blocks.asked() - askedBefore} block requests answered`);
  if (REQUEST_LOG !== undefined) for (const line of requestLines(REQUEST_LOG, logged)) console.log(`pages: ${hash} box requests ${line}`);
  if (arrived === null) return [`${hash}: its blocks did not all arrive`];
  const problems = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll("#view .problem")].filter((p) => !p.hidden && p.textContent.trim() !== "").map((p) => p.textContent.trim())`,
  );
  return [...problems, ...thrown().slice(before)].map((said) => `${hash}: ${said}`);
}

for (const state of STATES) {
  app.scene(`every page draws at phone width with no problem and no exception over ${state.name}`, async () => {
    const unobserve = await app.page.beforeEveryDocument(OBSERVE);
    try {
      await pagesOver(state);
    } finally {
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
  for (const hash of PAGES) failed.push(...(await failures(state.base, hash, thrown, blocks)));
  await app.page.navigate(`${state.base}/#/`);
  await app.page.waitFor(READ, { timeout: 60000 });
  if (state.claim !== null) assert.equal(await app.page.evaluate<boolean>(state.claim), true, `the fixture is not ${state.name}`);
  const todo = await app.page.evaluate<string | null>(`document.querySelector(".tree [data-todo]")?.dataset.todo ?? null`);
  if (todo === null) {
    console.log(`pages: over ${state.name} there is no todo to open, so no todo page was opened; the other ${PAGES.length} pages were checked`);
  } else {
    // A todo at phone width is a pushed screen with no title of its own: its reading is what it draws.
    failed.push(...(await failures(state.base, `#/todo/${encodeURIComponent(todo)}`, thrown, blocks, `document.querySelector(".todoview .whytree") !== null`)));
  }
  assert.deepEqual(failed, []);
}

/**
 * A row of a store that prices, at phone width: its title takes the whole row and wraps to two lines, uncut, and what it
 * moves stands under it, each situation's title on a line of its own. The owner saw the title cut to three words by a
 * label of ids beside it.
 */
app.scene("a priced row's title wraps uncut at phone width, and its moves stand under it by title", async () => {
  if (LIVE) return;
  await app.page.navigate(`${required("E2E_BASE_PLANNED")}/#/`);
  await app.page.waitFor(`document.querySelector('${row("roof")} .rowmoves') !== null`, { timeout: 60000 });
  await reveal(app.page, "roof");
  const drawn = await app.page.evaluate<{ lines: number; cut: boolean; under: boolean; moves: string[]; apart: boolean }>(`(() => {
    const line = document.querySelector('${row("roof")}')
    const title = line.querySelector(".rowtitle")
    const moves = line.querySelector(".rowmoves")
    const high = parseFloat(getComputedStyle(title).lineHeight)
    return {
      lines: Math.round(title.getBoundingClientRect().height / high),
      cut: title.scrollHeight > title.clientHeight + 1,
      under: moves.getBoundingClientRect().top >= title.getBoundingClientRect().bottom - 1,
      moves: [...moves.querySelectorAll(".rowmove")].map((m) => m.textContent),
      apart: (([a, b]) => b.getBoundingClientRect().top >= a.getBoundingClientRect().bottom - 1)([...moves.querySelectorAll(".rowmove")]),
    }
  })()`);
  assert.equal(drawn.lines, 2, "the title wraps to two lines");
  assert.equal(drawn.cut, false, "the title is not cut");
  assert.equal(drawn.under, true, "what it moves stands under the title");
  assert.deepEqual(drawn.moves, ["The garden is ready for spring", "The house keeps out the weather"]);
  assert.equal(drawn.apart, true, "each situation's title stands on a line of its own");
});
