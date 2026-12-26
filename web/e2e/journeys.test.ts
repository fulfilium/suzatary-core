/**
 * The core journeys, each a whole workflow a phone's owner takes: a finger at 390 px from a cold load to the stored
 * result, and that result read back from the box (its chain, or its read routes), never from the page. Every tap must
 * show its answer within `TAP_MS` (`answered`). The `journeys` lane runs this file on the optimised build, the one a
 * deploy ships.
 */

import assert from "node:assert/strict";
import { cpSync, rmSync, writeFileSync } from "node:fs";

import { CHAIN_LITERALS, PHONE, WRITE_BASE, answered, atTheTerminal, converse, everyTodo, fold, freshConversation, openInbox, required, rerunTriage, rerunTriageAt, reveal, row, suite, trustThisDevice, untilReplica, rowDone, rowTitle, ADD_HANDLE, ROWS, rowActs, openEditSheet, EDIT_SAVE, EDIT_SHEET, letIn, piledSays, shownTodos, doneFromList } from "./harness";
import cast from "../test/cast";

const { todos, owner } = cast.world;

const app = await suite("journeys");
const page = app.page;

/**
 * A journey's steps, timed: `done` names the step that just ended, on one line with the time since the step before it.
 * Names and times only, never what a page draws: journey 8 runs over the real stores.
 */
const laps = (journey: number): ((step: string) => void) => {
  let from = performance.now();
  return (step) => {
    const now = performance.now();
    console.log(`journey ${journey}, ${((now - from) / 1000).toFixed(1)} s: ${step}`);
    from = now;
  };
};

/** A phone in the hand: the suite's size, pressed by a finger, the page loaded cold. */
const cold = async (base = WRITE_BASE): Promise<void> => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  await app.open(base);
  await untilReplica(page);
};

/** The events the box's chain holds for `todo` by `by` (this owner; a tapped card writes as another actor, so `null` for any), as `Kind(todo='…'` names them, in no order. */
const written = (todo: string, by: string | null = owner.actor): Promise<string[]> =>
  page.evaluate<string[]>(`(async () => {${CHAIN_LITERALS}
    return literals.map((o) => o.literal ?? "")
      .filter((l) => l.includes("(todo='${todo}'") && (${JSON.stringify(by)} === null || l.includes("actor='${by}'")))
      .map((l) => /event=([A-Za-z]+)\\(todo=/.exec(l)?.[1] ?? "");
  })()`);

/** The box's own record of a todo, as its read route answers. */
const boxTodo = <T>(todo: string, read: string): Promise<T> =>
  page.evaluate<T>(`fetch("/api/todo/${todo}").then((r) => r.json()).then((b) => ${read})`);

/** Set a field's value as the keyboard would, so the page's own handler reads it. */
const fill = (selector: string, text: string): Promise<boolean> =>
  page.evaluate<boolean>(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    node.value = ${JSON.stringify(text)};
    node.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);

/** A todo's line, the list that hides it tapped open, then tapped open in place. */
const openLine = async (todo: string): Promise<void> => {
  await reveal(page, todo);
  await answered(page, `the line of ${todo}`, () => page.click(rowTitle(todo)));
  await page.waitFor(`document.querySelector('${rowActs(todo)}') !== null`);
};

/** A todo's own page, from its line's Open. */
const openPage = async (todo: string): Promise<void> => {
  await openLine(todo);
  await answered(page, `Open on ${todo}`, () => page.click(`${rowActs(todo)} a[href="#/todo/${todo}"]`));
  await page.waitFor(`window.location.hash === "#/todo/${todo}"`);
};

/** Unfold a panel of the todo page by its fold. */
const unfold = async (panel: string): Promise<void> => {
  await page.waitFor(`document.querySelector("${panel} .prosopon-fold") !== null`);
  await answered(page, `the fold of ${panel}`, () => page.click(`${panel} .prosopon-fold`));
};

/** A todo added from the list's sheet, listed and held by the box; its id answers. */
const add = async (body: string): Promise<string> => {
  await answered(page, "the add handle", () => page.click(ADD_HANDLE));
  await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
  await page.type(".prosopon-sourcefield-text", body);
  await answered(page, "Add", () => page.click(".addbtn"));
  const id = body.toLowerCase().replace(/[^a-z0-9]+/g, "");
  await page.waitFor(`document.querySelector('${row(id)}') !== null`);
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.authored?.text === ${JSON.stringify(body)}))`);
  return id;
};

app.scene("journey 1: a todo added from the page is listed, done from its line and gone, and the chain holds both writes", async () => {
  const done = laps(1);
  await cold();
  done("the page loads cold");
  const before = await everyTodo(page);
  const id = await add("Renew the lease");
  done("the todo is added");
  await openLine(id);
  assert.deepEqual((await everyTodo(page)).filter((todo) => !before.includes(todo)), [id], "one new line, named by its body");
  await page.waitFor(`document.querySelector('${rowDone(id)}') !== null`);
  await answered(page, "Done", () => page.click(rowDone(id)));
  await page.waitFor(`document.querySelector('${row(id)}') === null`);
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`);
  assert.deepEqual((await written(id)).sort(), ["Authored", "Completed"], "one add and one done");
  done("the todo is done and the chain read");
});

/** What a person can read on the Inbox's card `key`, `gone` once it leaves: its act row, controls, question, outcome and the toast. */
const seen = (key: string): Promise<string> =>
  page.evaluate<string>(`(() => {
    const card = document.querySelector('.inboxpage .proposal[data-key="${key}"]');
    const toasts = document.querySelector("#toast:not([hidden])")?.textContent ?? "";
    if (card === null) return "gone · " + toasts;
    const row = card.querySelector(".proposalact-row");
    const controls = [...(row?.querySelectorAll("button") ?? [])].map((b) => b.className).join(",");
    return [row?.innerText, controls, card.querySelector(".proposalask:not([hidden])")?.innerText, card.querySelector(".proposaloutcome")?.textContent, toasts].join(" · ");
  })()`);

/** The Inbox's standing cards, each by key with its kind (`changes`, `email`, …). */
const standing = (): Promise<{ key: string; kind: string }[]> =>
  page.evaluate(`[...document.querySelectorAll(".inboxpage .proposal.proposal-standing")].map((card) => ({
    key: card.dataset.key,
    kind: [...card.classList].find((c) => c.startsWith("proposal-act-"))?.slice("proposal-act-".length) ?? "",
  }))`);

/** The setup groups folded open, so every card of them is on the screen. */
const unfolded = (): Promise<unknown> =>
  page.evaluate(`[...document.querySelectorAll('.inboxpage .setupgroup .prosopon-fold[aria-expanded="false"]')].forEach((f) => f.click())`);

/** Every request that hands the box a tap (the Inbox store's objects). */
const THE_TAP = ["*/api/stores/inbox/objects*"];

/** The acts a card offers once it offers one: its kind, and the buttons of its act row and its open question, bar Reply. */
const offered = (key: string): Promise<{ kind: string; acts: string[] } | null> =>
  page.evaluate(`(() => {
    const card = document.querySelector('.inboxpage .proposal[data-key="${key}"].proposal-standing');
    if (card === null) return null;
    const kind = [...card.classList].find((c) => c.startsWith("proposal-act-"))?.slice("proposal-act-".length) ?? "";
    const acts = [...card.querySelectorAll('.proposalact-row button, .proposalask:not([hidden]) button')].map((b) => [...b.classList].find((c) => c.startsWith("act-"))).filter((act) => act !== "act-replyto");
    return { kind, acts };
  })()`);

/**
 * Every act of the card `key` pressed as a person presses it, answered within `TAP_MS`, while the box takes no tap. A
 * press is watched until the page has settled, save `act-store`'s, watched for the whole `TAP_MS`: it asks a value, and
 * each other act opens a question or a reason, as `tapForReal`'s presses, watched that long, do.
 */
async function pressEveryAct(key: string, acts: readonly string[]): Promise<void> {
  const card = `.inboxpage .proposal[data-key="${key}"]`;
  const press = (selector: string, what: string, stays: "timed" | "settled" = "settled"): Promise<void> =>
    answered(page, `${what} on ${key}`, () => page.click(selector), stays);
  const asks = (selector: string): Promise<boolean> => page.evaluate<boolean>(`document.querySelector('${card} ${selector}') !== null`);
  const heldHere = async (act: string): Promise<void> =>
    page.waitFor(`document.querySelector('${card}') === null`, { timeout: 5000 }).catch(async () => {
      assert.fail(`${key} ${act}: the card does not leave at the tap (${await seen(key)})`);
    });
  for (const act of acts) {
    await press(`${card} .${act}`, act, act === "act-store" ? "timed" : "settled");
    if (act === "act-dismiss") {
      assert.ok(!(await seen(key)).includes("Say why first"), "no earlier refusal is on screen");
      await press(`${card} .act-dismiss.confirming`, "a dismissal with no reason");
      assert.match(await seen(key), /Say why first/);
      await press(`${card} .act-canceldismiss`, "keeping the card");
    } else if (act !== "act-store") {
      assert.ok(await asks(".act-cancelsend"), `${key} ${act}: the press opens a question, as tapForReal's Confirm does`);
      await press(`${card} .act-cancelsend`, `no to ${act}`);
    }
  }
  const act = acts.find((a) => a !== "act-dismiss" && a !== "act-store") ?? "act-dismiss";
  await press(`${card} .${act}`, act);
  if (act === "act-dismiss") await page.type(`${card} [data-field^=reason]`, "e2e every act");
  await press(`${card} .${act}.confirming`, `${act}, answered`);
  await heldHere(act);
}

/** The standing cards of `kind`, by key. */
const ofKind = async (kind: string): Promise<string[]> => (await standing()).filter((card) => card.kind === kind).map((card) => card.key);

/** Every todo of the chain with its state: what a tap writes, without the prices, which move with the clock. */
const states = async (): Promise<string[]> => (await fold(page)).map((entry) => `${entry.todo} ${entry.state}`).sort();

/** The selector of the triage card whose words hold `holds` (or, with `not`, the first that does not). */
const triageCard = async (holds: string, not = false): Promise<string> => {
  const key = await page.evaluate<string>(
    `[...document.querySelectorAll('.inboxpage .proposal[data-conversation="triage"]')].find((c) => c.textContent.includes("${holds}") !== ${not})?.dataset.key ?? ""`,
  );
  assert.notEqual(key, "", "the triage run is drawn as a card");
  return `.inboxpage .proposal[data-key="${key}"]`;
};

async function tapForReal(closed: string, done: (step: string) => void): Promise<void> {
  const dismissed = await triageCard(closed, true);
  const confirmed = await triageCard(closed);
  const before = await states();
  const waiting = (await ofKind("changes")).length;
  await answered(page, "Dismiss", () => page.click(`${dismissed} .act-dismiss`));
  await page.waitFor(`document.querySelector('${dismissed} [data-field^=reason]') !== null`);
  await page.type(`${dismissed} [data-field^=reason]`, "the rain did it");
  await answered(page, "Dismiss, with its reason", () => page.click(`${dismissed} .act-dismiss.confirming`));
  await page.waitFor(`document.querySelector('${dismissed}') === null`, { timeout: 15000 });
  assert.equal((await ofKind("changes")).length, waiting - 1, "one card of changes fewer waits");
  assert.deepEqual(await states(), before, "a dismissal writes no todo");
  done("a dismissal is taken");

  await answered(page, "Confirm", () => page.click(`${confirmed} .act-confirm`));
  await page.waitFor(`document.querySelector('${confirmed} .proposalconfirm') !== null`);
  await answered(page, "Confirm, asked", () => page.click(`${confirmed} .act-confirm.confirming`));
  await page.waitFor(`document.querySelector('${confirmed}') === null`, { timeout: 15000 });
  assert.equal((await ofKind("changes")).length, waiting - 2, "and one more");
  // The answer leaves its card at the tap and reaches the chain when its hold ends.
  const end = Date.now() + 25000;
  while (!(await states()).includes(`${closed} completed`) && Date.now() < end) await new Promise((r) => setTimeout(r, 250));
  assert.ok((await states()).includes(`${closed} completed`), "the chain holds the todo the confirmed card closed");
  done("a confirm is taken and lands");
}

/** Every act of each offer among `cards` (a kind and its acts) pressed while the box takes no tap, on one card of it; the kinds of the cards that offered one. */
async function holdEveryAct(cards: readonly { key: string }[], done: (step: string) => void): Promise<Set<string>> {
  const pressed = new Set<string>();
  const offers = new Set<string>();
  for (const { key } of cards) {
    await unfolded();
    // A person presses a card once it offers an act. The page keeps replacing cards while it hears the box (a card
    // another one replaces goes, and the box settles a setup card of its own), so a card that offers none within the
    // wait is one the box settled meanwhile; the caller names a kind no card of was pressed.
    await page.waitFor(`document.querySelector('.inboxpage .proposal[data-key="${key}"].proposal-standing .proposalact-row button') !== null`, { timeout: 30000 }).catch(() => undefined);
    const card = await offered(key);
    if (card === null || card.acts.length === 0) {
      done("a card that offers no act");
      continue;
    }
    pressed.add(card.kind);
    const offer = JSON.stringify(card);
    if (offers.has(offer)) continue;
    offers.add(offer);
    await pressEveryAct(key, card.acts);
    done(`every act of a card of kind ${card.kind}`);
  }
  return pressed;
}

/** The device's held taps dropped, as a tab that never runs again drops them: left in its replica they would land in the next journey. */
const letGoOfHeldTaps = async (): Promise<void> => {
  await page.navigate(`${WRITE_BASE}/manifest.webmanifest`);
  await page.evaluate(`new Promise((done) => { const r = indexedDB.deleteDatabase("suzatary"); r.onsuccess = r.onerror = r.onblocked = () => done(true) })`);
};

app.scene("journey 2: a card's every act answers; a tap the box takes ends the card, and one it has not taken is held and moves nothing", async () => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  await page.attachWorkers();
  const done = laps(2);
  const closed = "e2eeveryact";
  rerunTriage("--hold", closed);
  done("the triage run files its card");
  for (const said of ["propose an act", "connect my Family calendar", "put the dentist in my calendar", "propose a test changeset", "propose the harrow reply"]) {
    await converse(page, WRITE_BASE, said);
    done(`a conversation: ${said}`);
  }
  await openInbox(page, WRITE_BASE);
  await unfolded();
  const KINDS = ["changes", "email", "auth", "connect", "calendar_event", "secret", "disconnect", "restore"];
  await page.waitFor(`${JSON.stringify(KINDS)}.every((k) => document.querySelector(".inboxpage .proposal-standing.proposal-act-" + k + " .proposalact-row button") !== null)`, { timeout: 20000 });
  done("the Inbox draws every kind of card");
  await tapForReal(closed, done);
  const chain = await states();
  await page.block(THE_TAP);
  try {
    assert.deepEqual([...(await holdEveryAct(await standing(), done))].sort(), [...KINDS].sort(), "every card kind was pressed");
    assert.deepEqual(await states(), chain, "the chain holds none of the held acts");
  } finally {
    await letGoOfHeldTaps();
    await page.block([]);
  }
  done("the held taps are let go");
});

// Journey 7: the box is out of reach for one confirm. The page answers and the chain does not move; once the box
// answers again the held tap lands once, and a reload does not send it a second time.
app.scene("journey 7: a confirm tapped with the box out of reach is held, lands once when the box answers, and a reload does not send it again", async () => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  await page.attachWorkers();
  const done = laps(7);
  const closed = "e2eofflinetap";
  rerunTriage("--hold", closed);
  await openInbox(page, WRITE_BASE);
  const confirmed = await triageCard(closed);
  assert.deepEqual(await written(closed, null), [], "the chain holds nothing of the todo before the tap");
  done("the Inbox draws the card");
  await page.block(THE_TAP);
  try {
    await answered(page, "Confirm", () => page.click(`${confirmed} .act-confirm`));
    await page.waitFor(`document.querySelector('${confirmed} .proposalconfirm') !== null`);
    await answered(page, "Confirm, asked", () => page.click(`${confirmed} .act-confirm.confirming`));
    await page.waitFor(`document.querySelector('${confirmed}') === null`, { timeout: 5000 });
    await page.waitFor(`(document.getElementById("outbox")?.textContent ?? "").includes("not sent yet")`, { timeout: 15000 });
    assert.deepEqual(await written(closed, null), [], "the box holds nothing while it takes no tap");
  } finally {
    await page.block([]);
  }
  done("the confirm is held while the box takes no tap");
  // The held tap goes again by itself, at the pacer's pace: no reload, no second press.
  await page.waitFor(`document.querySelector('${confirmed}') === null`, { timeout: 30000 });
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${closed}" && e.state === "completed"))`);
  const landed = (await written(closed, null)).sort();
  assert.deepEqual(landed, ["Authored", "Completed"], "the tap landed once: one add and one done");
  done("the held tap lands");

  await page.reload();
  await untilReplica(page);
  // The pacer's first wake is a second after the page loads.
  await new Promise((done) => setTimeout(done, 3000));
  assert.deepEqual((await written(closed, null)).sort(), landed, "a reload sends the landed tap no second time");
  done("a reload sends nothing again");
});

/** A tag of a model's own call syntax, whole or with its opening cut. */
const CALL_MARKUP = /<\/?(function_calls|invoke|parameter)\b|name="[a-z_]+">/;

app.scene("journey 3: a question asked on the secretary's page is answered there in prose, never call markup, and the box holds the round", async () => {
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  const done = laps(3);
  const id = await freshConversation(page, WRITE_BASE);
  done("a fresh conversation");
  await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await page.waitFor(`document.querySelector("#compose") !== null`);
  await page.type("#compose", "what is still open");
  await answered(page, "Send", () => page.click(".composesend"));
  await page.waitFor(
    `[...document.querySelectorAll(".turntext, .answerblock")].some((t) => t.textContent.includes("Nothing has changed since the last briefing."))`,
  );
  done("the question is answered");
  // The script's first reply to this is call markup: the box asks again, and the round holds the second reply's prose.
  // Every mutation of the page records what it draws. The first reply's markup shows while that reply streams, since
  // the box cannot know it is malformed before it ends; once the box asks again, no sample may hold it beside the second reply.
  await page.evaluate(`(() => {
    window.__drawn = [];
    new MutationObserver(() => window.__drawn.push(document.querySelector("#view")?.textContent ?? "")).observe(document.body, { subtree: true, childList: true, characterData: true });
  })()`);
  await page.type("#compose", "answer in call markup");
  await answered(page, "Send", () => page.click(".composesend"));
  await page.waitFor(
    `[...document.querySelectorAll(".turntext, .answerblock")].some((t) => t.textContent.includes("The renewal and the permit are both still open."))`,
  );
  const samples = await page.evaluate<string[]>(`window.__drawn`);
  assert.ok(samples.length > 0, "the stream drew");
  const mixed = samples.find((sample) => CALL_MARKUP.test(sample) && sample.includes("The renewal and the permit"));
  assert.equal(mixed, undefined, `no instant of the stream draws the first reply's markup beside the second reply: ${mixed}`);
  const drawn = await page.evaluate<string>(`[...document.querySelectorAll("#view .round")].map((r) => r.textContent).join("\\n")`);
  assert.ok(!CALL_MARKUP.test(drawn), `the rounds hold prose, never call markup: ${drawn}`);
  const held = atTheTerminal(["secretary", "show", id]);
  assert.ok(held.includes("what is still open"), `the box holds the question: ${held}`);
  assert.ok(held.includes("Nothing has changed since the last briefing."), `and its answer: ${held}`);
  assert.ok(held.includes("The renewal and the permit are both still open."), `and the answer read on the second ask: ${held}`);
  assert.ok(!CALL_MARKUP.test(held), `and no call markup: ${held}`);
  done("the second question is answered and the box read");
});

app.scene("journey 4: a todo's text and its date are edited on its page, and the box holds both", async () => {
  const done = laps(4);
  await cold();
  done("the page loads cold");
  const id = todos.high.id;
  const authored = (await written(id)).filter((kind) => kind === "Authored").length;
  await openPage(id);
  await openEditSheet(page);
  await fill(`${EDIT_SHEET} .prosopon-sourcefield-text`, "File the permit, edited");
  await answered(page, "Save", () => page.click(EDIT_SAVE));
  await page.waitFor(`document.querySelector(".todolead")?.textContent?.includes("edited") === true`);
  await page.waitFor(`fetch("/api/todo/${id}").then((r) => r.json()).then((b) => b.entry.authored.body === "File the permit, edited")`);

  done("the text is edited");
  await unfold(".deferbox");
  const day = new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  await fill(".deferbox input[type=date]", day);
  await answered(page, "Defer", () => page.click(".deferbox .addbtn"));
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${id}")?.value === 1)`);
  assert.equal((await written(id)).filter((kind) => kind === "Authored").length, authored + 2, "the chain holds the edit and the date");
  assert.equal(await boxTodo<string>(id, "b.entry.authored.body"), "File the permit, edited");
  await answered(page, "Back", () => page.click(".prosopon-tilelines .prosopon-crumbs .back"));
  await reveal(page, id);
  await page.waitFor(`document.querySelector('${row(id)} .rowtitle')?.textContent?.includes("edited") === true`);
  done("the date is set and the list drawn");
});

app.scene("journey 5: a situation's level is set from its page, and the list draws the level that its finished work gives it", async () => {
  const done = laps(5);
  await cold();
  done("the page loads cold");
  const situation = "steadiness";
  atTheTerminal(["situation", "add", situation, "--body", "Steadiness", "--level", "0.6", "--why", "Declared by the journey."]);
  const todo = await add("Give me a move");
  done("a situation and a todo are added");
  const level = `[...document.querySelectorAll(".stand .goal")].find((g) => g.textContent.includes("Steadiness"))?.querySelector(".rowlevels")?.textContent`;

  await page.navigate(`${WRITE_BASE}/#/todo/${situation}`);
  await page.waitFor(`document.querySelector(".levelbox .prosopon-fold") !== null`);
  await unfold(".levelbox");
  await page.waitFor(`document.getElementById("level-percent")?.value === "60"`);
  await fill("#level-percent", "30");
  await fill("#level-why", "The journey found it worse.");
  await answered(page, "Set level", () => page.click(".levelbox .prosopon-button"));
  await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${situation}")?.value === 0.3)`);

  done("the level is set");
  atTheTerminal(["todo", "update", todo, "--moves", `+${situation}=0.7`]);
  atTheTerminal(["todo", "done", todo]);

  done("the todo is linked and done");
  await page.navigate(`${WRITE_BASE}/#/`);
  // The list held the writes back behind its updates line; a load holds nothing.
  await page.reload();
  await page.waitFor(`document.querySelectorAll("${ROWS}").length > 0`);
  await everyTodo(page);
  // Finishing the todo writes nothing on the situation: the plan reads the completion. The terminal wrote both.
  await page.waitFor(letIn(`${level} === "70%"`));
  done("the list draws the level");
});

app.scene("journey 9: a goal is picked on a todo's page, its level typed and saved, and the todo shows the pair", async () => {
  const done = laps(9);
  await cold();
  done("the page loads cold");
  const goal = "calmness";
  atTheTerminal(["situation", "add", goal, "--body", "Calmness", "--level", "0.6", "--why", "Declared by the journey."]);
  const todo = await add("Close the window");
  done("a situation and a todo are added");
  await page.navigate(`${WRITE_BASE}/#/todo/${todo}`);
  await openEditSheet(page);
  await fill("#serves-find", "calmness");
  await page.waitFor(`document.querySelectorAll(".servespicks .prosopon-button").length === 1`);
  await page.click(".servespicks .prosopon-button");
  await fill(`#serves-done-${goal}`, "70");
  await answered(page, "Save", () => page.click(EDIT_SAVE));
  await page.waitFor(`document.querySelector(".todomoves")?.textContent.includes("If you do it70%") === true`);
  done("the level is saved and the pair drawn");
});

/** The server journey 6 deploys under: it serves the bundle `SUZATARY_E2E_BEFORE` names (a deploy gives the one the box
 * served until then, else it is the newest tag's, `scripts/before-web.sh`) until the scene copies this tree's over it and
 * names the new build in its build file. */
const BEFORE = required("E2E_BASE_BEFORE");

/** The list of 2.2.36, which has no `ROWS`; `inOldList` and `doneInOldList` go when the box serves 2.2.39 or later. */
const inOldList = (todo: string): string => `document.querySelector('.tree :is(.row, .peek)[data-todo="${todo}"]') !== null`;
const doneInOldList = async (todo: string): Promise<void> => {
  const line = `.tree .row[data-todo="${todo}"]`;
  if (await page.evaluate<boolean>(`document.querySelector('${line}') === null`)) {
    await answered(page, `the group folding ${todo}`, () =>
      page.clickNode(`document.querySelector('.tree .peek[data-todo="${todo}"]').closest("section.group").querySelector(".groupfold > .prosopon-fold")`));
  }
  await answered(page, `the line of ${todo}`, () => page.click(`${line} .rowmain`));
  const button = `.rowopen[data-todo="${todo}"] .act-done`;
  await page.waitFor(`document.querySelector('${button}') !== null`);
  await answered(page, "Done on the old list", () => page.click(button));
};

app.scene("journey 6: a page of the release before, under a deploy of this build, takes a tap, reloads itself and says so, or keeps the tap until its Reload", async () => {
  const done = laps(6);
  await trustThisDevice(page, BEFORE, required("E2E_BEFORE_INSTANCE"));
  const id = todos.high.id;
  await page.viewport(PHONE[0], PHONE[1], "Finger");
  await page.navigate(`${BEFORE}/#/`);
  await page.waitFor(`document.querySelector("${ROWS}") !== null || ${inOldList(id)}`);
  await untilReplica(page);
  const old = await page.evaluate<boolean>(inOldList(id));
  if (!old) await reveal(page, id);
  done("the release before loads cold");
  assert.deepEqual(
    await page.evaluate<string[]>(`performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.endsWith("/app.js"))`),
    ["/b/e2e-before/app.js"],
    "the page runs the release before",
  );
  await page.evaluate(`(window.e2eBefore = true)`);
  const dist = required("E2E_BEFORE_DIST");
  rmSync(dist, { recursive: true, force: true });
  cpSync("web/dist", dist, { recursive: true });
  writeFileSync(required("E2E_BEFORE_BUILD"), "e2e-now\n");

  await (old ? doneInOldList(id) : doneFromList(page, id));
  // A box of a newer contract refuses the old page's act; the page keeps it and offers the new build.
  const landed = `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "completed"))`;
  const offered = `document.querySelector(".updatedreload") !== null`;
  await page.waitFor(`${landed}.then((there) => there || ${offered})`);
  if (await page.evaluate<boolean>(`${landed}.then((there) => !there && ${offered})`)) {
    await page.click(".updatedreload");
    await page.waitFor(`window.e2eBefore === undefined && performance.getEntriesByType("resource").some((e) => new URL(e.name).pathname === "/b/e2e-now/app.js")`);
    await page.waitFor(landed);
  } else if (!(await page.evaluate<boolean>(`window.e2eBefore === true`))) {
    await page.waitFor(`document.querySelector(".updated")?.textContent?.includes("Updated to") === true`);
  }
  assert.deepEqual((await written(id)).filter((kind) => kind === "Completed"), ["Completed"], "the act lands once");
  done("a tap under the deploy lands");
});

app.scene("journey 10: the most urgent action stands on the first screen, Done puts it in the pile, and Undo returns it to its place", async () => {
  const done = laps(10);
  await cold();
  await page.waitFor(`document.querySelector("${ROWS}") !== null`);
  done("the page loads cold");
  const listed = await shownTodos(page);
  const urgent = listed[0];
  assert.ok(urgent !== undefined, "the list holds an action");
  const state = `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.find((e) => e.todo === "${urgent}")?.state)`;
  assert.ok(
    await page.evaluate<boolean>(`(() => {
      const line = document.querySelector('${row(urgent)}').getBoundingClientRect();
      const top = document.elementFromPoint(line.left + line.width / 2, line.bottom - 2);
      return window.scrollY === 0 && line.top >= 0 && top?.closest('${ROWS}')?.querySelector('[data-todo="${urgent}"]') != null;
    })()`),
    `${urgent} stands whole on the first screen, under nothing`,
  );
  done("the most urgent action is on the first screen");
  await answered(page, "Done", () => page.click(rowDone(urgent)));
  await page.waitFor(`document.querySelector('${row(urgent)}') === null && ${piledSays(urgent)} !== ""`);
  await page.waitFor(`${state}.then((s) => s === "completed")`);
  done("it is done, in the pile and on the chain");
  await answered(page, "Undo", () => page.click("#toast:not([hidden]) .prosopon-toastact"));
  await page.waitFor(`document.querySelector('${row(urgent)}') !== null`);
  await page.waitFor(`${state}.then((s) => s === "open")`);
  assert.deepEqual(await shownTodos(page), listed, "every line stands where it stood");
  done("Undo puts it back in its place");
});

/**
 * The copy world of a deploy's run: the served stores, copied and served as a writer. A run in the tree half has no copy,
 * and no scene of it.
 */
const COPY = process.env["E2E_BASE_COPY"];

/**
 * A step over the copy. The stores behind it hold real words, so a failure says the journey, the step and the core's
 * error, which names hashes, and never what the page drew.
 */
const copyStep = async (done: (step: string) => void, step: string, run: () => Promise<void>): Promise<void> => {
  try {
    await run();
    done(step);
  } catch (error: unknown) {
    const toast = await page.evaluate<string>(`document.querySelector("#toast:not([hidden])")?.textContent ?? ""`).catch(() => "");
    const drawn = await page.evaluate<string>(`[...document.querySelectorAll(".inboxpage .proposal")].map((c) => c.dataset.conversation).join(",")`).catch(() => "");
    const said = error instanceof Error ? error.message : String(error);
    throw new Error(`journey 8, ${step}: ${said.slice(0, 600)}${toast === "" ? "" : ` (the page's toast: ${toast.slice(0, 300)})`} (cards drawn, by conversation: [${drawn}])`);
  }
};

if (COPY !== undefined) {
  const instance = required("E2E_COPY_INSTANCE");
  // The scene files its own two cards through the fixture's seam, so that no card of the deployment is answered, even in
  // the copy. The device must still read every stored object of the inbox to spell its taps.
  app.bare("journey 8: over a copy of the served stores, a card the journey dismisses and one it confirms are both taken by the box", async () => {
    const [dismissed, confirmed] = ["e2ecopydismissed", "e2ecopyconfirmed"];
    const done = laps(8);
    await copyStep(done, "the device is trusted in the copy", () => trustThisDevice(page, COPY, instance).then(() => undefined));
    await copyStep(done, "the page loads the copy cold", () => cold(COPY));
    await copyStep(done, "the journey files its cards", async () => {
      const filed = rerunTriageAt(instance, "--hold", dismissed, "--hold", confirmed);
      assert.ok(filed.ran, `the copy took no cards: ${filed.refused}`);
    });
    let [dismissCard, confirmCard] = ["", ""];
    await copyStep(done, "the Inbox draws the cards", async () => {
      await openInbox(page, COPY);
      await page.waitFor(
        `${JSON.stringify([dismissed, confirmed])}.every((todo) => [...document.querySelectorAll('.inboxpage .proposal[data-conversation="triage"]')].some((c) => c.textContent.includes(todo)))`,
        { timeout: 30000 },
      );
      [dismissCard, confirmCard] = [await triageCard(dismissed), await triageCard(confirmed)];
    });
    await copyStep(done, "the dismissal is tapped, with its reason", async () => {
      await answered(page, "Dismiss", () => page.click(`${dismissCard} .act-dismiss`));
      await page.waitFor(`document.querySelector('${dismissCard} [data-field^=reason]') !== null`);
      await page.type(`${dismissCard} [data-field^=reason]`, "the journey over the copy");
      await answered(page, "Dismiss, with its reason", () => page.click(`${dismissCard} .act-dismiss.confirming`));
    });
    await copyStep(done, "the confirm is tapped", async () => {
      await answered(page, "Confirm", () => page.click(`${confirmCard} .act-confirm`));
      await page.waitFor(`document.querySelector('${confirmCard} .proposalconfirm') !== null`);
      await answered(page, "Confirm, asked", () => page.click(`${confirmCard} .act-confirm.confirming`));
    });
    await copyStep(done, "the box takes both taps: each card leaves", async () => {
      await page.waitFor(`document.querySelector('${dismissCard}') === null && document.querySelector('${confirmCard}') === null`, { timeout: 30000 });
    });
    await copyStep(done, "the box's chain holds what the confirm promised and nothing of the dismissal", async () => {
      await page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${confirmed}" && e.state === "completed"))`);
      const held = (await fold(page)).map((entry) => entry.todo);
      assert.ok(!held.includes(dismissed), `the dismissed card's todo ${dismissed} is on the chain`);
    });
  });
}
