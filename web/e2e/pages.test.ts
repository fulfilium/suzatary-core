/**
 * Every page at phone width draws what the box answers, with no problem and no exception. It asks nothing of the data,
 * so it is also the one scene of the live half's smoke (`SUZATARY_E2E_LIVE`), over a copy of the owner's data tree.
 * The tree half runs it over a fixture of each state a store can be in. A store with no todo to open skips that page.
 */

import assert from "node:assert/strict";

import { BASE, PHONE, required, suite } from "./harness";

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

/**
 * What the page at `hash` shows that says it failed: a problem drawn in the view, or an exception it threw. One line
 * says how long the page took from the navigation to its draw, so a slow run names its page.
 */
async function failures(base: string, hash: string, thrown: () => string[], blocks: () => number, drawn = TITLED): Promise<string[]> {
  const before = thrown().length;
  const askedBefore = blocks();
  const started = Date.now();
  await app.page.navigate(`${base}/${hash}`);
  try {
    await app.page.waitFor(drawn, { timeout: 60000 });
  } catch {
    console.log(`pages: ${hash} never drew in ${Date.now() - started} ms, ${blocks() - askedBefore} block requests`);
    return [`${hash}: never drew`];
  }
  console.log(`pages: ${hash} drew in ${Date.now() - started} ms, ${blocks() - askedBefore} block requests`);
  const problems = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll("#view .problem")].filter((p) => !p.hidden && p.textContent.trim() !== "").map((p) => p.textContent.trim())`,
  );
  return [...problems, ...thrown().slice(before)].map((said) => `${hash}: ${said}`);
}

for (const state of STATES) {
  app.scene(`every page draws at phone width with no problem and no exception over ${state.name}`, async () => {
    const journal = await app.journal();
    const thrown = (): string[] => journal.lines().filter((line) => / exception /.test(line));
    const blocks = (): number => journal.lines().filter((line) => /> GET \/api\/secretary\/conversations\/[^/]+\/blocks\//.test(line)).length;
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
  });
}
