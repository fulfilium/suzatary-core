/**
 * The app's own pages on the desktop of windows: what a row, a note, a write, a notice and a sheet do as their window is
 * drawn, covered and let go. How the windows themselves open, close, turn and are dragged is the library's, and its own
 * scenes prove it (`web/e2e/tiles.test.ts` in Prosopon). The journey across the pages is `windows.test.ts`.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { HERE, ADD_HANDLE, ADD_SHEET, BASE, MENTION, PHONE, SETTLED, WRITE_BASE, addTodo, openInPlace, openTodo, reveal, row, suite, tapped, ROWS, rowActs, rowDone } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("tiles");

const OUT = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
mkdirSync(OUT, { recursive: true });

const listed = `document.querySelector("${ROWS}") !== null`;
const todoDrawn = `document.querySelector(".prosopon-tile .todoview .todobody") !== null`;
const beside = `document.querySelector("#view.prosopon-tiled .prosopon-tile .todospane") !== null && ${todoDrawn}`;
const source = `.prosopon-tile .todoview ${MENTION}`;
// The pages the tab runs, drawn and kept behind: the host's own count, beside the elements in the document.
const running = `Number(document.getElementById("view").dataset.running)`;

// The todo whose letter is known, with its list, as the address of each of them opens it.
const openAgents = async (w: number): Promise<void> => {
  await app.resize([w, 900]);
  await app.open(BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  await openTodo(app.page, todos.agents.id);
  await app.page.waitFor(`document.querySelector("${source}") !== null`, { timeout: 20000 });
  await app.page.evaluate(SETTLED);
};


app.scene("a resize across the edge with a todo open remounts nothing that stays: a half-typed note survives", async () => {
  await app.resize([1100, 800]);
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  await openTodo(app.page, todos.flat.id);
  await app.page.waitFor(todoDrawn, { timeout: 20000 });
  const field = `.todoview #note`;
  await app.page.waitFor(`document.querySelector("${field}") !== null`);
  await app.page.evaluate(`document.querySelector(".todoview").dataset.mark = "kept"`);
  await app.page.type(field, "half a thought");
  for (const w of [840, 1100, 700, 900, 1440]) {
    await app.resize([w, 800]);
    await app.page.waitFor(todoDrawn, { timeout: 20000 });
    await app.page.evaluate(SETTLED);
    assert.equal(await app.page.evaluate<string | undefined>(`document.querySelector(".todoview").dataset.mark`), "kept", `${w} px: the todo was mounted again`);
    assert.equal(await app.page.evaluate<string>(`document.querySelector("${field}").value`), "half a thought");
    assert.equal(await app.page.evaluate<boolean>(`document.activeElement === document.querySelector("${field}")`), true, `${w} px: the note lost the keyboard`);
  }
  await app.resize(PHONE);
});

app.scene("at 1440 px the row stays under the pointer when its todo opens beside it, and Back puts the list where it was", async () => {
  await app.resize([1440, 420]);
  await app.page.navigate(`${BASE}/#/`);
  await app.page.waitFor(listed);
  await reveal(app.page, todos.urgent.id);
  const rows = await app.page.evaluate<number>(`document.querySelectorAll("${ROWS}").length`);
  const pick = await app.page.evaluate<string>(`[...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].at(-4).dataset.todo`);
  assert.ok(rows > 4, "the list is longer than the window");
  // The row opens in place first; its own link is what opens the page beside it.
  await openInPlace(app.page, pick);
  const link = `document.querySelector('${rowActs(pick)} a[href="#/todo/${pick}"]')`;
  // A click centres what it presses, so the link is centred before it is measured.
  await app.page.evaluate(`${link}.scrollIntoView({ block: "center" })`);
  await app.page.evaluate(SETTLED);
  const at = `${link}.getBoundingClientRect().top`;
  const columns = `getComputedStyle(document.querySelector(".todosparts")).gridTemplateColumns.split(" ").length`;
  assert.equal(await app.page.evaluate<number>(columns), 2, "the list alone stands in two columns");
  const before = await app.page.evaluate<number>(at);
  assert.ok(await app.page.evaluate<number>(`window.scrollY`) > 0, "the document scrolled to the row");
  await openTodo(app.page, pick);
  await app.page.waitFor(`${HERE} === "#/todo/${pick}" && ${beside}`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<number>(columns), 1, "beside a todo the list stands in one column");
  const opened = await app.page.evaluate<number>(at);
  console.log(`link top ${before} -> ${opened}`);
  assert.ok(Math.abs(opened - before) < 1, `the clicked link moved when its todo opened beside it: ${before} to ${opened}`);
  // A click that focuses nothing (a button in Safari, a tap): what anchors the list is what the person sees, not the keyboard.
  await app.page.evaluate(`document.activeElement?.blur()`);
  await app.page.click(".prosopon-tile .todoview .todobody");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".todospane").contains(document.activeElement)`), false, "the list has the keyboard");
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${HERE} === "#/" && !document.querySelector("#view").classList.contains("prosopon-tiled") && document.querySelector(".todoview") === null`);
  await app.page.evaluate(SETTLED);
  const back = await app.page.evaluate<number>(at);
  console.log(`link top after Back ${back}`);
  assert.ok(Math.abs(back - before) < 1, `Back did not put the list where it was: ${before} to ${back}`);
  await app.resize(PHONE);
});

app.scene("at 390 x 470 px the add sheet's button is above the line at the bottom, and with the keyboard up the sheet ends where the keyboard begins and the bar is hidden", async () => {
  await app.resize([390, 470]);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(`${listed} && document.querySelector("${ADD_HANDLE}") !== null`);
  await app.page.click(ADD_HANDLE);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
  const covered = `(() => { const b = document.querySelector(".addbtn"); const r = b.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) !== b && !b.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`;
  await app.page.evaluate(`document.querySelector(".addbtn").scrollIntoView({ block: "nearest" })`);
  assert.equal(await app.page.evaluate<boolean>(covered), false, "nothing covers the Add button, the line at the bottom included");
  // The keyboard as the browser reports it: the visual viewport is 200 px shorter than the window.
  await app.page.evaluate(`(() => {
    Object.defineProperty(window.visualViewport, "height", { configurable: true, get: () => window.innerHeight - 200 });
    document.querySelector(".prosopon-sourcefield-text").focus();
    window.visualViewport.dispatchEvent(new Event("resize"));
  })()`);
  await app.page.waitFor(`document.querySelector("#bar").getClientRects().length === 0`);
  const foot = await app.page.evaluate<number>(`Math.round(document.querySelector("[data-layer=add] .prosopon-sheet").getBoundingClientRect().bottom)`);
  assert.equal(foot, 270, "the sheet's foot is where the keyboard begins");
  await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
});

app.scene("a write in flight when its tile goes still lands, and says so", async () => {
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Defer me while away", 7);
  const other = await addTodo(app.page, "Read me meanwhile");
  await app.resize([1440, 900]);
  await openTodo(app.page, id);
  await app.page.waitFor(`${beside} && document.querySelector(".deferbox .prosopon-fold") !== null`, { timeout: 20000 });
  await app.page.click(".deferbox .prosopon-fold");
  const future = new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  await app.page.evaluate(`(() => { const n = document.querySelector(".deferbox input[type=date]"); n.value = "${future}"; n.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  // The tab's handing of the deferral to the box is held: the todo's tile is closed before the box has it.
  const release = await app.page.holdRequests(["/api/life/objects"]);
  await tapped(app.page, ".deferbox .addbtn");
  await app.page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent.includes("Put off to") === true`, { timeout: 15000 });
  await app.page.untilHeld();
  await reveal(app.page, other);
  await openTodo(app.page, other);
  await app.page.waitFor(`${HERE} === "#/todo/${other}" && document.querySelector(".prosopon-tile .todoview") !== null`, { timeout: 20000 });
  await release();
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${id}")?.value === 1)`, { timeout: 15000 });
  await app.resize(PHONE);
});


// The place in the document of every row above `id`, so a notice that moved the content would show, whatever the scroll does.
const ROWS_ABOVE = (id: string): string =>
  `(() => { const top = document.querySelector('${row(id)}')?.getBoundingClientRect().top ?? Infinity; return Object.fromEntries([...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].filter((r) => r.getBoundingClientRect().top < top).map((r) => [r.dataset.todo, r.getBoundingClientRect().top + scrollY])); })()`;
const TOAST_UP = `document.getElementById("toast")?.hidden === false && document.querySelector("#toast .prosopon-toastact") !== null`;

async function rowsAboveHold(id: string, tap: () => Promise<void>): Promise<void> {
  const before = await app.page.evaluate<Record<string, number>>(ROWS_ABOVE(id));
  assert.ok(Object.keys(before).length > 0, "rows stand above the tapped one");
  await tap();
  // The notice and the list drawn without the todo: the reading that drops it can land before or after the notice.
  await app.page.waitFor(`${TOAST_UP} && document.querySelector('[data-todo="${id}"]') === null`, { timeout: 15000 });
  const after = await app.page.evaluate<Record<string, number>>(`Object.fromEntries([...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].map((r) => [r.dataset.todo, r.getBoundingClientRect().top + scrollY]))`);
  for (const [todo, y] of Object.entries(before)) assert.equal(after[todo], y, `the row ${todo} moved from ${y} to ${after[todo]} when the notice appeared`);
}

app.scene("the notice of a write made from a scrolled list stands in view above the line at the bottom, with its Undo, and moves no row", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Notice me from below");
  // Short enough that the list scrolls the document whatever the writer's chain holds by now.
  await app.resize([PHONE[0], 360]);
  await openInPlace(app.page, id);
  await app.page.evaluate(`document.querySelector('${row(id)}').scrollIntoView({ block: "start" })`);
  await app.page.evaluate(SETTLED);
  assert.ok((await app.page.evaluate<number>(`window.scrollY`)) > 0, "the list scrolls the document");
  await app.page.waitFor(`document.querySelector('${rowDone(id)}') !== null`, { timeout: 8000 });
  await rowsAboveHold(id, () => tapped(app.page, rowDone(id)));
  const r = await app.page.evaluate<{ top: number; bottom: number; bar: number; act: number; role: string | null }>(
    `(() => { const r = document.getElementById("toast").getBoundingClientRect(); return { top: r.top, bottom: r.bottom, bar: document.getElementById("bar").getBoundingClientRect().top, act: document.querySelector("#toast .prosopon-toastact").getBoundingClientRect().height, role: document.getElementById("toast").getAttribute("role") }; })()`,
  );
  assert.ok(r.top >= 0 && r.bottom <= r.bar, `the notice stands at ${r.top} to ${r.bottom}, not above the bar at ${r.bar}`);
  assert.ok(r.act >= 44, `the Undo is ${r.act} px tall`);
  assert.equal(r.role, "status");
  assert.ok((await app.page.evaluate<number>(`window.scrollY`)) > 0, "the page stays where it was scrolled");
  await app.resize(PHONE);
});

app.scene("at 1440 px the notice of a write made in a tile stands at the foot of that tile, within its span", async () => {
  await app.resize([1440, 500]);
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Notice me in my tile");
  await app.page.navigate(`${WRITE_BASE}/#/todo/${id}`);
  await app.page.waitFor(`document.querySelector(".prosopon-tile .todoview .act-done") !== null`, { timeout: 20000 });
  await tapped(app.page, ".prosopon-tile .todoview .act-done");
  await app.page.waitFor(TOAST_UP, { timeout: 15000 });
  const r = await app.page.evaluate<{ left: number; right: number; bottom: number; tileLeft: number; tileRight: number; tileBottom: number; act: number }>(
    `(() => { const t = document.getElementById("toast").getBoundingClientRect(); const w = document.querySelector(".todoview").closest(".prosopon-tile").getBoundingClientRect(); return { left: t.left, right: t.right, bottom: t.bottom, tileLeft: w.left, tileRight: w.right, tileBottom: Math.min(w.bottom, innerHeight), act: document.querySelector("#toast .prosopon-toastact").getBoundingClientRect().height }; })()`,
  );
  assert.ok(r.left >= r.tileLeft - 1 && r.right <= r.tileRight + 1, `the notice spans ${r.left} to ${r.right}, outside its tile ${r.tileLeft} to ${r.tileRight}`);
  assert.ok(r.bottom <= r.tileBottom && r.bottom > r.tileBottom - 100, `the notice ends at ${r.bottom}, the tile at ${r.tileBottom}`);
  assert.ok(r.act >= 44, `the Undo is ${r.act} px tall`);
  await app.resize(PHONE);
});

app.scene("with the add sheet up, its field takes a real tap at 412 and 960 px, and its scrim stands beside it, over the window", async () => {
  for (const w of [960, 412]) {
    await app.resize([w, 900]);
    await app.page.navigate(`${WRITE_BASE}/#/`);
    await app.page.waitFor(listed, { timeout: 20000 });
    await app.page.click(ADD_HANDLE);
    await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
    // The scrim and its sheet share one parent, so one stacking context orders them on every engine: the sheet above.
    const scrim = await app.page.evaluate<{ sibling: boolean; x: number; w: number; h: number }>(`(() => {
      const s = document.querySelector(".prosopon-scrim");
      const r = s.getBoundingClientRect();
      return { sibling: s.parentElement === document.querySelector("[data-layer=add] .prosopon-sheet").parentElement, x: r.x, w: r.width, h: r.height };
    })()`);
    assert.equal(scrim.sibling, true, `${w} px: the scrim is its sheet's sibling, in the one layer`);
    assert.deepEqual([scrim.x, scrim.w, scrim.h], [0, w, 900], `${w} px: the scrim covers the window`);
    // A real press at the field's middle, hit-tested: nothing covers it.
    await app.page.evaluate(`document.activeElement instanceof HTMLElement && document.activeElement.blur()`);
    await app.page.click("[data-layer=add] .prosopon-sourcefield-text");
    assert.equal(await app.page.evaluate<boolean>(`document.activeElement?.classList.contains("prosopon-sourcefield-text") === true`), true, `${w} px: the tap reached the field`);
    await app.page.screenshot(join(OUT, `layers-${w}-addsheet.png`));
    await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
    await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
  }
  await app.resize(PHONE);
});

app.scene("on a tile narrower than the window, the topic sheet stands above the tiles, at the window's middle", async () => {
  // The topic sheet over the stream, whose tile is narrower than the window by the body's gutters.
  await app.resize([1440, 900]);
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
  await app.page.waitFor(`document.querySelector(".streamround .roundtopicadd") !== null`, { timeout: 20000 });
  await app.page.click(".streamround .roundtopicadd");
  await app.page.waitFor(`document.querySelector("[data-layer=topic]") !== null`, { timeout: 8000 });
  await app.page.evaluate(SETTLED);
  const sheet = await app.page.evaluate<{ inTile: boolean; inLayer: boolean; middle: number; tile: number; inner: number }>(`(() => {
    const s = document.querySelector("[data-layer=topic]");
    const r = s.getBoundingClientRect();
    return { inTile: s.closest(".prosopon-tile") !== null, inLayer: s.closest("#layers") !== null, middle: r.x + r.width / 2, tile: document.querySelector("#view > .prosopon-tile").getBoundingClientRect().width, inner: innerWidth };
  })()`);
  assert.deepEqual({ inTile: sheet.inTile, inLayer: sheet.inLayer }, { inTile: false, inLayer: true }, "the topic sheet is the window's");
  assert.ok(sheet.tile < sheet.inner, `the stream's tile (${sheet.tile} px) is narrower than the window`);
  assert.ok(Math.abs(sheet.middle - sheet.inner / 2) <= 1, `the sheet stands at the window's middle (${sheet.middle} of ${sheet.inner})`);
  assert.equal(await app.page.evaluate<boolean>(`document.activeElement?.matches("[data-layer=topic] .prosopon-field-input") === true`), true, "its field takes the keyboard");
  await app.page.screenshot(join(OUT, "layers-1440-topicsheet.png"));
  await app.resize([1920, 900]);
  await app.page.evaluate(SETTLED);
  assert.ok(Math.abs(await app.page.evaluate<number>(`(() => { const r = document.querySelector("[data-layer=topic]").getBoundingClientRect(); return r.x + r.width / 2 - innerWidth / 2; })()`)) <= 1, "at 1,920 px too");
  await app.page.screenshot(join(OUT, "layers-1920-topicsheet.png"));
  await app.page.evaluate(`document.querySelector("[data-layer=topic] .prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("[data-layer=topic]") === null`, { timeout: 8000 });
  await app.resize(PHONE);
});

app.scene("at 960 by 900, a conversation opened from the inbox stands beside it with its composer at the tile's foot", async () => {
  await app.resize([960, 900]);
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .inboxpage") !== null`, { timeout: 20000 });
  await app.page.evaluate(`location.hash = "#/secretary/default"`);
  await app.page.waitFor(`document.querySelectorAll("#view > .prosopon-tile").length === 2 && document.querySelector(".prosopon-tile .conversation .compose") !== null`, { timeout: 20000 });
  await app.page.evaluate(SETTLED);
  // The composer is docked in its tile, which reaches the window's foot: it stands on the bar.
  const [bar, compose, tile] = await app.page.evaluate<[number, number, number]>(`(() => { const c = document.querySelector(".prosopon-tile .conversation > .pagebody > .compose"); return [document.querySelector("#bar").getBoundingClientRect().top, c.getBoundingClientRect().bottom, c.closest(".prosopon-tile").getBoundingClientRect().bottom]; })()`);
  assert.ok(Math.abs(compose - bar) <= 1, `the composer ends at ${compose}, on the bar (from ${bar})`);
  // The conversation draws no list of conversations of its own: that list is a page, opened as a tile.
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".prosopon-tile .conversation .chatsections") === null`), true, "no column squeezes the conversation");
  assert.ok(compose <= tile + 0.5, `the composer ends at ${compose}, inside its tile (to ${tile})`);
  await app.page.screenshot(join(OUT, "compose-960.png"));
  await app.resize(PHONE);
});

app.scene("on a phone, a half-typed note survives its todo going behind a message and coming back, and the list behind both is kept", async () => {
  await app.resize([412, 900]);
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  await app.page.evaluate(`window.__list = document.querySelector(".todospane").closest(".prosopon-tile")`);
  await openTodo(app.page, todos.agents.id);
  await app.page.waitFor(`document.querySelector("${source}") !== null && !window.__list.isConnected && ${running} === 2`, { timeout: 20000 });
  await app.page.evaluate(`window.__todo = document.querySelector(".todoview").closest(".prosopon-tile")`);
  const field = `.prosopon-tile .todoview #note`;
  await app.page.waitFor(`document.querySelector("${field}") !== null`);
  await app.page.type(field, "half a thought");
  await app.page.click(source);
  await app.page.waitFor(`${HERE}.startsWith("#/mail/") && !window.__todo.isConnected && ${running} === 3`, { timeout: 20000 });
  await app.page.screenshot(join(OUT, "phone-light-kept-412-behind.png"));
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${HERE} === "#/todo/${todos.agents.id}" && window.__todo.isConnected && ${running} === 2`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`window.__todo.querySelector("#note") === document.querySelector("${field}")`), true, "the note is the field it was");
  assert.equal(await app.page.evaluate<string>(`document.querySelector("${field}").value`), "half a thought", "what was typed is there");
  await app.page.screenshot(join(OUT, "phone-light-kept-412-back.png"));
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${HERE} === "#/" && window.__list.isConnected`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<number>(running), 1, "the todo Back left is let go");
});

app.scene("a list drawn again after Back takes its keys back: j moves its cursor", async () => {
  await app.resize([412, 900]);
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  await app.page.evaluate(`window.__list = document.querySelector(".todospane").closest(".prosopon-tile")`);
  // A todo opened over the list: the list is kept behind, its keys let go.
  await openTodo(app.page, todos.agents.id);
  await app.page.waitFor(`!window.__list.isConnected && ${running} === 2`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${HERE} === "#/" && window.__list.isConnected && ${running} === 1`, { timeout: 20000 });
  await app.page.evaluate(`document.activeElement?.blur()`);
  await app.page.press("j");
  await app.page.waitFor(`document.activeElement?.closest(".todospane") !== null && document.activeElement.getAttribute("data-key") !== null`, { timeout: 8000 });
});

app.scene("on a phone, a write made while the list is behind its todo lands, and the list shows it when it comes back", async () => {
  await app.resize([412, 900]);
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  const id = await addTodo(app.page, "Water the kept fern");
  await app.page.evaluate(`window.__list = document.querySelector(".todospane").closest(".prosopon-tile")`);
  await openTodo(app.page, id);
  await app.page.waitFor(`document.querySelector(".prosopon-tile .todoview .act-done") !== null && !window.__list.isConnected && ${running} === 2`, { timeout: 20000 });
  await tapped(app.page, ".prosopon-tile .todoview .act-done");
  // The list hears its store while hidden and draws nothing: a hidden page is drawn when it comes back.
  await app.page.waitFor(`document.querySelector(".prosopon-tile .todoview .act-reopen") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${HERE} === "#/" && window.__list.isConnected`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${row(id)}') === null`), true, "the done todo is not listed");
});

app.scene("fifty opens and Backs at a desk leave no node, listener, measure or running page behind", async () => {
  await openAgents(1440);
  const go = async (): Promise<void> => {
    await app.page.click(source);
    await app.page.waitFor(`document.querySelector("#view .mailmessage") !== null && ${todoDrawn}`, { timeout: 20000 });
    await app.page.evaluate(`history.back()`);
    await app.page.waitFor(`${HERE} === "#/todo/${todos.agents.id}" && ${beside}`, { timeout: 20000 });
  };
  // A first round warms the message's code and the readings it holds.
  await go();
  await app.page.evaluate(SETTLED);
  const measures = `performance.getEntriesByType("measure").length`;
  const before = { ...(await app.page.counts()), measures: await app.page.evaluate<number>(measures) };
  for (let i = 0; i < 50; i += 1) await go();
  await app.page.evaluate(SETTLED);
  const after = { ...(await app.page.counts()), measures: await app.page.evaluate<number>(measures) };
  console.log(`fifty opens and Backs: ${JSON.stringify({ before, after })}`);
  assert.equal(await app.page.evaluate<number>(running), 2, "the list and the todo run, and nothing else");
  assert.ok(after.listeners <= before.listeners, `listeners ${before.listeners} -> ${after.listeners}`);
  assert.ok(after.nodes <= before.nodes * 1.05, `nodes ${before.nodes} -> ${after.nodes}`);
  // Each name the tab measures keeps its latest `KEPT` (prosopon/measure.ts), so the count is bounded whatever the rounds.
  assert.ok(after.measures <= 256 * 12, `measures ${before.measures} -> ${after.measures}`);
});

app.scene("ten pages opened on a phone: the page in front and eight behind it run, each the element left, and the one left longest ago is let go", async () => {
  await app.resize([412, 900]);
  // A tab that holds the About page alone.
  await app.open(WRITE_BASE, "#/");
  await app.page.evaluate(`location.hash = "#/about"`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("#view .pagetitle")?.textContent === "About" && ${running} === 1`, { timeout: 20000 });
  const alone = await app.page.counts();
  // Each page drawn is held by the scene, so it can find the element again.
  const hold = `((window.__pages ??= []).push(document.querySelector("#view > .prosopon-tile")), true)`;
  await app.page.evaluate(hold);
  for (const hash of ["#/inbox", "#/secretary", "#/briefings/today", "#/mail", "#/calendar", "#/settings", "#/"]) {
    await app.page.evaluate(`location.hash = ${JSON.stringify(hash)}`);
    await app.page.waitFor(`${HERE} === ${JSON.stringify(hash)} && document.querySelectorAll("#view > .prosopon-tile").length === 1 && document.querySelector("#view .pagewaiting") === null && !window.__pages.includes(document.querySelector("#view > .prosopon-tile"))`, { timeout: 20000 });
    await app.page.evaluate(hold);
  }
  await app.page.waitFor(listed, { timeout: 20000 });
  await openTodo(app.page, todos.agents.id);
  await app.page.evaluate(hold);
  await app.page.click(source);
  await app.page.waitFor(`${HERE}.startsWith("#/mail/")`, { timeout: 20000 });
  await app.page.evaluate(SETTLED);
  const many = await app.page.counts();
  const runs = await app.page.evaluate<number>(running);
  console.log(`pages running: ${runs}; ${JSON.stringify({ alone, many })}`);
  assert.equal(runs, 9, "the message, and behind it the eight pages left last");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("#view > .prosopon-tile").length`), 1, "one page drawn on a phone");
  // Back to the Inbox: the page kept is the element left, drawn again. The About page was left before it.
  await app.page.evaluate(`location.hash = "#/inbox"`);
  await app.page.waitFor(`window.__pages[1].isConnected`, { timeout: 20000 });
  await app.page.evaluate(`location.hash = "#/about"`);
  await app.page.waitFor(`${HERE} === "#/about" && document.querySelector("#view .pagetitle")?.textContent === "About"`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`window.__pages[0].isConnected`), false, "the About page was let go and is drawn anew");
});

app.scene("the list row's Ask opens the talk about the todo", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(listed, { timeout: 20000 });
  await openInPlace(app.page, todos.agents.id);
  const capsule = await app.page.evaluate<string | null>(`[...document.querySelectorAll('${rowActs(todos.agents.id)} a')].find((a) => a.textContent.trim() === "Ask")?.getAttribute("href") ?? null`);
  assert.ok(capsule?.startsWith("#/aside/todo") === true && decodeURIComponent(capsule).endsWith(`/${todos.agents.id}`), `the row's Ask: ${String(capsule)}`);
  await app.resize(PHONE);
});
