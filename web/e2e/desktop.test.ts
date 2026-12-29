/**
 * The wide layout at desktop size, where the phone's scenes do not look: More drops a sheet whose links a press
 * reaches, the secretary's toggle keeps one place, and a hidden secretary stands in no tile. A list drawn alone scrolls
 * the document; tiles drawn together each scroll themselves, and the page under them fits the window.
 */

import assert from "node:assert/strict";

import { BACK, BASE, DESKTOP, DOOR, MIDDLE, NEWS, SETTLED, STRIP, suite, WIDE, WRITE_BASE, ROWS } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("desktop", DESKTOP);

const more = `[...document.querySelectorAll(".tabbar .tab")].find((t) => t.textContent.trim() === "More")`;

type Box = { x: number; y: number; width: number; height: number };
const box = (selector: string): Promise<Box> =>
  app.page.evaluate<Box>(
    `(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; })()`,
  );

/** The panel's Hide button once its header is drawn: the header fills when the conversation has loaded, and the button moves with it. */
const hidePlace = async (): Promise<{ at: Box; header: string }> => {
  await app.page.waitFor(`(document.querySelector("#view > .prosopon-tile .frameheader")?.textContent ?? "") !== ""`);
  await app.page.evaluate(SETTLED);
  return {
    at: await box("#view > .prosopon-tile .hidesecretary"),
    header: await app.page.evaluate<string>(`document.querySelector("#view > .prosopon-tile .frameheader").textContent`),
  };
};

app.scene("More opens a sheet whose controls are visible and take a press", async () => {
  await app.open(BASE);
  await app.page.clickNode(more);
  await app.page.waitFor(`document.querySelector("#moresheet") !== null`);
  // The row of lists is drawn once the served chains have arrived, after the first paint.
  await app.page.waitFor(`document.querySelector("#moresheet .chainrow") !== null`);
  assert.equal(await app.page.evaluate<string>(`${more}.getAttribute("aria-expanded")`), "true", "More says it is open");
  const links = await app.page.evaluate<{ text: string; shown: boolean }[]>(`[...document.querySelectorAll("#moresheet button")].map((a) => {
    const r = a.getBoundingClientRect();
    const at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return { text: a.textContent.trim(), shown: r.height > 0 && r.bottom <= innerHeight && at !== null && a.contains(at) };
  })`);
  assert.ok(links.length > 0, "the sheet holds the theme's buttons");
  assert.deepEqual(links.filter((l) => !l.shown).map((l) => l.text), [], "every button is drawn where a press reaches it");
  assert.deepEqual(
    await app.page.evaluate<boolean[]>(`[...document.querySelectorAll("#moresheet .prosopon-choice")].map((row) => {
      const fill = (o) => getComputedStyle(o).backgroundColor;
      const chosen = row.querySelector("[aria-selected=true]");
      return chosen !== null && [...row.children].every((o) => o === chosen || fill(o) !== fill(chosen));
    })`),
    [true, true],
    "the chosen store and the chosen theme are filled, and no other option is",
  );
  await app.page.click("#moresheet .themerow [aria-selected=true]");
  assert.equal(await app.page.evaluate<string | null>(`document.querySelector("#moresheet .themerow [aria-selected=true]")?.getAttribute("aria-selected") ?? null`), "true", "a press on a theme keeps it");
  await app.page.evaluate(`document.querySelector("#moresheet > .prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("#moresheet") === null`);
});

app.scene("More opens the palette, for a device with no keyboard", async () => {
  await app.open(BASE);
  await app.page.clickNode(more);
  await app.page.waitFor(`document.querySelector("#moresheet") !== null`);
  await app.page.clickNode(`document.querySelector("#moresheet .moreopen")`);
  await app.page.waitFor(`document.querySelector("#moresheet") === null && document.querySelector('#sheet input[placeholder^="Go to a page"]') !== null`);
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelector("#sheet [data-layer]") === null`);
});

// First in the file that touches the secretary, so the person has said nothing yet.
app.scene("at 1440 px the strip holds still across pages, the todo read is the widest column, and an unused secretary is hidden", async () => {
  await app.resize(WIDE);
  const strips: Box[][] = [];
  for (const [hash, ready] of [
    ["#/", `document.querySelector("${ROWS}") !== null`],
    ["#/inbox", `document.querySelector("#view h1") !== null`],
    ["#/secretary/default", `document.querySelector("#view .pagetitle") !== null`],
    ["#/about", `document.querySelector(".aboutversion") !== null`],
  ] as const) {
    await app.page.navigate(`${BASE}/${hash}`);
    await app.page.waitFor(ready);
    // The word of the tab in view is heavier, so the row's own width is not compared.
    strips.push([await box(STRIP), { ...(await box("#tabbar")), width: 0 }, await box(NEWS)]);
  }
  assert.deepEqual(strips.slice(1), strips.slice(0, -1), "the strip, its tabs and its middle are where they were on every page");
  await app.page.navigate(`${BASE}/#/todo/${todos.flat.id}`);
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled .todoview .todobody") !== null`);
  // Nothing in the conversation is about this todo, so the strip offers its door and no tile holds the secretary.
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null`);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("#view .panelbody").length`), 0, "a hidden secretary stands in no tile");
  const list = await box(".prosopon-tile:has(.todospane)");
  const pane = await box(".prosopon-tile:has(.todoview)");
  assert.ok(pane.width > list.width, `the todo (${pane.width} px) is wider than the list (${list.width} px)`);
  await app.resize(DESKTOP);
});

// The address is the whole root's print: the workspace left holds its two tiles in it.
app.scene("at 1440 px a reload restores the tiles of the workspace left, and Back returns to it", async () => {
  await app.resize(WIDE);
  await app.page.navigate(`${BASE}/#/todo/${todos.flat.id}`);
  const two = `document.querySelector(".prosopon-tile .todospane") !== null && document.querySelector(".prosopon-tile .todoview .todobody") !== null`;
  const lit = `document.querySelector(".tabbar .tab.active .tablabel")?.textContent`;
  await app.page.waitFor(two);
  await app.page.clickText(".tabbar .tab .tablabel", "Inbox");
  await app.page.waitFor(`${lit} === "Inbox" && location.hash.startsWith("#/inbox~")`);
  await app.page.reload();
  await app.page.waitFor(`${lit} === "Inbox"`);
  await app.page.clickText(".tabbar .tab .tablabel", "Todos");
  await app.page.waitFor(two);
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`${lit} === "Inbox"`);
  await app.resize(DESKTOP);
});

// The list no longer fits beside the todo and the secretary, so it stands behind them rather than squeeze either.
app.scene("at 1100 px with the secretary open, the todo stands beside it under the way back to the list, and hiding it brings the list back", async () => {
  await app.resize(MIDDLE);
  await app.page.navigate(`${BASE}/#/todo/${todos.flat.id}`);
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled .todoview .todobody") !== null`);
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null`);
  await app.page.click(DOOR);
  await app.page.waitFor(`(document.querySelector("#view.prosopon-tiled .prosopon-tile .panelbody .frameheader")?.textContent ?? "") !== "" && document.querySelector("${BACK}")?.textContent.includes("Todos") === true && document.querySelector("#view .todospane") === null`);
  const pane = await box(".prosopon-tile:has(.todoview)");
  assert.ok(pane.x + pane.width <= (await box(".prosopon-tile:has(.panelbody)")).x + 0.5, "the todo stands before the secretary");
  await app.page.click("#view > .prosopon-tile .hidesecretary");
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled .prosopon-tile .todospane") !== null && document.querySelector("#view .panelbody") === null`);
  // The door is back, a real button where the secretary is not drawn.
  await app.page.waitFor(`(document.querySelector("${DOOR}")?.getBoundingClientRect().width ?? 0) > 0`);
  await app.resize(DESKTOP);
});

app.scene("the secretary's doors keep their places, a hidden secretary stands in no tile, and tiles drawn together fit the window", async () => {
  // A page of many things: its door is the strip's under the wide chrome.
  await app.open(WRITE_BASE, "#/");
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null`);
  const door = await box(DOOR);
  await app.page.click(DOOR);
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .panelbody") !== null && document.querySelector("${DOOR}") === null`);
  assert.ok((await box(".prosopon-tile:has(.panelbody)")).width > 0, "an open secretary has its tile");
  assert.equal(await app.page.evaluate<string | null>(`document.querySelector("#view > .prosopon-tile .panelbody").getAttribute("aria-label")`), "Secretary", "a named region");
  const hide = await hidePlace();
  await app.page.click("#view > .prosopon-tile .hidesecretary");
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null && document.querySelector("#view .panelbody") === null`);
  assert.deepEqual(await box(DOOR), door, "the door is where it was");
  await app.page.click(DOOR);
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .panelbody") !== null`);
  const again = await hidePlace();
  assert.deepEqual(again.at, hide.at, `and its Hide where it was: first read under "${hide.header}", then under "${again.header}"`);
  await app.page.click("#view > .prosopon-tile .hidesecretary");
  await app.page.waitFor(`document.querySelector("#view .panelbody") === null`);
  // A page about one thing: its door is the strip's too, where it was.
  await app.page.evaluate(`location.hash = "#/todo/${todos.flat.id}"`);
  await app.page.waitFor(`document.querySelector("#view .todoview") !== null && document.querySelector("${DOOR}") !== null`);
  assert.deepEqual(await box(DOOR), door, "the door on a todo is where it is on the list");
  const fits = `document.querySelector("#view").classList.contains("prosopon-tiled") && document.documentElement.scrollHeight <= innerHeight`;
  await app.page.waitFor(fits);
  await app.page.click(DOOR);
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .panelbody") !== null`);
  await app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())))`);
  await app.page.waitFor(fits);
  await app.page.click("#view > .prosopon-tile .hidesecretary");
  await app.page.waitFor(`document.querySelector("#view .panelbody") === null`);
});
