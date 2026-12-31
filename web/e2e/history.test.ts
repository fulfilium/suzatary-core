/**
 * The route is a register and the browser's history is its log: back after
 * going somewhere is the place as it was left, drawn again from the readings
 * and the ui registers alone, and a deep link is a route printed.
 */

import assert from "node:assert/strict";

import { BACK, BASE, DESKTOP, PHONE, SETTLED, WRITE_BASE, everyTodo, openInPlace, openInbox, openTodo, reveal, statePicture, suite, ROWS, rowTitle, rowActs } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("history");

// The view as drawn, the window's scroll and the keyed node that has the keyboard: what back must give back.
const VIEW = `({
  html: new XMLSerializer().serializeToString(document.querySelector("#view")),
  scroll: Math.round(window.scrollY),
  focus: document.activeElement?.closest("[data-key]")?.getAttribute("data-key") ?? "",
  hash: location.hash,
})`;
type View = { html: string; scroll: number; focus: string; hash: string };

const listed = `document.querySelector("${ROWS}") !== null`;

app.scene("back after going to a todo is the list as it was left, and forward is the todo again", async () => {
  await app.page.viewport(PHONE[0], 520);
  // The Inbox badge lands on its own time, so the list is read only once it has; it counts the Inbox's cards and cardless lines.
  await app.page.navigate(`${BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`);
  const waits = await app.page.evaluate<number>(`document.querySelectorAll(".inboxpage .batch, .inboxpage .proposal, .inboxpage .unplaced .problem").length + [...document.querySelectorAll(".inboxpage .setupgroup")].reduce((n, g) => n + Number(g.getAttribute("data-setup")), 0)`);
  await app.page.navigate(`${BASE}/#/`);
  // The add sheet's groups and how far setup is are readings too, drawn once the box has answered.
  await app.page.waitFor(`${listed} && (document.querySelector('.tabbar a.tab[href^="#/inbox"] .tabbadge')?.textContent ?? "0") === "${waits}" && document.querySelector(".setupunfinished") !== null`);
  await openInPlace(app.page, todos.urgent.id);
  await reveal(app.page, todos.agents.id);
  await app.page.evaluate(`document.querySelector('${rowTitle(todos.agents.id)}').focus({ preventScroll: true })`);
  // The painter marks a row that opens with `data-came` until its animation is over.
  await app.page.waitFor(`document.querySelector("[data-came]") === null`);
  await app.page.evaluate(`window.scrollTo(0, 120)`);
  await app.page.waitFor(`Math.round(window.scrollY) === 120`);
  const before = await app.page.evaluate<View>(VIEW);
  assert.notEqual(before.focus, "", "a row has the keyboard");

  // A link followed as a script follows one: neither the focus nor the scroll moves before the place is left.
  await app.page.evaluate(`document.querySelector('${rowActs(todos.urgent.id)} a[href^="#/todo/"]').click()`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector(".todoview") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/" && ${listed}`);
  const restored = `document.activeElement?.closest("[data-key]")?.getAttribute("data-key") === ${JSON.stringify(before.focus)} && Math.round(window.scrollY) === ${before.scroll}`;
  await app.page.waitFor(restored, { timeout: 8000 }).catch(async (e: unknown) => {
    const now = await app.page.evaluate<View>(VIEW);
    throw new Error(`${String(e)}; now focus ${now.focus} scroll ${now.scroll}, was ${before.focus} ${before.scroll}`);
  });
  const after = await app.page.evaluate<View>(VIEW);
  const at = [...after.html].findIndex((c, i) => c !== before.html[i]);
  assert.equal(after.html, before.html, `the same readings and registers draw the same list; first differs at ${at}: ${before.html.slice(at - 200, at + 200)} | now ${after.html.slice(at - 200, at + 300)}`);
  assert.deepEqual(after, before, "scrolled and focused where it was");

  await app.page.evaluate(`history.forward()`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector(".todoview") !== null`, { timeout: 20000 });
  await app.page.viewport(PHONE[0], PHONE[1]);
});

app.scene("at 150 percent text, Back from a row far down the list puts the list where it stood", async () => {
  // A short window, so that the fixture's list is more than one window long.
  const height = 480;
  await app.page.viewport(PHONE[0], height);
  await app.page.textSize(24);
  try {
    await app.page.navigate("about:blank");
    await app.page.navigate(`${BASE}/#/`);
    await app.page.waitFor(listed);
    const pick = (await everyTodo(app.page)).at(-2) ?? "";
    await openInPlace(app.page, pick);
    // The row shows its text as source until its HTML is held, and the source is a line higher.
    await app.page.waitFor(`document.querySelector(".rowdetail > .assource") === null`);
    const link = `${rowActs(pick)} a[href^="#/todo/"]`;
    await app.page.evaluate(`document.querySelector('${link}').scrollIntoView({ block: "center" })`);
    await app.page.evaluate(SETTLED);
    const at = `({ scroll: Math.round(window.scrollY), top: Math.round(document.querySelector('${rowTitle(pick)}').getBoundingClientRect().top) })`;
    const before = await app.page.evaluate<{ scroll: number; top: number }>(at);
    assert.ok(before.scroll > height, `the row is more than a window down the list: ${before.scroll}`);
    const heights = await app.page.evaluate<number[]>(`[...document.querySelectorAll('${rowActs(pick)} > *')].map((b) => b.getBoundingClientRect().height)`);
    assert.ok(heights.length > 1 && heights.every((h) => h >= 44), `each act of the opened row is a finger high: ${heights.join(", ")}`);
    await app.page.click(link);
    await app.page.waitFor(`document.querySelector(".todoview") !== null`, { timeout: 20000 });
    await app.page.evaluate(SETTLED);
    await app.page.evaluate(`history.back()`);
    await app.page.waitFor(`location.hash === "#/" && document.querySelector('${rowTitle(pick)}') !== null`);
    await app.page.evaluate(SETTLED);
    assert.deepEqual(await app.page.evaluate(at), before, "the list stands where it stood");
  } finally {
    await app.page.textSize(16);
    await app.page.viewport(PHONE[0], PHONE[1]);
  }
});

app.scene("a link in the Inbox opens inside its tab, and Back is the Inbox where it was left", async () => {
  await app.page.viewport(412, 520);
  await openInbox(app.page, WRITE_BASE);
  const link = `.inboxpage .proposal a[href="#/secretary/undo"]`;
  await app.page.waitFor(`document.querySelector('${link}') !== null && document.querySelector(".tabbar .tabbadge") !== null`);
  await app.page.evaluate(`document.querySelector('${link}').scrollIntoView({ block: "center" })`);
  await app.page.evaluate(SETTLED);
  const bar = `[...document.querySelectorAll(".tabbar > .tab")].map((tab) => [tab.textContent.trim(), tab.getAttribute("href"), tab.classList.contains("active")])`;
  const before = await app.page.evaluate<unknown[][]>(bar);
  const scroll = await app.page.evaluate<number>(`Math.round(window.scrollY)`);
  assert.ok(scroll > 0, "the Inbox is scrolled");
  assert.deepEqual(before.filter(([, , lit]) => lit).map(([, href]) => href), ["#/inbox"]);
  await statePicture(app.page, "tab", "1-inbox");

  await app.page.click(link);
  await app.page.waitFor(`document.querySelector(".transcriptcontent") !== null`, { timeout: 20000 });
  assert.deepEqual(await app.page.evaluate(bar), before, "the bar is the Inbox's, its count too");
  await statePicture(app.page, "tab", "2-opened");

  const opened = await app.page.evaluate<string>(`location.hash`);
  await app.page.click(".tabbar > .tab");
  await app.page.waitFor(`${listed} && document.querySelector(".transcriptcontent") === null`);
  await statePicture(app.page, "tab", "3-another-tab");
  await app.page.click('.tabbar > .tab[href="#/inbox"]');
  await app.page.waitFor(`location.hash === ${JSON.stringify(opened)} && document.querySelector(".transcriptcontent") !== null`, { timeout: 20000 });
  await statePicture(app.page, "tab", "4-its-tab-again");
  await app.page.evaluate(`history.go(-3)`);
  await app.page.waitFor(`location.hash === "#/inbox" && document.querySelector('${link}') !== null`);
  await app.page.evaluate(SETTLED);
  assert.deepEqual(await app.page.evaluate(bar), before);
  assert.equal(await app.page.evaluate(`Math.round(window.scrollY)`), scroll, "the Inbox stands where it stood");
  await statePicture(app.page, "tab", "5-back");

  await app.page.viewport(1200, 800);
  await app.page.click(link);
  await app.page.waitFor(`document.querySelector(".transcriptcontent") !== null`, { timeout: 20000 });
  await statePicture(app.page, "tab", "6-opened-at-1200");
  await app.page.viewport(PHONE[0], PHONE[1]);
});

app.scene("a deep link is a route printed, and the way above it leads to the list, from which Back is the page again", async () => {
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}/#/todo/${todos.urgent.id}`);
  await app.page.waitFor(`document.querySelector("${BACK}") !== null && document.querySelector(".prosopon-tile .todoview") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(`location.hash`), `#/todo/${todos.urgent.id}`);
  const length = await app.page.evaluate<number>(`history.length`);
  const [back = 0, page = 0] = await app.page.evaluate<number[]>(`["${BACK}", ".prosopon-tile .todoview"].map((at) => document.querySelector(at).getBoundingClientRect().left)`);
  assert.ok(back <= page, `the way back starts no further in than the page under it: ${back}, ${page}`);
  await app.page.click(BACK);
  await app.page.waitFor(`location.hash.startsWith("#/~") && ${listed}`);
  assert.equal(await app.page.evaluate<number>(`history.length`), length + 1, "the press is a step of the history");
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector(".prosopon-tile .todoview") !== null`);
});

app.scene("a hash typed by hand is a place in the log, and an address with a parameter no page reads opens its page", async () => {
  await app.page.navigate(`${BASE}/#/about`);
  await app.page.waitFor(`document.querySelector("#view .pagetitle") !== null`);
  await app.page.evaluate(`location.hash = "#/secretary?ref=todo:life/${todos.urgent.id}"`);
  await app.page.waitFor(`document.querySelector("#view .pagetitle")?.textContent === "Secretary" && document.querySelector(".tabbar [aria-current='page']")?.textContent.includes("Secretary") === true`, { timeout: 15000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/about"`);
});

app.scene("on a desktop, back from a todo beside the list closes its tile and keeps the list mounted", async () => {
  await app.page.viewport(DESKTOP[0], DESKTOP[1]);
  await app.page.navigate(`${BASE}/#/`);
  await app.page.waitFor(listed);
  await app.page.evaluate(`document.querySelector(".todosparts").dataset.mark = "kept"`);
  await reveal(app.page, todos.urgent.id);
  await openTodo(app.page, todos.urgent.id);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector("#view.prosopon-tiled .prosopon-tile .todoview") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/" && document.querySelector("#view:not(.prosopon-tiled) .todospane") !== null && document.querySelector(".todoview") === null`);
  assert.equal(await app.page.evaluate<string | undefined>(`document.querySelector(".todosparts").dataset.mark`), "kept");
  await app.page.viewport(PHONE[0], PHONE[1]);
});
