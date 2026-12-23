/**
 * The Todos page answers "what do I do next?": the open todos in the box's order, the most urgent on the first screen
 * of a phone, and one search over every todo. The order is checked against the box's own prices, because the claim is
 * that the core in the tab orders as the box does.
 */

import assert from "node:assert/strict";

import { BASE, PHONE, ROWS, WRITE_BASE, everyTodo, openInPlace, openSearch, row, rowActs, shownTodos, suite } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("list");

app.scene("the actions stand in the order of the box's prices", async () => {
  await app.open(BASE);
  await everyTodo(app.page);
  const next = await app.page.evaluate<string[]>(`[...document.querySelectorAll('.unfolds-title[data-field^="next|"]')].map((r) => r.dataset.todo)`);
  assert.ok(next.length > 3, `${next.length} actions`);
  const priced = await app.page.evaluate<Record<string, number>>(
    `fetch("/api/life/prices").then((r) => r.json()).then((b) => Object.fromEntries(b.prices.map((p) => [p.todo, "open" in p.price ? p.price.open.price : 0])))`,
  );
  const prices = next.map((todo) => priced[todo] ?? Number.NaN);
  assert.deepEqual(prices, [...prices].sort((x, y) => x - y), JSON.stringify(next));
});

app.scene("on a phone the first action starts in the top third, and the search finds any todo", async () => {
  await app.resize(PHONE);
  await app.open(BASE);
  const top = await app.page.evaluate<number>(`document.querySelector("${ROWS}").getBoundingClientRect().top`);
  assert.ok(top < PHONE[1] / 3, `the first action starts at ${top}`);
  await openSearch(app.page);
  await app.page.type("#search", todos.agents.strong);
  await app.page.waitFor(`document.querySelector(".found") !== null`);
  assert.deepEqual(await shownTodos(app.page), [todos.agents.id]);
});

app.scene("a list left open stays open on this device", async () => {
  await app.open(BASE);
  const more = `document.querySelector("button[data-field=moreactions]")`;
  await app.page.waitFor(`${more} !== null`);
  // A scene before this one can have left it open, which is the same register.
  if (await app.page.evaluate<boolean>(`${more}.getAttribute("aria-expanded") === "true"`)) await app.page.click("button[data-field=moreactions]");
  await app.page.waitFor(`${more}.getAttribute("aria-expanded") === "false"`);
  await app.page.click("button[data-field=moreactions]");
  await app.page.waitFor(`${more}.getAttribute("aria-expanded") === "true"`);
  await app.page.reload();
  await app.page.waitFor(`${more}?.getAttribute("aria-expanded") === "true"`);
  await app.page.click("button[data-field=moreactions]");
  await app.page.waitFor(`${more}.getAttribute("aria-expanded") === "false"`);
});

app.scene("a trusted body is rendered by typst", async () => {
  await app.page.navigate(`${BASE}/#/todo/${todos.urgent.id}`);
  // The body is its source until its block's HTML is held, then that HTML in its place.
  await app.page.waitFor(`document.querySelector(".todobody .rich") !== null`);
  const strong = await app.page.evaluate<string | null>(
    `document.querySelector(".todobody .rich strong")?.textContent ?? null`,
  );
  assert.equal(strong, cast.world.todos.urgent.strong, "the body should arrive as typst's HTML, through web/src/rich.ts");
});

app.scene("an unconfirmed body is shown as source, not rendered", async () => {
  await app.page.navigate(`${BASE}/#/todo/${todos.agents.id}`);
  await app.page.waitFor(`document.querySelector(".todobody") !== null`);
  const text = await app.page.evaluate<string>(`document.querySelector(".todobody.assource").textContent`);
  assert.match(text, new RegExp(`\\*${todos.agents.strong}\\*`), "rendered means confirmed — the asterisks must still be there");
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".todobody strong").length`),
    0,
    "an untrusted actor's markup must not become elements",
  );
  const note = await app.page.evaluate<string>(
    `[...document.querySelectorAll(".todoview .legend")].map((e) => e.textContent).join(" ")`,
  );
  assert.match(note, /until you confirm it/);
});

// The box authors the child and the parent's revision, and this replica seals both.
app.scene("Add a step puts the new todo under its parent", async () => {
  await app.open(WRITE_BASE);
  await openInPlace(app.page, todos.checklist.id);
  await app.page.clickText(`${rowActs(todos.checklist.id)} .button`, "Add a step");
  await app.page.waitFor(`document.querySelector("[data-layer=add] .subof")?.hidden === false`);
  assert.match(await app.page.evaluate<string>(`document.querySelector(".subof").textContent`), new RegExp(`A subtodo of ${todos.checklist.body}`));
  await app.page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
  await app.page.type(".sourcefield-text", "Buy a travel adapter");
  await app.page.click(".addbtn");
  const child = "buyatraveladapter";
  await everyTodo(app.page);
  await app.page.waitFor(`document.querySelector('${row(child)}') !== null`, { timeout: 10000 });
  const under = `fetch("/api/fold").then((r) => r.json()).then((b) => JSON.stringify(b.entries.find((e) => e.todo === "${todos.checklist.id}")).includes("${child}"))`;
  await app.page.waitFor(under, { timeout: 15000 });
});

app.scene("at phone width the thirty days' dates are short and no two overlap", async () => {
  await app.resize(PHONE);
  await app.page.navigate(`${BASE}/#/todo/${todos.urgent.id}`);
  await app.page.waitFor(`document.querySelector(".curvebox .curvedates") !== null`, { timeout: 15000 });
  const labels = await app.page.evaluate<[string, number, number][]>(
    `[...document.querySelectorAll(".curvedates .curvedate")]
       .filter((l) => getComputedStyle(l).display !== "none")
       .map((l) => { const r = l.getBoundingClientRect(); return [l.textContent, r.left, r.right]; })`,
  );
  assert.ok(labels.length >= 3, `the start, now and the end at least, got ${JSON.stringify(labels)}`);
  for (const [said] of labels) assert.equal(/\d{4}/.test(said), false, `${said} is short`);
  const sorted = [...labels].sort((a, b) => a[1] - b[1]);
  sorted.slice(1).forEach(([said, left], i) => {
    const [before, , right] = sorted[i] ?? ["", 0, 0];
    assert.ok(right <= left, `${before} ends at ${right}, ${said} starts at ${left}`);
  });
});

app.scene("at 360 px the acts of the last row opened in place stand above the tab bar", async () => {
  await app.page.viewport(360, 640);
  await app.open(WRITE_BASE);
  await everyTodo(app.page);
  const last = (await shownTodos(app.page)).at(-1) ?? "";
  await openInPlace(app.page, last);
  await app.page.evaluate(`window.scrollTo(0, document.documentElement.scrollHeight)`);
  await app.page.scrollSettled();
  const [acts, tabbar] = await app.page.evaluate<[number, number]>(
    `[document.querySelector('${rowActs(last)}').getBoundingClientRect().bottom, document.querySelector(".tabbar").getBoundingClientRect().top]`,
  );
  assert.ok(acts <= tabbar, `the acts end at ${acts}, the tab bar starts at ${tabbar}`);
  await app.page.viewport(...PHONE);
});
