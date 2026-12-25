/**
 * The route is a register and the browser's history is its log: back after
 * going somewhere is the place as it was left, drawn again from the readings
 * and the ui registers alone, and a deep link is a route printed.
 */

import assert from "node:assert/strict";

import { BASE, DESKTOP, PHONE, SETTLED, openInPlace, reveal, row, suite } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("history");

// The view as drawn, the window's scroll and the keyed node that has the keyboard: what back must give back.
// The tree's data-at names the reading that priced it, so a later reading restamps it without changing the list. A
// ranked store's prices move with the clock, so a row's data-worth differs in its far digits between two readings.
const VIEW = `({
  html: (() => { const v = document.querySelector("#view").cloneNode(true); v.querySelector(".tree")?.removeAttribute("data-at"); v.querySelectorAll("[data-worth]").forEach((n) => n.removeAttribute("data-worth")); return new XMLSerializer().serializeToString(v); })(),
  scroll: Math.round(window.scrollY),
  focus: document.activeElement?.closest("[data-key]")?.getAttribute("data-key") ?? "",
  hash: location.hash,
})`;
type View = { html: string; scroll: number; focus: string; hash: string };

const listed = `document.querySelectorAll(".tree .row").length > 0`;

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
  await app.page.evaluate(`document.querySelector('${row(todos.agents.id)} .rowmain').focus({ preventScroll: true })`);
  await app.page.evaluate(`window.scrollTo(0, 120)`);
  await app.page.waitFor(`Math.round(window.scrollY) === 120`);
  const before = await app.page.evaluate<View>(VIEW);
  assert.notEqual(before.focus, "", "a row has the keyboard");

  // A link followed as a script follows one: neither the focus nor the scroll moves before the place is left.
  await app.page.evaluate(`document.querySelector('.rowopen[data-todo="${todos.urgent.id}"] a.capsule.primary').click()`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector(".todoview") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  // The rows draw from the fold at once and the reading lands after them; the list compared is the one it lands on.
  await app.page.waitFor(`location.hash === "#/" && ${listed} && document.querySelector(".tree").getAttribute("data-at") !== ""`);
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
    await reveal(app.page, todos.urgent.id);
    const pick = await app.page.evaluate<string>(`[...document.querySelectorAll(".tree .row")].at(-2).dataset.todo`);
    await openInPlace(app.page, pick);
    const link = `.rowopen[data-todo="${pick}"] a.capsule.primary`;
    await app.page.evaluate(`document.querySelector('${link}').scrollIntoView({ block: "center" })`);
    await app.page.evaluate(SETTLED);
    const at = `({ scroll: Math.round(window.scrollY), top: Math.round(document.querySelector('${row(pick)}').getBoundingClientRect().top) })`;
    const before = await app.page.evaluate<{ scroll: number; top: number }>(at);
    assert.ok(before.scroll > height, `the row is more than a window down the list: ${before.scroll}`);
    const heights = await app.page.evaluate<number[]>(`[...document.querySelectorAll('.rowopen[data-todo="${pick}"] .rowacts > *')].map((b) => b.getBoundingClientRect().height)`);
    assert.ok(heights.length > 1 && heights.every((h) => h >= 44), `each act of the opened row is a finger high: ${heights.join(", ")}`);
    await app.page.click(link);
    await app.page.waitFor(`document.querySelector(".todoview") !== null`, { timeout: 20000 });
    await app.page.evaluate(SETTLED);
    await app.page.evaluate(`history.back()`);
    await app.page.waitFor(`location.hash === "#/" && document.querySelector('${row(pick)}') !== null`);
    await app.page.evaluate(SETTLED);
    assert.deepEqual(await app.page.evaluate(at), before, "the list stands where it stood");
  } finally {
    await app.page.textSize(16);
    await app.page.viewport(PHONE[0], PHONE[1]);
  }
});

app.scene("a deep link is a route printed, and its back is the fallback in its place", async () => {
  await app.page.navigate("about:blank");
  await app.page.navigate(`${BASE}/#/todo/${todos.urgent.id}`);
  await app.page.waitFor(`document.querySelector(".prosopon-tilelines .prosopon-crumbs .back") !== null && document.querySelector(".prosopon-tile .todoview") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(`location.hash`), `#/todo/${todos.urgent.id}`);
  const length = await app.page.evaluate<number>(`history.length`);
  const [back = 0, page = 0] = await app.page.evaluate<number[]>(`[".prosopon-tilelines .prosopon-crumbs .back", ".prosopon-tile .todoview"].map((at) => document.querySelector(at).getBoundingClientRect().left)`);
  assert.ok(back <= page, `the way back starts no further in than the page under it: ${back}, ${page}`);
  await app.page.click(".prosopon-tilelines .prosopon-crumbs .back");
  await app.page.waitFor(`location.hash === "#/" && ${listed}`);
  assert.equal(await app.page.evaluate<number>(`history.length`), length, "nothing lay behind the link, so back wrote no entry");
});

app.scene("a hash typed by hand is a place in the log, and a page that only forwards is never one", async () => {
  await app.page.navigate(`${BASE}/#/about`);
  await app.page.waitFor(`document.querySelector("#view .pagetitle") !== null`);
  await app.page.evaluate(`location.hash = "#/secretary?ref=todo:life/${todos.urgent.id}"`);
  await app.page.waitFor(`location.hash.startsWith("#/secretary/default?ref=")`, { timeout: 15000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/about"`);
});

app.scene("on a desktop, back from a todo beside the list closes its tile and keeps the list mounted", async () => {
  await app.page.viewport(DESKTOP[0], DESKTOP[1]);
  await app.page.navigate(`${BASE}/#/`);
  await app.page.waitFor(listed);
  await app.page.evaluate(`document.querySelector(".tree").dataset.mark = "kept"`);
  await reveal(app.page, todos.urgent.id);
  await app.page.click(`${row(todos.urgent.id)} .rowmain`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.urgent.id}" && document.querySelector("#view.prosopon-tiled .prosopon-tile .todoview") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/" && document.querySelector("#view:not(.prosopon-tiled) .todospane") !== null && document.querySelector(".todoview") === null`);
  assert.equal(await app.page.evaluate<string | undefined>(`document.querySelector(".tree").dataset.mark`), "kept");
  await app.page.viewport(PHONE[0], PHONE[1]);
});
