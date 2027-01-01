/**
 * The wide layout at desktop size, where the phone's scenes do not look: the strip and the line at the bottom keep one
 * place, and a reload keeps what Home has open. A page drawn alone scrolls the document; windows drawn together each
 * scroll themselves, and the page under them fits the window.
 */

import assert from "node:assert/strict";

import { BASE, DESKTOP, NEWS, ROWS, STRIP, WIDE, fromHome, suite } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("desktop", DESKTOP);

type Box = { x: number; y: number; width: number; height: number };
const box = (selector: string): Promise<Box> =>
  app.page.evaluate<Box>(
    `(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; })()`,
  );

app.scene("at 1440 px the strip and the bar hold still across pages, and two windows fit the screen", async () => {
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
    strips.push([await box(STRIP), await box("#bar"), await box(NEWS)]);
  }
  assert.deepEqual(strips.slice(1), strips.slice(0, -1), "the strip, its middle and the bar are where they were on every page");
  await app.page.navigate(`${BASE}/#/todo/${todos.flat.id}`);
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled .todoview .todobody") !== null`);
  await app.page.waitFor(`document.querySelectorAll("#view > .prosopon-tile").length === 2 && document.documentElement.scrollHeight <= innerHeight`);
  await app.resize(DESKTOP);
});

app.scene("at 1440 px a reload keeps what Home has open, and Back returns to the page before", async () => {
  await app.resize(WIDE);
  await app.page.navigate(`${BASE}/#/todo/${todos.flat.id}`);
  const todo = `document.querySelector(".prosopon-tile .todoview .todobody") !== null`;
  const kept = `document.querySelector('#bar a[data-open][href="#/todo/${todos.flat.id}"]') !== null`;
  await app.page.waitFor(`${todo} && ${kept}`);
  await fromHome(app.page, "#/inbox");
  await app.page.waitFor(`location.hash === "#/inbox"`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("#view .inboxpage") !== null && ${kept}`);
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/todo/${todos.flat.id}" && ${todo}`);
  await app.resize(DESKTOP);
});
