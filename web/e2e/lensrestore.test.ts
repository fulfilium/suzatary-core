/**
 * A page opens where the owner left it: the Inbox, scrolled with a card's details open, is the same after going to
 * another page and back, and after a reload. The folds open are kept by what each is about, so a fold that appears above
 * the opened one does not change which fold is open.
 */

import assert from "node:assert/strict";

import { PHONE, PROPOSED_BASE, suite } from "./harness";

const app = await suite("lensrestore", PHONE, "Reads");

const CARD = `.inboxpage .proposal[data-conversation="triage"] .proposaldetails`;
const FOLD = `${CARD} .fold`;

/** The offset the document stands at, and whether the card's details are open. */
const STANDING = `({ y: Math.round(window.scrollY), open: document.querySelector(${JSON.stringify(FOLD)})?.getAttribute("aria-expanded") === "true" })`;
type Standing = { y: number; open: boolean };

/** The shelf this device keeps holds the Inbox at `y`: the kept place is written once the box has rested. */
const KEPT_AT = (y: number): string =>
  `(() => { const k = Object.keys(localStorage).find((n) => n.endsWith("kept/places")); const s = k === undefined ? "" : localStorage.getItem(k) ?? ""; return s.includes('"route":"inbox"') && s.includes('"y":${y}'); })()`;

const DRAWN = `document.querySelector(${JSON.stringify(FOLD)}) !== null`;

/** The Inbox's entry on the shelf: the folds it names open, and the key of the register that holds the shelf. */
const SHELF = `(() => { const k = Object.keys(localStorage).find((n) => n.endsWith("kept/places")); const s = k === undefined ? "[]" : localStorage.getItem(k) ?? "[]"; return { key: k ?? "", open: JSON.parse(s).find((e) => e.route === "inbox")?.rested.open ?? [] }; })()`;
type Shelved = { key: string; open: string[] };

app.scene("the Inbox opens at the offset and with the card's details it was left with, after another page and after a reload", async () => {
  // A short window, so that the page scrolls.
  await app.page.viewport(PHONE[0], 300);
  await app.page.navigate(`${PROPOSED_BASE}/#/inbox`);
  await app.page.waitFor(DRAWN, { timeout: 20000 });
  await app.page.click(FOLD);
  await app.page.waitFor(`document.querySelector(${JSON.stringify(FOLD)}).getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  const room = await app.page.evaluate<number>(`document.scrollingElement.scrollHeight - document.scrollingElement.clientHeight`);
  assert.ok(room > 40, `the page scrolls: ${room}px of room`);
  const to = Math.min(room, 120);
  await app.page.evaluate(`window.scrollTo(0, ${to})`);
  await app.page.waitFor(`Math.round(window.scrollY) === ${to}`);
  await app.page.waitFor(KEPT_AT(to), { timeout: 8000 });
  const left = await app.page.evaluate<Standing>(STANDING);
  assert.deepEqual(left, { y: to, open: true });

  // Another page, then back by the address: the page is drawn anew, from the shelf.
  await app.page.evaluate(`location.hash = "#/about"`);
  await app.page.waitFor(`location.hash === "#/about" && document.querySelector("#view .pagetitle") !== null`, { timeout: 20000 });
  await app.page.evaluate(`location.hash = "#/inbox"`);
  await app.page.waitFor(DRAWN, { timeout: 20000 });
  await app.page.waitFor(`${STANDING}.open === true && ${STANDING}.y === ${to}`, { timeout: 8000 });
  assert.deepEqual(await app.page.evaluate<Standing>(STANDING), left, "back by the address is the place it was left");

  // A reload reads the same shelf from the device.
  await app.page.navigate(`${PROPOSED_BASE}/#/inbox`);
  await app.page.waitFor(DRAWN, { timeout: 20000 });
  await app.page.waitFor(`${STANDING}.open === true && ${STANDING}.y === ${to}`, { timeout: 8000 });
  assert.deepEqual(await app.page.evaluate<Standing>(STANDING), left, "a reload is the place it was left");
});

app.scene("a fold that appears above the opened one does not change which fold is open after a restore", async () => {
  await app.page.navigate(`${PROPOSED_BASE}/#/inbox`);
  await app.page.waitFor(DRAWN, { timeout: 20000 });
  await app.page.click(FOLD);
  await app.page.waitFor(`document.querySelector(${JSON.stringify(FOLD)}).getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  await app.page.waitFor(`${SHELF}.open.length === 1`, { timeout: 8000 });
  const shelved = await app.page.evaluate<Shelved>(SHELF);
  assert.match(shelved.open[0] ?? "", /^details:triage\/\d+$/, "the fold is named by its card, never by its place on the page");

  // The shelf as it would stand if folds had come and gone above this one: names of folds this page does not hold now.
  const named = JSON.stringify([...shelved.open, "details:gone/0", "setup", "settled"]);
  await app.page.evaluate(
    `(() => { const k = ${JSON.stringify(shelved.key)}; const s = JSON.parse(localStorage.getItem(k)); s.find((e) => e.route === "inbox").rested.open = ${named}; localStorage.setItem(k, JSON.stringify(s)); })()`,
  );
  await app.page.navigate(`${PROPOSED_BASE}/#/inbox`);
  await app.page.waitFor(DRAWN, { timeout: 20000 });
  await app.page.waitFor(`document.querySelector(${JSON.stringify(FOLD)}).getAttribute("aria-expanded") === "true"`, { timeout: 8000 });
  const open = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll(".inboxpage .proposaldetails .fold")].filter((f) => f.getAttribute("aria-expanded") === "true").map((f) => f.closest(".proposal")?.getAttribute("data-conversation") ?? "")`,
  );
  assert.deepEqual(open, ["triage"], "the card the shelf names is open, and no other card is");
});
