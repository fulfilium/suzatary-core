/**
 * The app's writes end to end, each asserted both on the DOM and on `/api/fold` fetched by the page through the same
 * gate; `app/cli/tests/acting.rs` pins the routes and every refusal. It drives `E2E_BASE_WRITE`, a fixture server with a
 * chain of its own, because these scenes move the tip and every other file reads a chain that must not move under it.
 */

import assert from "node:assert/strict";

import { BACK, ADD_HANDLE, ADD_SHEET, CHAIN_LITERALS, EDIT_SAVE, EDIT_SHEET, INBOX_HELD, IN_PRICE_ORDER, ON_ITS_WAY, ROWS, WRITE_BASE, addTodo, answered, atTheTerminal, doneFromList, everyTodo, fold, letIn, openEditSheet, openInPlace, openTodo, piledSays, reveal, row, rowDone, saveTodo, statePicture, suite, sunk, tapped, untilReplica, stateOf } from "./harness";
import cast from "../test/cast";

const { todos, owner } = cast.world;

const app = await suite("writes");

/** The default conversation's newest window, read through the module as the tab reads it. */
const DEFAULT = `(async () => {
  const core = await import("/b/dev/prodrome.js");
  await core.default({ module_or_path: "/b/dev/prodrome_bg.wasm" });
  const json = async (path) => (await fetch(path)).json();
  const lines = new core.Lines();
  for (;;) {
    const piece = await json("/api/stores/lines/skeleton?since=" + lines.since());
    lines.piece(JSON.stringify(piece), JSON.stringify(piece.keys), 0);
    if (piece.rest === 0) break;
  }
  lines.land().free();
  const lacking = JSON.parse(lines.lacking(JSON.stringify({ type: "Whole" }))).sort((a, b) => (a.hash < b.hash ? -1 : 1));
  for (let at = 0; at < lacking.length; ) {
    const ask = [];
    let bytes = 0;
    for (const node of lacking.slice(at)) {
      if (ask.length > 0 && (ask.length === 64 || bytes + node.size > 1 << 20)) break;
      ask.push(node.hash);
      bytes += node.size;
    }
    at += ask.length;
    const answer = await json("/api/stores/lines/content?hashes=" + ask.join(","));
    const literals = answer.objects.filter((o) => o.held === "literal").map((o) => ({ hash: o.hash, text: o.literal }));
    const husks = answer.objects.filter((o) => o.held === "husk").map((o) => ({ hash: o.hash, husk: o.husk }));
    lines.hold(JSON.stringify(literals), "[]");
    lines.take_husks(JSON.stringify(husks)).free();
  }
  ${INBOX_HELD}
  try {
    return JSON.parse(lines.conversation("default", inbox));
  } finally {
    lines.free();
    inbox.free();
  }
})()`;

app.scene("Done moves its line into the pile at the tap, raises no banner, and the pile holds it once the box takes it", async () => {
  await app.open(WRITE_BASE);
  assert.ok((await everyTodo(app.page)).includes(todos.high.id));
  assert.equal(await stateOf(app.page, todos.high.id), "open");
  // The replica has to be holding the chain before it can seal onto it.
  await untilReplica(app.page);

  // The post is held, so a card off the list is off because this browser folded its own objects; Done arrives with `GET /api/me`.
  await openInPlace(app.page, todos.high.id);
  await app.page.waitFor(`document.querySelector('${rowDone(todos.high.id)}') !== null`, {
    timeout: 8000,
  });
  const release = await app.page.holdRequests(["/objects"]);
  await tapped(app.page, rowDone(todos.high.id));
  // The line left at the tap, and the pile says it is on its way.
  await app.page.waitFor(`document.querySelector('${row(todos.high.id)}') === null`, { timeout: 4000 });
  await app.page.waitFor(`${piledSays(todos.high.id)} === "on its way"`, { timeout: 4000 });
  assert.equal(await stateOf(app.page, todos.high.id), "open", "the chain must not have moved while the post is in flight");
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("stale").hidden`), true, "no banner for an act on its way");
  assert.equal(await app.page.evaluate<number>(ON_ITS_WAY), 1, "only its own item is on its way");
  await release();

  await app.page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${todos.high.id}" && e.state === "completed"))`,
    { timeout: 15000 },
  );
  const entry = (await fold(app.page)).find((candidate) => candidate.todo === todos.high.id);
  assert.equal(entry?.value, 1, "a resolved todo reads 1.0 from the instant it was resolved");
  // The fold can read the todo completed before the page has taken the answer to its own post.
  await app.page.waitFor(`${ON_ITS_WAY} === 0`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<number>(ON_ITS_WAY), 0, "no item stays on its way once the box took it");

  // The tab's write is a change named by the chain's genesis, resting on this todo's own writes, never the box's head.
  const written = await app.page.evaluate<string>(
    `(async () => {${CHAIN_LITERALS}
      return literals.map((o) => o.literal).filter((l) => l.includes("event=Completed(todo='${todos.high.id}'") && l.includes("actor='${owner.actor}'")).at(-1) ?? "";
    })()`,
  );
  const shape = /^Change\(genesis='[0-9a-f]{64}', deps=\(([^)]*)\), event=Completed\(/.exec(written);
  assert.ok(shape !== null, `a change, it was ${written}`);
  assert.ok((shape[1] ?? "").length > 0, "it rests on the todo's earlier writes");
});

app.scene("a page whose write the box refuses as older is never reloaded under the reader, and the act it sealed lands after a reload", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.evaluate(`window.__e2eBeforeUpgrade = true`);

  // The box refuses the object with 426 as an older build's; the box serves this page's own build, so nothing is offered,
  // and the replica keeps the refused act for the build the next load runs to send.
  await app.page.sendNextAsStale(["/objects"]);
  // The core's worker posts the act: attached, its requests are journaled with the page's.
  await app.page.inWorker("prodromework", "true");
  const journal = await app.page.journal();
  await tapped(app.page, ADD_HANDLE);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
  await app.page.type(".prosopon-sourcefield-text", "Water the fern");
  await tapped(app.page, ".addbtn");

  const refused = (): boolean => journal.lines().some((l) => /< 426 \/api\/\S*objects$/.test(l));
  for (let waited = 0; !refused(); waited += 100) {
    if (waited > 20000) assert.fail(`the push was never refused:\n${journal.lines().join("\n")}`);
    await new Promise((ok) => setTimeout(ok, 100));
  }
  await app.page.waitFor(`new Promise((ok) => setTimeout(() => ok(true), 1500))`);
  assert.equal(await app.page.evaluate<boolean>(`window.__e2eBeforeUpgrade === true`), true, "nothing reloaded under the reader");
  await app.page.reload();
  await app.page.waitFor(`window.__e2eBeforeUpgrade === undefined && document.readyState === "complete"`, { timeout: 20000 });
  const id = "waterthefern";
  await app.page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "open"))`,
    { timeout: 20000 },
  );
  assert.equal(await stateOf(app.page, id), "open", "the act sealed before the reload reached the box after it");
  await app.page.resumeRequests();
});

app.scene("Did it on a recurring todo is kept five seconds with an Undo, and leaves the todo open once it is sent", async () => {
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Restock the printer paper", 14);
  await app.page.waitFor(`document.querySelector('${row(id)}') !== null`, { timeout: 8000 });
  await app.page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.recurring === true))`,
    { timeout: 15000 },
  );

  await openInPlace(app.page, id);
  await app.page.waitFor(`document.querySelector('${rowDone(id)}') !== null`, { timeout: 8000 });
  const tended = `fetch("/api/todo/${id}").then((r) => r.json()).then((b) => b.stream.some((link) => link.kind === "Tended"))`;
  const undo = `[data-pile="${id}"] button`;

  await tapped(app.page, rowDone(id));
  await app.page.waitFor(`${piledSays(id)} === "sends in a moment"`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${row(id)}') === null`), true, "the row went to the pile");
  await statePicture(app.page, "did it", "1-held");
  await tapped(app.page, undo);
  await app.page.waitFor(`document.querySelector('${row(id)}') !== null && document.querySelector('[data-pile="${id}"]') === null`, { timeout: 4000 });

  // The todo's own page has no pile, so its notice holds the Undo.
  await openTodo(app.page, id);
  await tapped(app.page, ".act-tend");
  const notice = "#toast:not([hidden]) .prosopon-toastact";
  await app.page.waitFor(`document.querySelector("${notice}")?.textContent === "Undo"`, { timeout: 4000 });
  await statePicture(app.page, "did it", "3-page");
  await tapped(app.page, notice);
  await new Promise((later) => setTimeout(later, 6500));
  assert.equal(await app.page.evaluate<boolean>(tended), false, "neither act that was undone reached the box");

  await app.open(WRITE_BASE);
  await openInPlace(app.page, id);
  await app.page.waitFor(`document.querySelector('${rowDone(id)}') !== null`, { timeout: 8000 });
  await tapped(app.page, rowDone(id));
  // A pass restarts the cycle; it does not resolve the todo.
  await app.page.waitFor(tended, { timeout: 15000 });
  assert.notEqual(await stateOf(app.page, id), "completed");
  // It stays open, and its row is out of the list for the day: the pile holds it, and its Undo ended with the hold.
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${row(id)}') === null`), true, "the row went to the pile");
  await app.page.waitFor(`!["", "sends in a moment", "on its way"].includes(${piledSays(id)})`, { timeout: 8000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${undo}')?.checkVisibility({ visibilityProperty: true }) ?? false`), false, "a pass that is sent offers no Undo");
  await statePicture(app.page, "did it", "2-sent");
});

// The subtodo scene takes `pack-bags`, the one fixture todo with a checklist: `authoring::update_todo` edits content,
// which the lifecycle does not gate, so `sync.test.ts` completing it first changes nothing here.

// The preview is the page the worker compiled, and the box refuses a failing text in the same words.
const typeInto = (selector: string, text: string): Promise<unknown> =>
  app.page.evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    node.value = ${JSON.stringify(text)};
    node.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);

app.scene("the editor highlights markup, previews it live, refuses what does not compile, and the list draws it", async () => {
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Renew the passport");
  await openTodo(app.page, id);
  await openEditSheet(app.page);

  await typeInto(`${EDIT_SHEET} .prosopon-sourcefield-text`, "Renew the *passport* today");
  await app.page.waitFor(`[...document.querySelectorAll("${EDIT_SHEET} .prosopon-sourcefield-shade [data-tag]")].some((n) => n.textContent.includes("passport"))`, {
    timeout: 20000,
  });
  await app.page.waitFor(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-preview strong")?.textContent === "passport"`, { timeout: 20000 });
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-dropped li") === null`), "a text with nothing dropped shows no warning");

  await typeInto(`${EDIT_SHEET} .prosopon-sourcefield-text`, "Renew the *passport* ] today");
  await app.page.waitFor(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-problems li")?.textContent?.startsWith("1:22: unexpected closing bracket") === true`, {
    timeout: 20000,
  });
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-shade .prosopon-sourcefield-marked")?.textContent === "]"`), "the span is marked");
  assert.ok(
    await app.page.evaluate<boolean>(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-preview[data-preview='Stale'] strong")?.textContent === "passport"`),
    "the last page that compiled stays, marked stale, so nothing jumps under the cursor",
  );
  await tapped(app.page, EDIT_SAVE);
  await app.page.waitFor(`[...document.querySelectorAll("${EDIT_SHEET} .formrefusal")].some((said) => said.textContent.includes("1:22: unexpected closing bracket"))`, {
    timeout: 8000,
  });

  const dropping = "Renew the *passport* #circle(radius: 1cm) today";
  await typeInto(`${EDIT_SHEET} .prosopon-sourcefield-text`, dropping);
  await app.page.waitFor(
    `document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-dropped li")?.textContent === "1:23: circle is not shown: shapes have no HTML form"`,
    { timeout: 20000 },
  );
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-problems li") === null`), "a warning is no error");
  await tapped(app.page, EDIT_SAVE);
  await app.page.waitFor(`document.querySelector(".todoview .todobody strong")?.textContent === "passport"`, { timeout: 8000 });
  // The chain holds the markup as written, once the push the page drew ahead of has landed.
  await app.page.waitFor(
    `fetch("/api/todo/${id}").then((r) => r.json()).then((b) => b.entry.authored.body === ${JSON.stringify(dropping)})`,
    { timeout: 15000 },
  );
  // The row's HTML is the box's, carried by its fold: rendered when the box adopted the object, read on the next fetch.
  await tapped(app.page, BACK);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 20000 });
  await reveal(app.page, id);
  await app.page.waitFor(`document.querySelector('${row(id)} .rowtitle strong')?.textContent === "passport"`, { timeout: 20000 });

  await app.page.navigate(`${WRITE_BASE}/#/typst`);
  await app.page.waitFor(
    `[...document.querySelectorAll(".typstframe .ttitle")].some((t) => t.textContent.includes("passport") && t.textContent.includes("today"))`,
    { timeout: 30000 },
  );
});

app.scene("ticking a subtodo moves the chip", async () => {
  await app.page.navigate(`${WRITE_BASE}/#/todo/${todos.checklist.id}`);
  await app.page.waitFor(`document.querySelector(".checklist") !== null`, { timeout: 4000 });
  const chipTextOf = `[...document.querySelectorAll(".todoview .cardmeta .chip")].map((e) => e.textContent).find((t) => /done$/.test(t ?? "")) ?? ""`;
  const before = await app.page.evaluate<string>(chipTextOf);
  assert.match(before, /of 2 done/);
  const links = `fetch("/api/life/chain").then((r) => r.json()).then((c) => c.links.filter((l) => l.todo === "${todos.checklist.id}").length)`;
  const linksBefore = await app.page.evaluate<number>(links);
  await tapped(app.page, '.checklist [role=checkbox][aria-checked=false]');
  await app.page.waitFor(`(${chipTextOf}) === "2 of 2 done"`, { timeout: 4000 });
  // The chain follows once the tick's push lands, which the chip, drawn from the replica, does not wait for.
  await app.page.waitFor(
    `fetch("/api/todo/${todos.checklist.id}").then((r) => r.json()).then((b) => b.entry.authored.subtodos.every((s) => s.done))`,
    { timeout: 15000 },
  );
  // Drawing the page again runs none of its handlers: the tick is one write, and it stays ticked.
  await new Promise((r) => setTimeout(r, 1500));
  assert.equal((await app.page.evaluate<number>(links)) - linksBefore, 1, "one tick is one write to its todo");
  assert.ok(await app.page.evaluate<boolean>(`[...document.querySelectorAll('.checklist [role=checkbox]')].every((c) => c.getAttribute("aria-checked") === "true")`), "it stays ticked");
});

app.scene("deferring a todo takes it to the bottom of the list, fully fulfilled until the day", async () => {
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Defer me until later", 7);
  // In a ranked store a todo in no group has no price, so the terminal puts it under one before the order is read.
  atTheTerminal(["todo", "update", "home", "--members", `+${id}`]);
  await app.page.waitFor(letIn(`document.querySelector('${row(id)} .goalname')?.textContent === "Home"`), { timeout: 15000 });
  // The line names its group before the page has the price the group gives it.
  await everyTodo(app.page);
  await app.page.waitFor(IN_PRICE_ORDER, { timeout: 15000 });
  const indexBefore = (await everyTodo(app.page)).indexOf(id);
  assert.ok(indexBefore >= 0);

  await openTodo(app.page, id);
  await app.page.waitFor(`document.querySelector(".deferbox .prosopon-fold") !== null`, { timeout: 4000 });
  await tapped(app.page, ".deferbox .prosopon-fold");
  await app.page.waitFor(`document.querySelector(".deferbox .prosopon-fold")?.getAttribute("aria-expanded") === "true"`, { timeout: 2000 });
  const future = new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  await app.page.evaluate(`(() => {
    const node = document.querySelector(".deferbox input[type=date]");
    node.value = "${future}";
    node.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);
  await tapped(app.page, ".deferbox .addbtn");
  await app.page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent?.includes("Put off to") === true`, {
    timeout: 4000,
  });

  // A deferral to the future reads 1.0 today: nothing owed before the day is fully fulfilled now.
  await app.page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${id}")?.value === 1)`,
    { timeout: 8000 },
  );
  await tapped(app.page, BACK);
  await sunk(app.page, id, indexBefore);
});

app.scene("a deferral to a date not after today is refused in the box's own words", async () => {
  await app.open(WRITE_BASE);
  const id = await addTodo(app.page, "Do not defer me into the past", 7);
  await openTodo(app.page, id);
  await app.page.waitFor(`document.querySelector(".deferbox .prosopon-fold") !== null`, { timeout: 4000 });
  await tapped(app.page, ".deferbox .prosopon-fold");
  await app.page.waitFor(`document.querySelector(".deferbox .prosopon-fold")?.getAttribute("aria-expanded") === "true"`, { timeout: 2000 });
  // Set directly, past the picker's own `min`: the box is what refuses this, in its own words.
  await app.page.evaluate(`(() => {
    const node = document.querySelector(".deferbox input[type=date]");
    node.value = "2020-01-01";
    node.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);
  await tapped(app.page, ".deferbox .addbtn");
  await app.page.waitFor(`document.querySelector(".deferbox .prosopon-field-said")?.textContent?.includes("defer to a date after today") === true`, {
    timeout: 4000,
  });
  assert.ok(
    !(await app.page.evaluate<string>(`document.querySelector("#toast:not([hidden])")?.textContent ?? ""`)).includes("defer to a date after today"),
    "the refusal is under the field, not in a toast",
  );
  assert.equal(await stateOf(app.page, id), "open");
});

// `email-harrow` is the one fixture todo no other file on the shared `WRITE_BASE` chain touches.

/** A phone's clock runs behind the box's, and an undo is the one act the box stamps, so for this long every reading the
 * tab draws holds the undo's object and does not yet believe it: a window in which a line could leave, long enough to
 * be seen every time. */
const BEHIND_MS = 2000;

app.scene("the toast's Undo button reopens what was just completed, and U redoes it", async () => {
  const id = todos.agents.id;
  const behind = await app.page.beforeEveryDocument(`{ const now = Date.now; Date.now = () => now() - ${BEHIND_MS}; }`);
  try {
    await app.open(WRITE_BASE);
    assert.equal(await stateOf(app.page, id), "open");
    await untilReplica(app.page);

    await doneFromList(app.page, id);
    // The act takes the line off the OPEN list once the box has it, so the toast's own button — not the list's cursor —
    // is what this scene undoes through.
    await app.page.waitFor(
      `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`,
      { timeout: 15000 },
    );
    await app.page.waitFor(`document.querySelector('${row(id)}') === null`, { timeout: 15000 });
    await app.page.waitFor(`document.querySelector("#toast:not([hidden]) .prosopon-toastact") !== null`, { timeout: 4000 });

    // The line at every frame and every change to the list from the tap on: absent, or drawn.
    await app.page.evaluate(`(() => {
      const seen = (window.__line = []);
      const look = () => seen.push(document.querySelector('${row(id)}') === null ? null : "drawn");
      window.__lineWatch = new MutationObserver(look);
      window.__lineWatch.observe(document.getElementById("view"), { subtree: true, childList: true, attributes: true });
      const frame = () => { look(); if (window.__lineWatch !== null) requestAnimationFrame(frame); };
      requestAnimationFrame(frame);
    })()`);
    await tapped(app.page, "#toast:not([hidden]) .prosopon-toastact");
    await app.page.waitFor(
      `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "open"))`,
      { timeout: 15000 },
    );
    // Settled once the line is drawn again and nothing is on its way.
    await app.page.waitFor(`document.querySelector('${row(id)}') !== null && ${ON_ITS_WAY} === 0`, { timeout: 15000 });
    const seen = await app.page.evaluate<(string | null)[]>(`(window.__lineWatch.disconnect(), (window.__lineWatch = null), window.__line)`);
    const back = seen.findIndex((line) => line !== null);
    assert.ok(back !== -1, "the line came back");
    assert.ok(!seen.slice(back).includes(null), `once back, the line never left the list before the reading that holds the undo: ${JSON.stringify(seen)}`);

    await openInPlace(app.page, id);
    await app.page.press("U");
    await app.page.waitFor(
      `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`,
      { timeout: 15000 },
    );
  } finally {
    await behind();
  }
});

app.scene("the Undo of a todo finished on its page still undoes after the reader has left that page", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  const id = await addTodo(app.page, "Water the fern");
  await openTodo(app.page, id);
  await app.page.waitFor(`document.querySelector(".actrow .act-done") !== null`);
  await tapped(app.page, ".actrow .act-done");
  await app.page.waitFor(`document.querySelector("#toast:not([hidden]) .prosopon-toastact") !== null`, { timeout: 4000 });
  const open = `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "open"))`;
  await app.page.waitFor(`${open}.then((is) => !is)`, { timeout: 15000 });
  await app.page.evaluate(`(location.hash = "#/inbox", true)`);
  await app.page.waitFor(`document.querySelector(".inboxpage") !== null && document.querySelector(".actrow") === null`);
  await tapped(app.page, "#toast:not([hidden]) .prosopon-toastact");
  await app.page.waitFor(open, { timeout: 15000 });
});

/** `app/cli/tests/acts.rs` pins both halves over HTTP; this checks that the field beside the button is what reaches them. */
app.scene("Done with a line lands on the sealed event and the default conversation", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  const id = await addTodo(app.page, "Call the insurer");
  await app.page.navigate(`${WRITE_BASE}/#/todo/${id}`);
  await app.page.waitFor(`document.querySelector(".actrow .act-done") !== null`, { timeout: 8000 });
  await app.page.type(".actrow #note", "the meeting moved to October");
  await tapped(app.page, ".actrow .act-done");
  await app.page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`,
    { timeout: 15000 },
  );

  const stream = await app.page.evaluate<{ kind: string; note: string }[]>(
    `fetch("/api/todo/${id}").then((r) => r.json()).then((b) => b.stream)`,
  );
  const completed = stream.find((link) => link.kind === "Completed");
  assert.equal(completed?.note, "the meeting moved to October", "the sealed event carries the line");

  // The default conversation hears it once the box adopts the object.
  await app.page.waitFor(
    `${DEFAULT}.then((b) => b.turns.some((t) => t.who === "act" && t.text === "${owner.name} completed it: the meeting moved to October"))`,
    { timeout: 15000 },
  );

  // A title with no Latin letter is added as any other, under an id made from a digest of it.
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await saveTodo(app.page, "Να πάρω γάλα");
  const greek = `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => /^t[0-9a-f]{23}$/.test(e.todo))?.todo ?? "")`;
  await app.page.waitFor(`${greek}.then((made) => made !== "")`, { timeout: 15000 });
  const made = await app.page.evaluate<string>(greek);
  await reveal(app.page, made);
  await app.page.waitFor(`document.querySelector('${ROWS} [data-todo="${made}"]')?.textContent.includes("Να πάρω γάλα")`, { timeout: 8000 });
});

/** `app/wasm/src/spelled.rs` pins that the tab spells the box's event; this checks the chip reaches it and the page reads it back. */
app.scene("A group's chip on the edit sheet attaches the todo to it, and the todo's page names the group after a reload", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  const group = await addTodo(app.page, "Errands");
  // No page makes a group yet, so the terminal does: the one function the tab's chip runs afterwards.
  atTheTerminal(["todo", "update", group, "--members", `+${todos.flat.id}`, "--mean", "-4"]);
  const holds = `fetch("/api/fold").then((r) => r.json()).then((b) => JSON.stringify(b.entries.find((e) => e.todo === "${group}")?.authored?.spec ?? null).includes("${todos.high.id}"))`;

  await app.page.navigate(`${WRITE_BASE}/#/todo/${todos.high.id}`);
  await app.page.reload();
  await untilReplica(app.page);
  await openEditSheet(app.page);
  await tapped(app.page, `${EDIT_SHEET} .editmore button`);
  const chip = `[...document.querySelectorAll("${EDIT_SHEET} button[aria-pressed]")].find((b) => b.textContent.trim() === ${JSON.stringify(group)})`;
  await app.page.waitFor(`${chip}?.getAttribute("aria-pressed") === "false"`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(holds), false);
  await answered(app.page, `the chip ${group}`, () => app.page.clickText(`${EDIT_SHEET} button[aria-pressed]`, group));
  await answered(app.page, "Save", () => app.page.click(EDIT_SAVE));
  await app.page.waitFor(holds, { timeout: 15000 });

  await app.page.reload();
  await untilReplica(app.page);
  await app.page.waitFor(`[...document.querySelectorAll(".todohead .chip")].some((c) => c.textContent.trim() === "Errands")`, { timeout: 15000 });
});

/** A rule recorded on a group is drawn on the page of a todo below it. */
app.scene("A rule on a group shows on the page of a todo in it", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  const group = await addTodo(app.page, "Permits");
  atTheTerminal(["todo", "update", group, "--members", `+${todos.checklist.id}`, "--mean", "-4"]);
  atTheTerminal(["todo", "note", group, "--rule", "Bring the stamped copy."]);
  const said = (where: string): string =>
    `[...document.querySelectorAll("${where}")].some((n) => n.textContent.includes("Bring the stamped copy.") && n.textContent.includes("rule"))`;

  await app.page.navigate(`${WRITE_BASE}/#/todo/${todos.checklist.id}`);
  await app.page.reload();
  await untilReplica(app.page);
  await app.page.waitFor(said(".todocontext li"), { timeout: 15000 });
  await app.page.waitFor(`[...document.querySelectorAll(".todocontext li .chip.cat")].some((c) => c.textContent.trim() === "Permits")`, { timeout: 15000 });
});

