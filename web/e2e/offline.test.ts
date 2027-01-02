/**
 * The last fold is kept in `localStorage`, drawn before the fetch, and left under a line that dates it when the fetch
 * fails; a browser also holding the chain folds it with the core and says so in another sentence. No service worker
 * caches data, since an old chain served silently would show a number with no provenance, and every fixture is a dev
 * build whose document is itself a request, so the server is not killed: `/api/…` and `/events` fail at the network
 * while the bundle keeps loading. The database is emptied for the first offline, so neither passes by a race.
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { linesHeld } from "./heldlines";
import { HERE, closes, newsSays, openPanel, shutPanel, panelRow, rowAct, addTodo, BASE, chainKept, chainLanded, converse, everyTodo, fold, freshConversation, openInPlace, row, rowDone, saveTodo, shownTodos, suite, tapped, WRITE_BASE, ROWS, PICTURES, FORGET_COPY, statePicture } from "./harness";

const app = await suite("offline");

/** Pictures for the eye, where the gallery files its own. */
const photographed = (name: string): Promise<void> => app.page.screenshot(join(PICTURES, `${name}.png`));

const sleep = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms));

/** How much of the chain this browser keeps, its log's entries: 0 for none, -1 for a database that will not answer. */
function heldObjects(): Promise<number> {
  return app.page.evaluate<number>(chainKept("life"));
}

/** Its own loop rather than a `waitFor`, because the count it answers is the scene's assertion. */
async function untilHeld(): Promise<number> {
  for (let waited = 0; waited < 30000; waited += 200) {
    const held = await heldObjects();
    if (held > 0) return held;
    await sleep(200);
  }
  throw new Error("the objects were never cached");
}

// The list asks the box for its fold once per tab even when the tab's own fold is fresh first, since only the box's
// fold carries what the box rendered.
app.scene("a warm tab whose own fold is fresh before the list mounts still keeps the box's fold", async () => {
  await app.open(BASE);
  await app.page.waitFor(`window.localStorage.getItem("suzatary.fold.life") !== null`);
  await untilHeld();
  await app.page.evaluate(`(window.localStorage.removeItem("suzatary.fold.life"), true)`);
  const release = await app.page.holdRequests(["views_bg.wasm"]);
  await app.page.reload();
  await app.page.untilHeld();
  // The replica restored and folded by the tab's own core, about now.
  await sleep(4000);
  await release();
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 30000 });
  await app.page.waitFor(`window.localStorage.getItem("suzatary.fold.life") !== null`, { timeout: 20000 });
});

app.scene("a reload with no backend draws the cached fold under a dated banner", async () => {
  await app.open(BASE);
  const before = await everyTodo(app.page);
  await app.page.waitFor(`window.localStorage.getItem("suzatary.fold.life") !== null`);
  // Emptied after the caching has finished, for a browser with the fold and not the objects; the worker's core lets the
  // database go when it is deleted.
  await untilHeld();
  // The banner is down while the fold is fresh and the stream is up: a page that always said "stale" would say nothing.
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("stale").hidden`), true);
  assert.equal(
    await app.page.evaluate<boolean>(FORGET_COPY),
    true,
    "the database is deleted under the running app",
  );

  await app.page.failRequests(["/api/", "/events"]);
  await app.page.reload();

  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 15000 });
  // With no objects each todo is its row's value, and a group is the core's conjunction of them, never an average.
  assert.deepEqual(
    [...(await everyTodo(app.page))].sort(),
    [...before].sort(),
    "the cached fold should draw exactly the todos last seen",
  );

  await app.page.waitFor(`document.getElementById("stale").hidden === false`, { timeout: 15000 });
  const said = await app.page.evaluate<string>(`document.querySelector(".stalewhat").textContent`);
  assert.match(said, /^This list is from \d\d:\d\d on \d{4}-\d\d-\d\d\.$/, `the banner must date the list, it said ${said}`);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".staleretry").length`),
    1,
    "someone told their data is old is owed the chance to ask again",
  );

  await app.page.waitFor(newsSays("ffline"), { timeout: 20000 });
});

// The copy alone draws here: the objects are deleted and the box is out of reach.
app.scene("the cached fold holds the person's own acts: a todo added is in it and one finished is not", async () => {
  await app.open(WRITE_BASE);
  const added = await addTodo(app.page, "Kept for the next visit");
  const finished = await addTodo(app.page, "Finished before leaving");
  await tapped(app.page, rowDone(finished));
  await app.page.waitFor(`document.querySelector('${row(finished)}') === null`);
  assert.equal(await app.page.evaluate<boolean>(FORGET_COPY), true, "the database is deleted under the running app");
  await app.page.failRequests(["/api/", "/events"]);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 15000 });
  const listed = await everyTodo(app.page);
  assert.ok(listed.includes(added), `${added} is missing from ${listed.join(", ")}`);
  assert.ok(!listed.includes(finished), `${finished} came back`);
});

/** How many goals say their level: a goal over a todo with no fulfillment has none to say. */
const levels = `[...document.querySelectorAll(".stand .rowlevels")].filter((level) => /\\d%/.test(level.textContent)).length`;

app.scene("holding the objects, the same reload folds them here instead", async () => {
  await app.open(BASE);
  await app.page.evaluate(FORGET_COPY);
  // A real reload: the page left above has an EventSource that gave up, and the tip it never heard tells `sync`
  // which chain to hold.
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 15000 });
  await untilHeld();
  // Whole, read back through the core: heard from the box, with every object its landing names and the text of each, which
  // the core needs to fold with no box.
  await app.page.waitFor(chainLanded("life"), { timeout: 20000 });

  const online = await app.page.evaluate<number>(levels);
  assert.ok(online > 0, "the box's prices drew no level");
  await app.page.failRequests(["/api/", "/events"]);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 20000 });
  await app.page.waitFor(`document.getElementById("stale").hidden === false`, { timeout: 20000 });

  // Waited for, since the banner says "stale" until the core is fetched and the objects folded; it names no object,
  // which the Chain page keeps.
  await app.page.waitFor(`/^Offline:/.test(document.querySelector(".stalewhat").textContent)`, { timeout: 30000 });
  const said = await app.page.evaluate<string>(`document.querySelector(".stalewhat").textContent`);
  assert.match(said, /^Offline: what you see is what this device holds/, said);
  assert.equal(/[0-9a-f]{8}/.test(said), false, said);

  const lines = await shownTodos(app.page);
  assert.ok(lines.length > 0, "the local fold drew no lines");
  // And holding the functions, the tab prices every goal the box priced.
  await app.page.waitFor(`${levels} === ${online}`, { timeout: 15000 });
  // The device's own fold is kept under the date the box was last heard, not under now. The page left can write until
  // it is replaced, after `timeOrigin`; this page's code is modules, which run after `domInteractive`.
  const [fetchedAt, ran] = await app.page.evaluate<readonly [number, number]>(`[JSON.parse(localStorage.getItem("suzatary.fold.life")).fetchedAt, performance.timeOrigin + performance.getEntriesByType("navigation")[0].domInteractive]`);
  assert.ok(fetchedAt < ran, `an offline page whose code ran after ${ran} dated its list ${fetchedAt}`);
});

app.scene("a todo page this tab fetched keeps its page; one it never fetched is plain text", async () => {
  await app.open(BASE);
  await app.page.waitFor(`document.querySelectorAll("${ROWS}").length > 1`, { timeout: 15000 });
  const [fetched, never] = await shownTodos(app.page);
  assert.ok(fetched !== undefined && never !== undefined, "two todos to open");

  // Opened once with the box answering: typst's page, "Why this number" in it.
  await app.page.evaluate(`location.hash = "#/todo/${fetched}"`);
  await app.page.waitFor(`document.querySelector(".todoview .reading .whytree") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".offlinenote") === null`), true);

  // The box stops answering for todo pages; the list stays where it is.
  await app.page.failRequests(["/api/life/todo/", "/api/todo/"]);
  // A window keeps its pages as they stand, so the todo is drawn anew only once its window was closed.
  await app.page.evaluate(`location.hash = "#/inbox"`);
  await app.page.waitFor(`${HERE} === "#/inbox"`);
  await app.page.evaluate(`location.hash = "#/"`);
  await app.page.click(closes("Todos"));
  await app.page.waitFor(`document.querySelector(".todoview") === null`, { timeout: 15000 });

  await app.page.evaluate(`location.hash = "#/todo/${fetched}"`);
  await app.page.waitFor(`document.querySelector(".todoview .offlinenote") !== null`, { timeout: 15000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".todoview .offlinenote").textContent`),
    /as I last read it/,
  );
  assert.equal(
    await app.page.evaluate<boolean>(`document.querySelector(".todoview .reading .whytree") !== null`),
    true,
    "the fetched page is kept whole",
  );

  await app.page.evaluate(`location.hash = "#/todo/${never}"`);
  await app.page.waitFor(
    `document.querySelector(".todoview .todoid")?.textContent === ${JSON.stringify(never)} && document.querySelector(".todoview .offlinenote") !== null`,
    { timeout: 15000 },
  );
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".todoview .offlinenote").textContent`),
    /the way they were written/,
  );
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".todoview .whytree") === null`), true);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".todoview .todobody .rich").length`),
    0,
    "a page never fetched is plain text, not a rendering",
  );
  await app.page.resumeRequests();
});

/** The tries of every write this device's journal keeps, as the journal holds them: the page reads the database as any tab does. */
const JOURNAL = `new Promise((ok, no) => {
  const open = indexedDB.open("suzatary-decisions");
  open.onerror = () => no(open.error);
  open.onsuccess = () => {
    const rows = open.result.transaction("decisions").objectStore("decisions").getAll();
    rows.onerror = () => no(rows.error);
    rows.onsuccess = () => ok(rows.result.map((row) => row.tried.type));
  };
})`;

// The tap is this device's own from the moment it is made: a box that cannot be asked for the Inbox takes nothing away,
// and a reload finds the card tapped and the answer still to be sent.
app.scene("a tap made while the box takes no letter is kept, survives a reload and is performed once", async () => {
  await app.page.resumeRequests();
  await app.open(WRITE_BASE);
  await converse(app.page, WRITE_BASE, "propose a pulled inbox tap changeset");
  const card = '.proposal[data-proposal="0"]';
  // The first model round of a server no scene has used yet, on a loaded machine.
  await app.page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 90000 });
  await app.page.failRequests(["/api/stores/inbox/letters"]);

  await tapped(app.page, `${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${card} .act-confirm.confirming`);
  const owed = `document.querySelector('${card}') !== null && document.querySelector('${card} .act-confirm') === null
    && ${newsSays("1 not sent")}`;
  await app.page.waitFor(owed, { timeout: 30000 });
  assert.equal((await fold(app.page)).some((entry) => entry.todo === "e2epulledtap"), false, "nothing reached the box yet");

  await app.page.reload();
  await app.page.waitFor(owed, { timeout: 30000 });

  await app.page.resumeRequests();
  await app.page.waitFor(`document.querySelector('${card}').textContent.includes("Applied: 1 change")`, { timeout: 60000 });
  assert.equal((await fold(app.page)).filter((entry) => entry.todo === "e2epulledtap").length, 1, "the box performed the tap once");
  await app.page.waitFor(`!${newsSays("not sent")}`, { timeout: 15000 });
});

// The list is drawn from the box's fold before this device holds one object of the chain, so a person can tap Done before
// there is a copy to write it on. The first pull is held at the network, and each act is made once.
app.scene("a Done and a new todo made before the first copy of the list lands are kept over a reload, say what they wait for, and land with the copy", async () => {
  await app.page.resumeRequests();
  await app.open(WRITE_BASE);
  await app.page.attachWorkers();
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(chainLanded("life"), { timeout: 20000 });
  const todo = await addTodo(app.page, "Tapped before the first copy");

  await app.page.evaluate(FORGET_COPY);
  const release = await app.page.holdRequests(["/api/life/skeleton"]);
  await app.page.reload();
  await app.page.untilHeld();
  await openInPlace(app.page, todo);
  await photographed("phone-light-offline-firstcopy-1-before");
  await tapped(app.page, rowDone(todo));
  await app.page.waitFor(newsSays("1 not sent"), { timeout: 8000 });
  await openPanel(app.page);
  await app.page.waitFor(`${panelRow("A change to “Tapped before the first copy”: waits for the first copy from the box.")} !== undefined`, { timeout: 8000 });
  await photographed("phone-light-offline-firstcopy-2-kept");
  assert.equal(await heldObjects(), 0, "this device still holds nothing of the chain");
  assert.equal((await fold(app.page)).find((entry) => entry.todo === todo)?.state, "open", "nothing reached the box yet");

  await shutPanel(app.page)
  await saveTodo(app.page, "Typed before the first copy");
  const typedWaits = `${panelRow("Typed before the first copy")} !== undefined`;
  await app.page.waitFor(newsSays("2 not sent"), { timeout: 8000 });
  await openPanel(app.page);
  await app.page.waitFor(typedWaits, { timeout: 8000 });
  await app.page.reload();
  await app.page.waitFor(newsSays("2 not sent"), { timeout: 20000 });
  await openPanel(app.page);
  await app.page.waitFor(typedWaits, { timeout: 8000 });
  await photographed("phone-light-offline-firstcopy-3-reloaded");

  await release();
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${todo}" && e.state === "completed") && b.entries.some((e) => e.todo === "typedbeforethefirstcopy" && e.state === "open"))`, { timeout: 30000 });
  await app.page.waitFor(`${JOURNAL}.then((tries) => tries.length === 0)`, { timeout: 15000 });
  await app.page.waitFor(`!${newsSays("not sent")}`, { timeout: 15000 });
  await photographed("phone-light-offline-firstcopy-4-done");
});

// A todo's words are Typst, where a lone `$` opens maths that never closes, so a line with one price in dollars cannot
// be written. Typed before there is a copy, it is kept, and the refusal comes when the copy lands, long after the sheet
// has shut.
app.scene("a todo this device cannot write says why, shows the words typed, and goes when it is let go", async () => {
  await app.page.resumeRequests();
  await app.open(WRITE_BASE);
  await app.page.attachWorkers();
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(chainLanded("life"), { timeout: 20000 });

  await app.page.evaluate(FORGET_COPY);
  const release = await app.page.holdRequests(["/api/life/skeleton"]);
  await app.page.reload();
  await app.page.untilHeld();
  const typed = "Pay Ada the $40 for the paint and the brushes before the shop shuts, and ask when it opens on Sunday";
  await saveTodo(app.page, typed);
  await app.page.waitFor(newsSays("1 not sent"), { timeout: 8000 });

  await release();
  await app.page.waitFor(newsSays("1 not saved"), { timeout: 30000 });
  await openPanel(app.page);
  await app.page.waitFor(`${panelRow("this device could not write it")} !== undefined`, { timeout: 8000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#strip .elsewheretyped").textContent.includes(${JSON.stringify(typed)})`), true, "the words typed are there to copy");
  assert.equal(await app.page.evaluate<boolean>(`document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll("#strip .elsewheres *")].every((e) => e.getBoundingClientRect().right <= innerWidth)`), true, "the words wrap inside the phone's width");
  await statePicture(app.page, "offline-unwritable", "1-said");

  await rowAct(app.page, "this device could not write it", "Let it go");
  await app.page.waitFor(`!${newsSays("not saved")}`, { timeout: 8000 });
  await app.page.waitFor(`${JOURNAL}.then((tries) => tries.length === 0)`, { timeout: 8000 });
});

// The box's answer to "who is this login" is kept on the device, so a reload without the box's reach is still that login:
// the composer stays and nothing speaks of an identity. A device that never heard says the box is out of reach.
app.scene("a reload without the box keeps the composer, and a first open without it names the lost reach", async () => {
  await app.page.resumeRequests();
  await app.open(WRITE_BASE);
  await app.page.attachWorkers();
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#view #compose") !== null`, { timeout: 15000 });
  await app.page.waitFor(`window.localStorage.getItem("suzatary.me") !== null`, { timeout: 15000 });

  // The box goes away once this device holds every line of the conversation: the worker keeps them after the page is drawn, and a reload
  // before that reads none, so the kept turn has no transcript to be drawn in.
  await app.page.waitFor(linesHeld([id]), { timeout: 15000 });
  await photographed("phone-light-offline-reload-1-reachable");
  await app.page.failRequests(["/api/", "/events"]);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector("#view #compose") !== null`, { timeout: 20000 });
  await sleep(2000);
  await photographed("phone-light-offline-reload-2-composer-kept");
  assert.equal(await app.page.evaluate<boolean>(`/did not say who this login is|out of reach/.test(document.body.textContent)`), false, "no word of a login problem");
  const said = "kept while the box is away";
  await app.page.type("#view #compose", said);
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#view #compose").value === ${JSON.stringify(said)}`), true, "the composer takes the words");

  await app.page.click(".composesend");
  await app.page.waitFor(`document.querySelector("#compose").value === ""`, { timeout: 8000 });
  await app.page.waitFor(newsSays("not sent"), { timeout: 15000 });
  // The stale bar stands in the page over the talk, so the kept turn is not drawn under it.
  await app.page.waitFor(`(() => { const turns = document.querySelectorAll("#view .turnheld"); return turns.length > 0 && turns[turns.length - 1].getBoundingClientRect().top >= document.getElementById("stale").getBoundingClientRect().bottom })()`, { timeout: 5000 });
  await photographed("phone-light-offline-reload-3-write-kept");
  await app.page.resumeRequests();
  await app.page.waitFor(`!${newsSays("not sent")}`, { timeout: 30000 });
  await app.page.waitFor(`document.body.textContent.includes(${JSON.stringify(said)})`, { timeout: 30000 });
  await photographed("phone-light-offline-reload-4-write-sent");
  await app.page.failRequests(["/api/", "/events"]);

  // Never heard: the words name the lost reach, not the login.
  await app.page.evaluate(`(window.localStorage.removeItem("suzatary.me"), true)`);
  await app.page.reload();
  await app.page.waitFor(`/out of reach and this device has not yet heard who this login is/.test(document.body.textContent)`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`/did not say who this login is/.test(document.body.textContent)`), false);
  await photographed("phone-light-offline-reload-5-first-open-unreached");
  await app.page.resumeRequests();
});
