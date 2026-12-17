/**
 * The page that stays still (`docs/design/stillpage.md`), on the Todos list: a tap on Done moves its row once, at the tap,
 * into the pile at the foot of the list, and the box's later answer moves nothing the reader can see. It drives
 * `E2E_BASE_WRITE`, a server of its own, since each scene resolves a todo.
 */

import assert from "node:assert/strict";

import { OPEN_PILE, ON_ITS_WAY, PHONE, SETTLED, WRITE_BASE, doneFromList, fold, openInPlace, piledSays, row, stillAround, suite, untilReplica } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("still");

const gone = async (todo: string): Promise<boolean> => app.page.evaluate<boolean>(`document.querySelector('${row(todo)}') === null`);

const scrolled = async (): Promise<void> => {
  await app.page.wheel(300);
  await app.page.scrollSettled();
  assert.ok((await app.page.evaluate<number>(`(document.scrollingElement ?? document.documentElement).scrollTop`)) > 0, "the scene reads a page that is scrolled");
};

app.scene("Done moves its row into the pile at the tap, and a late answer moves no line the reader can see", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  // The post is held after the line is open, so the reads the page makes to open it are not.
  await openInPlace(app.page, todos.high.id);
  const done = `.rowopen[data-todo="${todos.high.id}"] .act-done`;
  await app.page.waitFor(`document.querySelector('${done}') !== null`, { timeout: 8000 });
  const release = await app.page.holdRequests(["/objects"]);
  await app.page.click(done);
  await app.page.evaluate(SETTLED);
  assert.ok(await gone(todos.high.id), "the row is out of the list in the first frames after the tap");
  await app.page.waitFor(`${piledSays(todos.high.id)} === "on its way"`, { timeout: 8000 });
  await scrolled();
  await stillAround(app.page, release);
  await app.page.waitFor(`(${OPEN_PILE}, document.querySelector('.settledbatch[data-pile="${todos.high.id}"] .settledwhen')?.textContent !== "on its way")`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<number>(ON_ITS_WAY), 0, "the box took it");
  assert.equal((await fold(app.page)).find((e) => e.todo === todos.high.id)?.state, "completed");
});

app.scene("a refused Done brings the row back in the box's words", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
  await doneFromList(app.page, todos.flat.id);
  await app.page.waitFor(`document.querySelector('${row(todos.flat.id)} .rowrefused')?.textContent === "Not taken by the box: this device may not complete todos here."`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(piledSays(todos.flat.id)), "", "a refused item leaves the pile");
});

app.scene("a fast double tap on Done never reaches the row that moved under it", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.viewport(PHONE[0], PHONE[1], "Finger");
  try {
    await openInPlace(app.page, todos.agents.id);
    const done = `.rowopen[data-todo="${todos.agents.id}"] .act-done`;
    await app.page.waitFor(`document.querySelector('${done}') !== null`, { timeout: 8000 });
    const at = await app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector('${done}').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    const before = (await fold(app.page)).filter((e) => e.state === "completed").length;
    for (const turn of [0, 1]) {
      if (turn > 0) await new Promise((later) => setTimeout(later, 120));
      await app.page.pointer("Down", at, "Finger");
      await app.page.pointer("Up", at, "Finger");
    }
    // The box takes the one act; then the page is given the time the second tap would have needed.
    await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.filter((e) => e.state === "completed").length === ${before + 1})`, { timeout: 15000 });
    await new Promise((later) => setTimeout(later, 700));
    assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".rowopen").length`), 0, "the second tap opened no row");
    assert.equal((await fold(app.page)).filter((e) => e.state === "completed").length, before + 1, "one act was kept");
  } finally {
    await app.page.viewport(PHONE[0], PHONE[1], "Mouse");
  }
});

app.scene("a Done pressed after a refused Done goes to the pile and stays there, and the pile shows its time once the box takes it", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
  await doneFromList(app.page, todos.urgent.id);
  await app.page.waitFor(`document.querySelector('${row(todos.urgent.id)} .rowrefused') !== null`, { timeout: 15000 });
  // The old refusal stays in every reading until it is let go; the box takes what is sent now.
  await app.page.resumeRequests();
  await doneFromList(app.page, todos.urgent.id);
  await app.page.waitFor(`${piledSays(todos.urgent.id)} !== ""`, { timeout: 8000 });
  await app.page.waitFor(`${piledSays(todos.urgent.id)} !== "" && ${piledSays(todos.urgent.id)} !== "on its way"`, { timeout: 15000 });
  await new Promise((later) => setTimeout(later, 1000));
  assert.ok(await gone(todos.urgent.id), "the row stays out of the list");
  assert.match(await app.page.evaluate<string>(piledSays(todos.urgent.id)), /^\d\d:\d\d$/, "the pile shows the time the box took it");
});
