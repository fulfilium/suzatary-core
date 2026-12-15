/**
 * The core journeys, each a whole workflow a phone's owner takes: a finger at 390 px from a cold load to the stored
 * result, and that result read back from the box (its chain, or its read routes), never from the page. Every tap must
 * show its answer within `TAP_MS` (`answered`). The `journeys` lane runs this file on the optimised build, the one a
 * deploy ships.
 */

import assert from "node:assert/strict";
import { cpSync, rmSync, writeFileSync } from "node:fs";

import { CHAIN_LITERALS, PHONE, WRITE_BASE, answered, atTheTerminal, everyTodo, freshConversation, required, reveal, row, suite, trustThisDevice, untilReplica } from "./harness";
import cast from "../test/cast";

const { todos, owner } = cast.world;

const app = await suite("journeys");
const page = app.page;

/** A phone in the hand: the suite's size, pressed by a finger, the page loaded cold. */
const cold = async (base = WRITE_BASE): Promise<void> => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  await app.open(base);
  await untilReplica(page);
};

/** The events the box's chain holds for `todo` by this owner, as `Kind(todo='…'` names them, in no order. */
const written = (todo: string): Promise<string[]> =>
  page.evaluate<string[]>(`(async () => {${CHAIN_LITERALS}
    return literals.map((o) => o.literal ?? "")
      .filter((l) => l.includes("(todo='${todo}'") && l.includes("actor='${owner.actor}'"))
      .map((l) => /event=([A-Za-z]+)\\(todo=/.exec(l)?.[1] ?? "");
  })()`);

/** The box's own record of a todo, as its read route answers. */
const boxTodo = <T>(todo: string, read: string): Promise<T> =>
  page.evaluate<T>(`fetch("/api/todo/${todo}").then((r) => r.json()).then((b) => ${read})`);

/** Set a field's value as the keyboard would, so the page's own handler reads it. */
const fill = (selector: string, text: string): Promise<boolean> =>
  page.evaluate<boolean>(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    node.value = ${JSON.stringify(text)};
    node.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);

/** A todo's line, its group tapped open where the list folds it to a peek, then tapped open in place. */
const openLine = async (todo: string): Promise<void> => {
  const peek = `document.querySelector('.peek[data-todo="${todo}"]')`;
  await page.waitFor(`document.querySelector('${row(todo)}') !== null || ${peek} !== null`);
  if (await page.evaluate<boolean>(`document.querySelector('${row(todo)}') === null`)) {
    await answered(page, `the group folding ${todo}`, () => page.clickNode(`${peek}.closest("section.group").querySelector(".groupfold > .fold")`));
  }
  await answered(page, `the line of ${todo}`, () => page.click(`${row(todo)} .rowmain`));
  await page.waitFor(`document.querySelector('.rowopen[data-todo="${todo}"]') !== null`);
};

/** A todo's own page, from its line's Open. */
const openPage = async (todo: string): Promise<void> => {
  await openLine(todo);
  await answered(page, `Open on ${todo}`, () => page.click(`.rowopen[data-todo="${todo}"] a.capsule.primary`));
  await page.waitFor(`window.location.hash === "#/todo/${todo}"`);
};

/** Unfold a panel of the todo page by its fold. */
const unfold = async (panel: string): Promise<void> => {
  await page.waitFor(`document.querySelector("${panel} .fold") !== null`);
  await answered(page, `the fold of ${panel}`, () => page.click(`${panel} .fold`));
};

/** A todo added from the list's sheet, listed (a line, or a peek in a folded group) and held by the box; its id answers. */
const add = async (body: string): Promise<string> => {
  await answered(page, "the add handle", () => page.click(".picker .pickerhandle"));
  await page.waitFor(`document.activeElement?.className.includes("draftbody") === true`);
  await page.type(".draftbody", body);
  await answered(page, "Add", () => page.click(".addbtn"));
  const id = body.toLowerCase().replace(/[^a-z0-9]+/g, "");
  await page.waitFor(`document.querySelector('${row(id)}, .peek[data-todo="${id}"]') !== null`);
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.authored?.text === ${JSON.stringify(body)}))`);
  return id;
};

app.scene("journey 1: a todo added from the page is listed, done from its line and gone, and the chain holds both writes", async () => {
  await cold();
  const before = await everyTodo(page);
  const id = await add("Renew the lease");
  await openLine(id);
  assert.deepEqual((await everyTodo(page)).filter((todo) => !before.includes(todo)), [id], "one new line, named by its body");
  await page.waitFor(`document.querySelector('.rowopen[data-todo="${id}"] .act-done') !== null`);
  await answered(page, "Done", () => page.click(`.rowopen[data-todo="${id}"] .act-done`));
  await page.waitFor(`document.querySelector('${row(id)}, .peek[data-todo="${id}"]') === null`);
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`);
  assert.deepEqual((await written(id)).sort(), ["Authored", "Completed"], "one add and one done");
});

// Journey 2, a card's every act, is the card-tap scene of `inbox.test.ts`, named into this file once its pull request
// lands; journey 7, an offline tap that lands once, waits on the offline resend's (#355).

/** A tag of a model's own call syntax, whole or with its opening cut. */
const CALL_MARKUP = /<\/?(function_calls|invoke|parameter)\b|name="[a-z_]+">/;

app.scene("journey 3: a question asked on the secretary's page is answered there in prose, never call markup, and the box holds the round", async () => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  const id = await freshConversation(page, WRITE_BASE);
  await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await page.waitFor(`document.querySelector("#compose") !== null`);
  await page.type("#compose", "what is still open");
  await answered(page, "Send", () => page.click(".composesend"));
  await page.waitFor(
    `[...document.querySelectorAll(".turntext, .answerblock")].some((t) => t.textContent.includes("Nothing has changed since the last briefing."))`,
  );
  // The script's first reply to this is call markup: the box asks again, and the round holds the second reply's prose.
  // Every mutation of the page records what it draws. The first reply's markup shows while that reply streams, since
  // the box cannot know it is malformed before it ends; once the box asks again, no sample may hold it beside the second reply.
  await page.evaluate(`(() => {
    window.__drawn = [];
    new MutationObserver(() => window.__drawn.push(document.querySelector("#view")?.textContent ?? "")).observe(document.body, { subtree: true, childList: true, characterData: true });
  })()`);
  await page.type("#compose", "answer in call markup");
  await answered(page, "Send", () => page.click(".composesend"));
  await page.waitFor(
    `[...document.querySelectorAll(".turntext, .answerblock")].some((t) => t.textContent.includes("The renewal and the permit are both still open."))`,
  );
  const samples = await page.evaluate<string[]>(`window.__drawn`);
  assert.ok(samples.length > 0, "the stream drew");
  const mixed = samples.find((sample) => CALL_MARKUP.test(sample) && sample.includes("The renewal and the permit"));
  assert.equal(mixed, undefined, `no instant of the stream draws the first reply's markup beside the second reply: ${mixed}`);
  const drawn = await page.evaluate<string>(`[...document.querySelectorAll("#view .round")].map((r) => r.textContent).join("\\n")`);
  assert.ok(!CALL_MARKUP.test(drawn), `the rounds hold prose, never call markup: ${drawn}`);
  const held = atTheTerminal(["secretary", "show", id]);
  assert.ok(held.includes("what is still open"), `the box holds the question: ${held}`);
  assert.ok(held.includes("Nothing has changed since the last briefing."), `and its answer: ${held}`);
  assert.ok(held.includes("The renewal and the permit are both still open."), `and the answer read on the second ask: ${held}`);
  assert.ok(!CALL_MARKUP.test(held), `and no call markup: ${held}`);
});

app.scene("journey 4: a todo's text and its date are edited on its page, and the box holds both", async () => {
  await cold();
  const id = todos.high.id;
  const authored = (await written(id)).filter((kind) => kind === "Authored").length;
  await openPage(id);
  await unfold(".editbox:not(.deferbox):not(.levelbox):not(.movesbox)");
  await page.waitFor(`document.querySelector(".editbox .draftbody") !== null`);
  await fill(".editbox .draftbody", "File the permit, edited");
  await answered(page, "Save", () => page.click(".editbox .addbtn"));
  await page.waitFor(`document.querySelector(".todolead")?.textContent?.includes("edited") === true`);
  await page.waitFor(`fetch("/api/todo/${id}").then((r) => r.json()).then((b) => b.entry.authored.body === "File the permit, edited")`);

  await unfold(".deferbox");
  const day = new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  await fill(".deferbox input[type=date]", day);
  await answered(page, "Defer", () => page.click(".deferbox .addbtn"));
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${id}")?.value === 1)`);
  assert.equal((await written(id)).filter((kind) => kind === "Authored").length, authored + 2, "the chain holds the edit and the date");
  assert.equal(await boxTodo<string>(id, "b.entry.authored.body"), "File the permit, edited");
  await answered(page, "Back", () => page.click(".tilelines .crumbs .back"));
  await reveal(page, id);
  await page.waitFor(`document.querySelector('${row(id)} .rowtitle')?.textContent?.includes("edited") === true`);
});

app.scene("journey 5: a situation's level and a todo's move over it are set from their pages, and the list draws the new level", async () => {
  await cold();
  const situation = "steadiness";
  atTheTerminal(["situation", "add", situation, "--body", "Steadiness", "--level", "0.6", "--why", "Declared by the journey."]);
  const todo = await add("Give me a move");
  const level = `document.querySelector('[data-group="t:${situation}"][data-worth]')?.getAttribute("data-worth")`;

  await page.navigate(`${WRITE_BASE}/#/todo/${situation}`);
  await page.waitFor(`document.querySelector(".levelbox .fold") !== null`);
  await unfold(".levelbox");
  await page.waitFor(`document.getElementById("level-percent")?.value === "60"`);
  await fill("#level-percent", "30");
  await fill("#level-why", "The journey found it worse.");
  await answered(page, "Set level", () => page.click(".levelbox .addbtn"));
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${situation}")?.value === 0.3)`);

  await page.navigate(`${WRITE_BASE}/#/todo/${todo}`);
  await unfold(".movesbox");
  await answered(page, `the situation ${situation}`, () => page.clickText(".movesbox [role=switch]", situation));
  await page.waitFor(`document.getElementById("give-done-${situation}") !== null`);
  await fill(`#give-done-${situation}`, "80");
  await fill("#give-due", new Date(Date.now() + 7 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10));
  await page.waitFor(`document.getElementById("give-missed-${situation}") !== null`);
  await fill(`#give-missed-${situation}`, "20");
  await answered(page, "Set moves", () => page.click(".movesbox .addbtn"));
  await page.waitFor(`fetch("/api/todo/${todo}").then((r) => r.json()).then((b) => b.moves.flat().some((line) => line.includes("${situation}: at least 0.8")))`);

  await page.navigate(`${WRITE_BASE}/#/`);
  await page.waitFor(`document.querySelectorAll(".tree .row").length > 0`);
  await everyTodo(page);
  await page.waitFor(`${level} === "0.3"`);
});

/** The server journey 6 deploys under: it serves the newest release's bundle (`scripts/before-web.sh`) until the scene
 * copies this tree's over it and names the new build in its build file. */
const BEFORE = required("E2E_BASE_BEFORE");

app.scene("journey 6: a page of the release before, under a deploy of this build, takes a tap or reloads itself and says so", async () => {
  await trustThisDevice(page, BEFORE, required("E2E_BEFORE_INSTANCE"));
  await cold(BEFORE);
  assert.deepEqual(
    await page.evaluate<string[]>(`performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.endsWith("/app.js"))`),
    ["/b/e2e-before/app.js"],
    "the page runs the release before",
  );
  await page.evaluate(`(window.e2eBefore = true)`);
  const dist = required("E2E_BEFORE_DIST");
  rmSync(dist, { recursive: true, force: true });
  cpSync("web/dist", dist, { recursive: true });
  writeFileSync(required("E2E_BEFORE_BUILD"), "e2e-now\n");

  const id = todos.high.id;
  await openLine(id);
  await page.waitFor(`document.querySelector('.rowopen[data-todo="${id}"] .act-done') !== null`);
  await answered(page, "Done on a page of the release before", () => page.click(`.rowopen[data-todo="${id}"] .act-done`));
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`);
  if (!(await page.evaluate<boolean>(`window.e2eBefore === true`))) {
    await page.waitFor(`document.querySelector(".updated")?.textContent?.includes("Updated to") === true`);
  }
  assert.deepEqual((await written(id)).filter((kind) => kind === "Completed"), ["Completed"], "the act lands once");
});
