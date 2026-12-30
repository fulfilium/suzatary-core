/**
 * Switching chains shows the other chain's list, a todo added there lands at the box on that chain and not on `life`,
 * and IndexedDB keeps one replica row per chain. The second chain has no open todo, so a switcher that only changed a label
 * would still show six todos. An opening asks the box for each chain's fold at most once. It drives `E2E_BASE_WRITE`,
 * because a scene moves a tip and the read-only files share the other server.
 */

import assert from "node:assert/strict";

import { PHONE, WRITE_BASE, addTodo, atTheTerminal, chainKept, letIn, shownTodos, statePicture, suite, switchChain, untilReplica, ADD_HANDLE, ADD_SHEET, ROWS, row } from "./harness";

const app = await suite("chains");

const openOn = async (chain: string): Promise<string[]> =>
  app.page.evaluate<string[]>(
    `fetch("/api/${chain}/fold")
       .then((r) => r.json())
       .then((b) => b.entries.filter((e) => e.state === "open").map((e) => e.todo).sort())`,
  );

app.scene("switching to suzatary shows that chain's list and none of life's", async () => {
  await app.open(WRITE_BASE);
  const life = await shownTodos(app.page);
  assert.ok(life.length >= 5, "the life chain opens with its own todos");

  await switchChain(app.page, "suzatary");
  // A `Reset` puts the fold back to `Unloaded`, so the page never shows the other chain's todos meanwhile.
  await app.page.waitFor(`[...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].every((r) => !${JSON.stringify(life)}.includes(r.dataset.todo))`, { timeout: 10000 });
  const there = await openOn("suzatary");
  assert.ok((await shownTodos(app.page)).every((todo) => there.includes(todo)), "and the page shows only what the box holds for the chain");

  // The other chain's cache and replica were never evicted, only not read.
  await switchChain(app.page, "life");
  await app.page.waitFor(`document.querySelectorAll("${ROWS}").length >= 5`, { timeout: 10000 });
});

// The list's title is read from the chains the box serves, which land after the first paint, so it is drawn again then.
app.scene("a cold link to a todo on the second chain, at a desk, titles the list beside it with that chain", async () => {
  await app.open(WRITE_BASE);
  await switchChain(app.page, "suzatary");
  await app.resize([1440, 900]);
  // Cold: a new document, so the chains the box serves land after the list is first drawn.
  await app.page.navigate("about:blank");
  await app.page.navigate(`${WRITE_BASE}/#/todo/ada`);
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled .todospane .pagetitle")?.textContent.trim() === "suzatary"`, { timeout: 15000 });
  await app.resize(PHONE);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await switchChain(app.page, "life");
  await app.page.waitFor(`document.querySelectorAll("${ROWS}").length >= 5`, { timeout: 10000 });
});

app.scene("a todo added on suzatary lands there and not in life", async () => {
  await app.open(WRITE_BASE);
  const lifeBefore = await openOn("life");

  await switchChain(app.page, "suzatary");
  await app.page.waitFor(`document.querySelectorAll("${ROWS}").length === 0`, { timeout: 10000 });
  // An act is appended to a replica that names the chain's genesis, so the replica must have pulled this chain first;
  // a browser cannot make a chain's first object, so the fixture's upkeep chain is seeded by hand.
  await untilReplica(app.page, "suzatary");
  await app.page.click(ADD_HANDLE);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
  await app.page.type(".prosopon-sourcefield-text", "Fix the flaky guards test");
  await app.page.click(".addbtn");

  const id = "fixtheflakyguardstest";
  await app.page.waitFor(`document.querySelector('${row(id)}') !== null`, { timeout: 12000 });

  // Checked at the box: a write that only reached this browser would look identical on screen.
  await app.page.waitFor(
    `fetch("/api/suzatary/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}"))`,
    { timeout: 15000 },
  );
  assert.deepEqual(await openOn("life"), lifeBefore, "nothing may have appeared in Ada's own list");

  // The selection is persisted, so the scene switches back before the next one.
  await switchChain(app.page, "life");
});

app.scene("the two replicas are independent rows", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page, "life");
  await switchChain(app.page, "suzatary");
  await untilReplica(app.page, "suzatary");

  // One row per chain: a single row would be overwritten by the switch, which is how acts get lost.
  assert.ok((await app.page.evaluate<number>(chainKept("life"))) > 0, "life's replica is still held")
  assert.ok((await app.page.evaluate<number>(chainKept("suzatary"))) > 0, "and the one being read")
  await switchChain(app.page, "life");
});

// A device that has everything opens the Inbox while the box holds the open chain's fold: the heads of every chain reach
// the tab with that fold still on its way, as on a slow network. A window too short can hide a repeat; it cannot fail a
// good opening.
app.scene("an opening asks for each fold at most once, also when the heads arrive before the fold", async () => {
  const inbox = `${WRITE_BASE}/#/inbox`;
  const kept = async (): Promise<void> => {
    await untilReplica(app.page, "life");
    await untilReplica(app.page, "suzatary");
  };
  const quiet = (): Promise<void> => new Promise((done) => setTimeout(done, 3000));
  await app.page.viewport(...PHONE);
  await app.page.navigate(inbox);
  await kept();
  await app.page.navigate("about:blank");
  await app.page.attachWorkers();
  const stop = await app.page.wire();
  const release = await app.page.holdRequests(["/api/life/fold"]);
  await app.page.navigate(inbox);
  await app.page.untilHeld();
  await kept();
  await quiet();
  await release();
  await quiet();
  const asked = stop().flatMap((w) => /\/api\/([^/]+)\/fold$/.exec(w.url)?.[1] ?? []);
  // The second chain's decisions are read from what the device holds.
  assert.deepEqual(asked, ["life"]);
});

app.scene("a change made elsewhere draws its new text without downloading the fold", async () => {
  await app.page.viewport(...PHONE);
  // The fold is asked by the worker, which a capture hears only of a page loaded after this.
  await app.page.navigate("about:blank");
  await app.page.attachWorkers();
  await app.open(WRITE_BASE);
  await untilReplica(app.page, "life");
  const id = await addTodo(app.page, "Water the *landing* fern");
  // Long enough for the box to hear the write and name its heads back.
  await new Promise((done) => setTimeout(done, 3000));
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#toast:not([hidden]) .prosopon-toastact")?.textContent ?? ""`), "", "no update line after the person's own act");
  await app.page.waitFor(`document.querySelector('${row(id)} strong')?.textContent === "landing"`, { timeout: 15000 });
  const stop = await app.page.wire();
  const release = await app.page.holdRequests(["/api/life/fragments"]);
  atTheTerminal(["todo", "update", id, "--body", "Water the *kitchen* fern"]);
  await app.page.waitFor(letIn(`document.querySelector('${row(id)}')?.textContent.includes("kitchen")`), { timeout: 15000 });
  await app.page.untilHeld();
  await statePicture(app.page, "drawn-text", "on-its-way");
  await release();
  await app.page.waitFor(`document.querySelector('${row(id)} strong')?.textContent === "kitchen"`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#toast:not([hidden]) .prosopon-toastact")?.textContent ?? ""`), "", "the text came with no second update line");
  await statePicture(app.page, "drawn-text", "come");
  const asked = stop().map((w) => w.url);
  assert.deepEqual(asked.filter((u) => u.endsWith("/fold")), []);
  assert.ok(asked.some((u) => u.includes("/api/life/fragments?")), "the new text's HTML was asked by name");
});
