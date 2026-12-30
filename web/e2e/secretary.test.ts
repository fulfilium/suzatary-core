/**
 * The secretary end to end: the real server, routes and stores, with a scripted model (`--model-fixture`) and a
 * postman that records instead of sending (`--smtp-fixture`), both compiled out of the shipped binary. Every scene that
 * moves a conversation runs on `E2E_BASE_WRITE`; the one that reads the box's own rounds on `E2E_BASE_PROPOSED`.
 */

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { BACK, DOOR, NEWS, newsSays, rowAct, DESKTOP, PHONE, PROPOSED_BASE, askAtTheTerminal, suite, topicRounds, unfolded, WRITE_BASE, converse, freshConversation, opened, ROWS, PICTURES } from "./harness";
import cast from "../test/cast";

const { owner, counsel } = cast.world;

const app = await suite("secretary");
// The scene "search finds what was said…" has gone red with its Send held in the tab for the whole wait while the box
// idled; a red scene here is read by its trace: every request, every frame the streams delivered, and what was open.
await app.journal();

const SUBJECT = "The deed documents";

/** The Inbox is checked by this proposal's own row, never by a count, since the box and another round file cards meanwhile. */
app.scene("dismissing a proposal drops it from the Inbox and shows the reason", async () => {
  await converse(app.page, WRITE_BASE, "propose the reply to dismiss");
  await app.page.waitFor(`document.querySelector(".proposal .act-dismiss") !== null`, {
    timeout: 20000,
  });
  const conversation = await app.page.evaluate<string>(`location.hash`);
  const key = await app.page.evaluate<string>(`document.querySelector(".proposal").dataset.key`);
  const row = (k: string): string => `document.querySelector('.inboxpage .proposal[data-key="${k}"]') !== null`;

  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(row(key), { timeout: 15000 });

  const other = await app.page.evaluate<string>(
    opened("Untitled"),
  );
  await askAtTheTerminal(other, "propose another reply meanwhile");

  await app.page.navigate(`${WRITE_BASE}/${conversation}`);
  await app.page.waitFor(`document.querySelector(".proposal .act-dismiss") !== null`, {
    timeout: 15000,
  });
  await app.page.click(".proposal .act-dismiss");
  // It asks for a reason the next answer can use, and an empty one is refused before the request.
  await app.page.waitFor(`document.querySelector("[data-field^=reason]") !== null`, { timeout: 4000 });
  await app.page.click(".proposal .act-dismiss.confirming");
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal-dismissed").length`),
    0,
    "a dismissal with no reason is not sent",
  );
  await app.page.type("[data-field^=reason]", "wrong person, this goes to Mira");
  await app.page.click(".proposal .act-dismiss.confirming");
  await app.page.waitFor(`document.querySelector(".proposal-dismissed") !== null`, {
    timeout: 15000,
  });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".proposaloutcome").textContent`),
    /^Dismissed: wrong person, this goes to Mira$/,
  );
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-send").length`),
    0,
    "an answered proposal offers no Send",
  );
  // The act line lands after the dismissal, so the card can read Dismissed first.
  await app.page.waitFor(`${said("act")}.includes("dismissed it: wrong person")`, { timeout: 15000 });

  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(row(`${other}/0`), { timeout: 20000 });
  await app.page.waitFor(`!(${row(key)})`, { timeout: 15000 });
});

app.scene("a changeset card shows the diff, and Confirm applies it", async () => {
  await converse(app.page, WRITE_BASE, "propose a test changeset");
  await app.page.waitFor(`document.querySelector(".proposal") !== null`, { timeout: 20000 });

  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposal .diffline").textContent`),
    "add e2echangesettest · complete e2echangesettest",
  );
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".proposal .proposaldetails .prosopon-fold").getAttribute("aria-expanded") === "true"`), false);
  await app.page.click(".proposal .proposaldetails .prosopon-fold");
  await app.page.waitFor(`document.querySelector(".proposal .proposaldetails .prosopon-fold").getAttribute("aria-expanded") === "true"`, { timeout: 4000 });

  const rows = await app.page.evaluate<string>(
    `JSON.stringify([...document.querySelectorAll(".proposal .proposedobject")].map((row) => row.className))`,
  );
  const parsed = JSON.parse(rows) as string[];
  assert.equal(parsed.length, 2, `an add and a complete: ${rows}`);
  assert.ok(parsed.some((cls) => cls.includes("act-added")), rows);
  assert.ok(parsed.some((cls) => cls.includes("act-completed")), rows);

  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-confirm").length`),
    1,
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposal .act-dismiss").textContent`),
    "Dismiss",
  );
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-replyto").length`),
    1,
  );
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-send").length`),
    0,
    "a changeset offers no Send",
  );

  await app.page.click(".proposal .act-confirm");
  await app.page.waitFor(`document.querySelector(".proposalconfirm") !== null`, { timeout: 4000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".proposalconfirm").textContent`),
    /Apply these 2 changes\?/,
  );
  await app.page.click(".proposal .act-confirm.confirming");
  await app.page.waitFor(`document.querySelector(".proposal-applied") !== null`, { timeout: 15000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".proposaloutcome").textContent`),
    /^Applied: 2 changes$/,
  );

  await app.page.navigate(`${WRITE_BASE}/#/todo/e2echangesettest`);
  await app.page.waitFor(`document.querySelector(".todoid") !== null`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".todoid").textContent`),
    "e2echangesettest",
  );
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".chip.done")?.textContent ?? ""`),
    /completed/i,
  );
});

/** `Outside::Recorded` performs the act within the tap; the sign-in URL is a link because the box wrote it. */
app.scene("a proposed act shows the account, and Run performs it in one round trip", async () => {
  await converse(app.page, WRITE_BASE, "propose an act");
  await app.page.waitFor(`document.querySelector(".proposal") !== null`, { timeout: 20000 });
  await unfolded(app.page, ".proposal .proposaldetails .prosopon-fold");

  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposalact").textContent`),
    "Proposed act",
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposalbody").textContent`),
    `Authorise ${owner.email} to sync mail (IMAP).`,
  );
  assert.equal(
    await app.page.evaluate<string>(
      `[...document.querySelectorAll('.proposalfield')].find((f) => f.querySelector('.proposallabel').textContent === 'Account')?.querySelector('.proposalvalue').textContent ?? ''`,
    ),
    owner.email,
  );
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-run").length`),
    1,
    "a standing act proposal offers exactly one Run",
  );

  await app.page.click(".proposal .act-run");
  await app.page.waitFor(`document.querySelector(".proposalconfirm") !== null`, { timeout: 4000 });
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposalconfirm").textContent`),
    `Authorise ${owner.email} to sync mail (IMAP)?`,
  );
  await app.page.click(".proposal .act-run.confirming");
  await app.page.waitFor(`document.querySelector(".proposal-acted") !== null`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposaloutcome").textContent`),
    `Done: imap grant stored for ${owner.email}`,
  );

  // The outcome rides the inbox's store and the turn the conversations', synced apart, so the card may read Done first.
  await app.page.waitFor(`document.querySelectorAll(".turnheld[data-who=box]").length >= 2`, { timeout: 15000 });
  const actTurns = await app.page.evaluate<number>(`document.querySelectorAll(".turnheld[data-who=box]").length`);
  assert.equal(actTurns, 2, "the announced turn and the completion turn");
  assert.equal(
    await app.page.evaluate<string>(
      `document.querySelectorAll(".turnheld[data-who=box]")[0].querySelector(".turntext a.actlink")?.getAttribute("href") ?? ""`,
    ),
    "https://microsoft.com/devicelogin",
    "the sign-in URL is linked because it is the box's line",
  );
  assert.match(
    await app.page.evaluate<string>(
      `document.querySelectorAll(".turnheld[data-who=box]")[0].querySelector(".turntext").textContent`,
    ),
    /ABCD-EFGH/,
  );
  assert.equal(
    await app.page.evaluate<string>(
      `document.querySelectorAll(".turnheld[data-who=box]")[1].querySelector(".turntext").textContent`,
    ),
    `imap grant stored for ${owner.email}`,
  );
});

/** A model's prose may have read attacker-controlled mail, so a URL in it is never a link. */
app.scene("a model turn's URL stays plain text, never a link", async () => {
  await converse(app.page, WRITE_BASE, "give me a link");
  // The URL is in the source, which stands behind the answer's "…" menu.
  await unfolded(app.page, ".turnheld[data-who=model] .turnmore > .prosopon-fold");
  await unfolded(app.page, ".turnsource .prosopon-fold");
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnheld[data-who=model]")].some((t) => t.textContent.includes("https://"))`,
    { timeout: 15000 },
  );
  const modelTurnText = await app.page.evaluate<string>(
    `[...document.querySelectorAll(".turnheld[data-who=model]")].find((t) => t.textContent.includes("https://")).textContent`,
  );
  assert.match(modelTurnText, /https:\/\/example\.test\/status/);
  const linkedInAModelTurn = await app.page.evaluate<boolean>(
    `[...document.querySelectorAll(".turnheld[data-who=model]")].some((t) => t.querySelector("a.actlink") !== null)`,
  );
  assert.equal(linkedInAModelTurn, false, "a model turn's URL must not be an anchor");
});

// A proposal is shown sent once its message has gone, so the card is read before the tap in the one scene.
app.scene("a proposal card shows the exact text that would be sent, and the tap is accepted for the writing login and records what would go", async () => {
  await converse(app.page, WRITE_BASE, "propose the harrow reply");
  await app.page.waitFor(`document.querySelector(".proposal") !== null`, { timeout: 20000 });
  await unfolded(app.page, ".proposal .proposaldetails .prosopon-fold");

  // Read by label: a positional selector would go wrong the day a proposal carried a `Cc`.
  const card = await app.page.evaluate<string>(
    `JSON.stringify((() => {
       const card = document.querySelector('.proposal');
       const fields = {};
       for (const field of card.querySelectorAll('.proposalfield')) {
         fields[field.querySelector('.proposallabel').textContent] =
           field.querySelector('.proposalvalue').textContent;
       }
       return {
         account: fields['From'],
         to: fields['To'],
         subject: fields['Subject'],
         body: card.querySelector('.proposalbody').textContent,
         state: card.className,
       };
     })())`,
  );
  const shown = JSON.parse(card) as Record<string, string>;
  assert.equal(shown["account"], owner.email);
  assert.equal(shown["to"], counsel.email);
  assert.equal(shown["subject"], "The deed documents");
  assert.match(shown["body"] ?? "", /the last one is scanned/);
  assert.match(shown["state"] ?? "", /proposal-standing/);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".proposal .act-send").length`),
    1,
    "a standing proposal offers exactly one Send",
  );
  await app.page.waitFor(`document.querySelector(".proposal .act-send") !== null`, {
    timeout: 20000,
  });
  await app.page.click(".proposal .act-send");
  // The confirm step names the recipients: a generic "are you sure" is a prompt people press through.
  await app.page.waitFor(`document.querySelector(".proposalconfirm") !== null`, { timeout: 4000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".proposalconfirm").textContent`),
    new RegExp(counsel.email.replace(/\./g, "\\.")),
  );
  await app.page.click(".proposal .act-send.confirming");
  await app.page.waitFor(`document.querySelector(".proposal-sent") !== null`, { timeout: 15000 });

  // `$SUZATARY_E2E_SENT` holds one line per message that would have gone.
  const recorded = process.env["SUZATARY_E2E_SENT"] ?? "";
  assert.notEqual(recorded, "", "the suite names a recorder file");
  // Counted by subject: the recorder is shared with the Inbox's retry scenes.
  const lines = readFileSync(recorded, "utf8")
    .trim()
    .split("\n")
    .filter(Boolean)
    .filter((line) => (JSON.parse(line) as { subject?: string }).subject === SUBJECT);
  assert.equal(lines.length, 1, "exactly one message would have gone");
  const sent = JSON.parse(lines[0] ?? "{}") as Record<string, unknown>;
  assert.deepEqual(sent["to"], [counsel.email]);
  assert.equal(sent["subject"], SUBJECT);
  assert.match(String(sent["body"]), /the last one is scanned/);
});

app.scene("a tap whose receipt is lost is taken once, and the card follows what the box did", async () => {
  const lost = "The reply whose answer is lost";
  await converse(app.page, WRITE_BASE, "propose the reply whose answer is lost");
  await app.page.waitFor(`document.querySelector(".proposal-standing .act-send") !== null`, { timeout: 20000 });
  const conversation = (await app.page.evaluate<string>("location.hash")).replace("#/secretary/", "").split("?")[0] ?? "";
  const card = `.proposal[data-conversation="${conversation}"][data-proposal="0"]`;
  // The post of the tap reaches the box and its receipt does not come back: the tab posts it again, which the box
  // answers as held, and the card is drawn from what the box holds, never from the tap.
  await app.page.attachWorkers();
  await app.page.loseResponses(["/api/stores/inbox/letters"]);
  try {
    await app.page.navigate(`${WRITE_BASE}/#/inbox`);
    await app.page.waitFor(`document.querySelector(${JSON.stringify(`${card} .act-send`)}) !== null`, { timeout: 20000 });
    await app.page.click(`${card} .act-send`);
    await app.page.waitFor(`document.querySelector(".proposalconfirm") !== null`, { timeout: 4000 });
    await app.page.click(`${card} .act-send.confirming`);
    // The receipt never comes back; the card leaves once the pull brings the box's own response.
    await app.page.waitFor(`document.querySelector(${JSON.stringify(`${card}.proposal-standing`)}) === null`, { timeout: 30000 });
  } finally {
    await app.page.resumeRequests();
  }
  // The card leaves at the tap, so the box performs it after this point: wait for the send, then see it was not repeated.
  const recorded = process.env["SUZATARY_E2E_SENT"] ?? "";
  assert.notEqual(recorded, "", "the suite names a recorder file");
  const sentOnce = (): number =>
    (existsSync(recorded) ? readFileSync(recorded, "utf8") : "")
      .split("\n")
      .filter(Boolean)
      .filter((line) => (JSON.parse(line) as { subject?: string }).subject === lost).length;
  for (let waited = 0; sentOnce() === 0 && waited < 30000; waited += 250) await new Promise((done) => setTimeout(done, 250));
  await new Promise((done) => setTimeout(done, 3000));
  assert.equal(sentOnce(), 1, "it went once");
});

app.scene("the strip's middle and way back, and an answer's Copy, Reply and its menu are each 44 px tall, and Reply and the menu 44 px wide", async () => {
  await app.resize(PHONE);
  const heights = (selector: string): string =>
    `[...document.querySelectorAll(${JSON.stringify(selector)})].map((n) => n.getBoundingClientRect().height)`;
  const widths = (selector: string): string =>
    `[...document.querySelectorAll(${JSON.stringify(selector)})].map((n) => n.getBoundingClientRect().width)`;
  const tall = async (selector: string): Promise<void> => {
    await app.page.waitFor(`document.querySelector(${JSON.stringify(selector)}) !== null`, { timeout: 15000 });
    const short = (await app.page.evaluate<number[]>(heights(selector))).filter((h) => h < 44);
    assert.deepEqual(short, [], `${selector}: every one is at least 44 px tall`);
  };
  const wide = async (selector: string): Promise<void> => {
    const narrow = (await app.page.evaluate<number[]>(widths(selector))).filter((w) => w < 44);
    assert.deepEqual(narrow, [], `${selector}: every one is at least 44 px wide`);
  };
  await converse(app.page, WRITE_BASE, "give me a rendered answer");
  // Copy is behind the answer's "…", so the menu is opened and its items measured with it.
  await tall(".turnheld[data-who=model] .turnmore > .prosopon-fold");
  await tall(".turnreply");
  await wide(".turnheld[data-who=model] .turnmore > .prosopon-fold");
  await wide(".turnreply");
  await app.page.click(".turnheld[data-who=model] .turnmore > .prosopon-fold");
  await app.page.waitFor(`document.querySelector(".turnheld[data-who=model] .turnmore .copyanswer") !== null`, { timeout: 15000 });
  await tall(".turnheld[data-who=model] .turnmore .copyanswer");
  for (const control of [NEWS, BACK]) {
    await tall(control);
    await wide(control);
  }
});
app.scene("streaming never scrolls a drifted-up box", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  for (const n of [1, 2, 3, 4, 5]) {
    await app.page.type("#compose", `give me a rendered answer ${n}`);
    await app.page.click(".composesend");
    await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === ${n}`, { timeout: 20000 });
  }
  // The sixth send settles after the reader's wheel, on a page kept busy on purpose: the order a loaded machine makes.
  const settling = await app.page.holdRequests(["/api/stores/inbox/"]);
  await app.page.type("#compose", "give me a rendered answer 6");
  await app.page.click(".composesend");
  await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === 6`, { timeout: 20000 });
  const scroller = `(document.scrollingElement ?? document.documentElement)`;
  await app.page.evaluate(`void setTimeout(() => { const until = performance.now() + 400; while (performance.now() < until) {} }, 0)`);
  // The reader's own wheel: the box moved by anything else is not the reader drifting.
  await app.page.wheel(-1000000);
  await settling();
  await app.page.waitFor(`${scroller}.scrollTop === 0`);
  await app.page.scrollSettled();
  const before = await app.page.evaluate<number>(`${scroller}.scrollTop`);
  void askAtTheTerminal(id, "give me a rendered answer");
  await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === 7`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<number>(`${scroller}.scrollTop`), before, "the box did not move");
  // The answer is placed in the frame after it is drawn, and the pill with it.
  await app.page.waitFor(`document.querySelector(".newanswerpill").hidden === false`);
  assert.equal(await app.page.evaluate<number>(`${scroller}.scrollTop`), before, "the pill offers the way down instead, and the box stays");
});

/** The strip's bar, which stands over the page. */
const BAR = "#strip .prosopon-topline";

/** The last question asked, its round at the top of the box just below the strip: held there by its send (`anchor.ts`, `ToTurn`). */
const QUESTION_AT_TOP = `Math.abs([...document.querySelectorAll(".prosopon-message")].findLast((r) => r.querySelector(".turnheld[data-who=person]") !== null).getBoundingClientRect().top - document.querySelector("${BAR}").getBoundingClientRect().bottom) <= 1`;

/**
 * A question held at the top stays held when the browser anchors the box, and the reader's own scroll up lets it go.
 * ⚠️ The scene makes the page anchor the box right after the wheel, and hears the wheel's scroll a long time after the
 * wheel, on every run: the order a busy machine makes, and the reader's scroll is still the reader's.
 */
app.scene("content drawn above a held question keeps it held, and the reader's scroll up drifts for good", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  for (const n of [1, 2, 3]) {
    await app.page.type("#compose", `give me a rendered answer ${n}`);
    await app.page.click(".composesend");
    await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === ${n}`, { timeout: 20000 });
  }
  // The third question is held once its send settles, which on a loaded box can be after its answer is drawn.
  await app.page.waitFor(QUESTION_AT_TOP, { timeout: 20000 });
  // Every step's scroll offset, the held question's top under the strip (the anchor) and the content's height, so a
  // failure says which step moved the reader.
  const trace: string[] = [];
  const mark = async (step: string): Promise<void> => {
    const at = await app.page.evaluate<string>(`(() => {
      const box = document.scrollingElement ?? document.documentElement;
      const question = [...document.querySelectorAll(".prosopon-message")].filter((r) => r.querySelector(".turnheld[data-who=person]") !== null)[2].getBoundingClientRect().top;
      const strip = document.querySelector("${BAR}").getBoundingClientRect().bottom;
      const room = document.querySelector(".answerroom");
      return \`scrollTop \${box.scrollTop}, anchor \${Math.round(question - strip)} px under the strip, height \${box.scrollHeight}, room \${room.dataset.room}\`;
    })()`);
    trace.push(`${step}: ${at}`);
  };
  const why = (what: string): string => `${what}\n${trace.join("\n")}`;
  const held = `document.querySelector(".answerroom").hidden === false`;
  await mark("held");
  assert.equal(await app.page.evaluate<boolean>(held), true, why("the question just sent has room beneath it"));
  await app.page.scrollSettled();
  await app.page.evaluate<void>(`void document.querySelector(".transcriptcontent").prepend(Object.assign(document.createElement("div"), { style: "height: 2000px" }))`);
  await app.page.scrollSettled();
  await mark("2000 px drawn above");
  assert.equal(await app.page.evaluate<boolean>(held), true, why("content drawn above keeps the question held"));
  // Two and a half screens up: past a screen above what the box shows, however short the answer under the question.
  const up = Math.round((await app.page.evaluate<number>("innerHeight")) * 2.5);
  // The page is busy for a second after it hears the wheel, so it hears the scroll that follows long after the wheel.
  await app.page.evaluate<void>(`void window.addEventListener("wheel", () => { const until = performance.now() + 1000; while (performance.now() < until) {} }, { once: true, passive: true })`);
  await app.page.wheel(-up);
  await app.page.evaluate<void>(`void document.querySelector(".transcriptcontent").prepend(Object.assign(document.createElement("div"), { style: "height: 50px" }))`);
  // The whole wheel done: the question stands the wheel's distance under the strip, whatever frames it took.
  await app.page.waitFor(`[...document.querySelectorAll(".prosopon-message")].filter((r) => r.querySelector(".turnheld[data-who=person]") !== null)[2].getBoundingClientRect().top - document.querySelector("${BAR}").getBoundingClientRect().bottom >= ${up - 1}`, { timeout: 8000 });
  await app.page.waitFor(`document.querySelector(".answerroom").hidden === true`, { timeout: 8000 });
  // At rest is read from the page: every block of the first `answers` answers drawn.
  const atRest = (answers: number): string =>
    `document.querySelectorAll(".turnanswer .answerblock.rich").length === ${3 * answers}`;
  // The wheel is the compositor's scroll: the position it reached and the page hearing it are both waited for, and the box is read at rest.
  await app.page.waitFor(atRest(3), { timeout: 8000 });
  await app.page.scrollSettled();
  await mark("the reader's wheel, then 50 px drawn above");
  // Not the scroll offset: a bar above that comes or goes moves the offset while the browser's anchoring keeps the view still.
  const shown = `[...document.querySelectorAll(".prosopon-message")].filter((r) => r.querySelector(".turnheld[data-who=person]") !== null)[2].getBoundingClientRect().top`;
  const before = await app.page.evaluate<number>(shown);
  void askAtTheTerminal(id, "give me a rendered answer");
  await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === 4`, { timeout: 20000 });
  await app.page.waitFor(`document.querySelector(".newanswerpill").hidden === false`, { timeout: 8000 });
  await app.page.waitFor(atRest(4), { timeout: 8000 });
  await app.page.scrollSettled();
  await mark("the fourth answer drawn");
  // Within a pixel: the scroll offset is whole pixels, the layout is not.
  const after = await app.page.evaluate<number>(shown);
  assert.ok(Math.abs(after - before) <= 1, why(`the reader stays where they went: ${before} then ${after}`));
});

/**
 * A held question's top stays the top of what the box shows when the strip grows and shrinks, when the node under the
 * strip is replaced, when both happen in the frame that places it, and when a bar above leaves in the frame that draws
 * the question's round again, where the browser's anchor is gone. Each order is forced on every run.
 */
const heldThroughChanges = async (size: readonly [number, number]): Promise<void> => {
  await app.resize(size);
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  for (const n of [1, 2]) {
    await app.page.type("#compose", `give me a rendered answer ${n}`);
    await app.page.click(".composesend");
    await app.page.waitFor(`document.querySelectorAll(".turnanswer .answerblock.rich").length === ${3 * n}`, { timeout: 20000 });
  }
  const taller = `document.querySelector("${BAR}").append(Object.assign(document.createElement("div"), { className: "heldtaller", style: "flex: 0 0 100%; height: 90px" }))`;
  const shorter = `document.querySelector(".heldtaller").remove()`;
  const replaced = (height: number): string =>
    `document.querySelector(".heldneighbour").replaceWith(Object.assign(document.createElement("div"), { className: "heldneighbour", style: "height: ${height}px" }))`;
  // The observer hears the hold in the step that asks the move, so its frame runs after the move's, in the same frame.
  await app.page.evaluate<void>(`void (() => {
    [...document.querySelectorAll(".prosopon-talk .prosopon-said > *")].at(-1).append(Object.assign(document.createElement("div"), { className: "heldneighbour", style: "height: 600px" }));
    new MutationObserver((_, seen) => {
      if (document.querySelector(".answerroom").dataset.room !== "held") return;
      seen.disconnect();
      requestAnimationFrame(() => { ${taller}; ${replaced(900)}; window.heldChanged = true });
    }).observe(document.querySelector(".transcriptcontent"), { subtree: true, attributeFilter: ["data-room"] });
  })()`);
  await app.page.type("#compose", "give me a rendered answer 3");
  await app.page.click(".composesend");
  await app.page.waitFor(`window.heldChanged === true && document.querySelectorAll(".turnanswer").length === 3`, { timeout: 20000 });
  // The top of what the box shows: the strip's edge over the page, or a tile's top where the tile scrolls itself.
  const belowItsPlace = `(() => {
    const round = [...document.querySelectorAll(".prosopon-message")].findLast((r) => r.querySelector(".turnheld[data-who=person]") !== null);
    let box = round.parentElement;
    while (box !== document.body && !["auto", "scroll"].includes(getComputedStyle(box).overflowY)) box = box.parentElement;
    const top = box === document.body ? document.querySelector("${BAR}").getBoundingClientRect().bottom : box.getBoundingClientRect().top;
    return Math.round(round.getBoundingClientRect().top - top);
  })()`;
  const below: [string, number][] = [];
  const after = async (what: string, act: string | null): Promise<void> => {
    if (act !== null) await app.page.evaluate<void>(`void (${act})`);
    await app.page.scrollSettled();
    below.push([what, await app.page.evaluate<number>(belowItsPlace)]);
  };
  await after("the strip taller and the node above replaced in the move's frame", null);
  await after("the strip shorter", shorter);
  await after("the strip taller", taller);
  await after("the strip shorter again", shorter);
  await after("the node above replaced by a shorter one", replaced(200));
  await after("the node above replaced by a taller one", replaced(1500));
  await after("a bar shown above", `document.querySelector(".transcriptcontent").prepend(Object.assign(document.createElement("div"), { className: "heldbar", style: "height: 36px" }))`);
  await after("the bar gone in the frame the question's round is drawn again", `(() => {
    document.querySelector(".heldbar").remove();
    const round = [...document.querySelectorAll(".prosopon-message")].findLast((r) => r.querySelector(".turnheld[data-who=person]") !== null);
    for (const n of [...round.querySelectorAll("*")].reverse()) n.replaceWith(n.cloneNode(true));
  })()`);
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".answerroom").dataset.room`), "held", "the question is still held");
  assert.deepEqual(below.filter(([, px]) => Math.abs(px) > 1), [], `px below its place at ${size.join("×")}`);
};

app.scene("a held question stays under the strip as the strip and the node above it change, on a phone", () => heldThroughChanges(PHONE));
app.scene("a held question stays under the strip as the strip and the node above it change, at a desk", async () => {
  try {
    await heldThroughChanges(DESKTOP);
  } finally {
    await app.resize(PHONE);
  }
});

/** The body is observed only while a place is kept, so its observer gone is the place gone. */
app.scene("a question held and its conversation left by the bar keeps no place and observes nothing", async () => {
  const unwatch = await app.page.beforeEveryDocument(`(() => {
    const Base = window.ResizeObserver;
    const onBody = (window.e2eOnBody = new Set());
    window.ResizeObserver = class extends Base {
      observe(t, o) { if (t === document.body) onBody.add(this); return super.observe(t, o); }
      unobserve(t) { if (t === document.body) onBody.delete(this); return super.unobserve(t); }
      disconnect() { onBody.delete(this); return super.disconnect(); }
    };
  })()`);
  try {
    await app.page.reload();
    const id = await freshConversation(app.page, WRITE_BASE);
    await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
    await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
    for (const n of [1, 2]) {
      await app.page.type("#compose", `give me a rendered answer ${n}`);
      await app.page.click(".composesend");
      await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === ${n}`, { timeout: 20000 });
    }
    await app.page.waitFor(`${QUESTION_AT_TOP} && window.e2eOnBody.size === 1`, { timeout: 20000 });
    await app.page.click(`.tabbar .tab[href="#/"]`);
    // The conversation left stays in the address, after the tilde, so a reload restores it.
    await app.page.waitFor(`location.hash.split("~")[0] === "#/" && document.querySelector(".answerroom") === null`, { timeout: 8000 });
    await app.page.scrollSettled();
    assert.equal(await app.page.evaluate<number>("window.e2eOnBody.size"), 0, "nothing observes the body once the page is left");
  } finally {
    await unwatch();
  }
});

/** A quarter screen up is within a screen of the end without the room, so the next answer brings no pill. */
app.scene("a reader's scroll up from a held question is read against what the box shows, not the room under it", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  for (const n of [1, 2, 3]) {
    await app.page.type("#compose", `give me a rendered answer ${n}`);
    await app.page.click(".composesend");
    await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === ${n}`, { timeout: 20000 });
  }
  await app.page.waitFor(QUESTION_AT_TOP, { timeout: 20000 });
  await app.page.scrollSettled();
  const scroller = `(document.scrollingElement ?? document.documentElement)`;
  // How far the reader is above what the box shows, negative while the room reaches past it.
  const shows = `(${scroller}.scrollHeight - document.querySelector(".answerroom").offsetHeight - innerHeight - ${scroller}.scrollTop)`;
  const wheel = await app.page.evaluate<number>(`Math.round(innerHeight / 4 - ${shows})`);
  await app.page.wheel(-wheel);
  await app.page.waitFor(`document.querySelector(".answerroom").hidden === true`, { timeout: 8000 });
  await app.page.scrollSettled();
  const above = await app.page.evaluate<number>(shows);
  const height = await app.page.evaluate<number>("innerHeight");
  assert.ok(above > 0 && above <= height, `the reader is within a screen of what the box shows (${above} of ${height})`);
  void askAtTheTerminal(id, "give me a rendered answer");
  // The pill is drawn in the same step that reads the window, so it is decided once the answer is on the page.
  await app.page.waitFor(`document.querySelectorAll(".turnanswer").length === 4`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".newanswerpill").hidden`), true, "no pill: the reader is with the newest");
});

app.scene("a heading, a paragraph and a panel render as three blocks, with the source in a details", async () => {
  await converse(app.page, WRITE_BASE, "give me a rendered answer");
  await app.page.waitFor(`document.querySelectorAll(".turnanswer .answerblock.rich").length === 3`, { timeout: 20000 });

  const blocks = await app.page.evaluate<{ tag: string; text: string }[]>(
    `[...document.querySelectorAll(".turnanswer .answerblock")].map((b) => ({
       tag: b.firstElementChild?.tagName ?? "", text: b.textContent ?? "" }))`,
  );
  assert.deepEqual(
    blocks.map((b) => b.tag),
    ["H2", "P", "BLOCKQUOTE"],
    "typst's own elements, one block each",
  );
  assert.match(blocks[0]?.text ?? "", /A rendered answer/);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".turnanswer strong").length`),
    1,
    "*typst* is typst's <strong>, not asterisks",
  );

  await unfolded(app.page, ".turnheld[data-who=model] .turnmore > .prosopon-fold");
  const fold = `document.querySelector(".turnsource .prosopon-fold")`;
  assert.equal(await app.page.evaluate<string>(`${fold}.getAttribute("aria-expanded")`), "false", "closed by default — the blocks are the reading, the text is for copy");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".turnsource .turntext") === null`), true, "a shut fold draws no body");
  await app.page.click(".turnsource .prosopon-fold");
  await app.page.waitFor(`document.querySelector(".turnsource .turntext") !== null`, { timeout: 4000 });
  assert.match(await app.page.evaluate<string>(`document.querySelector(".turnsource .turntext").textContent ?? ""`), /#panel/);
});

app.scene("a second message lands without rebuilding the first round's answer", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });

  await app.page.type("#compose", "give me a rendered answer");
  await app.page.click(".composesend");
  await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });

  await app.page.evaluate<void>(`document.querySelector(".turnanswer").__e2eFirstRoundAnswer = true`);

  await app.page.type("#compose", "what about that todo");
  await app.page.click(".composesend");
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnheld[data-who=model]")].some((t) => t.textContent.includes("still open"))`,
    { timeout: 20000 },
  );

  const still = await app.page.evaluate<{ count: number; marked: boolean }>(
    `(() => {
       const answers = document.querySelectorAll(".turnanswer");
       return { count: answers.length, marked: answers[0]?.__e2eFirstRoundAnswer === true };
     })()`,
  );
  assert.equal(still.count, 2, "two rounds, two answers");
  assert.equal(still.marked, true, "the FIRST is the SAME node — a redraw would have lost the marker");
});

app.scene("the next question typed before a send settles stays in the box, and both are sent", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  const box = `document.querySelector("#compose").value`;
  const release = await app.page.holdRequests(["/api/stores/lines/objects"]);
  await app.page.type("#compose", "give me a rendered answer");
  await app.page.click(".composesend");
  await app.page.waitFor(`${box} === ""`, { timeout: 4000 });
  await app.page.type("#compose", "what about that todo");
  await release();
  await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(box), "what about that todo", "the first send settled and left the next question");
  await app.page.click(".composesend");
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnheld[data-who=model]")].some((t) => t.textContent.includes("still open"))`,
    { timeout: 20000 },
  );
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll(".turnheld[data-who=person] .turntext")].map((t) => t.textContent ?? "")`),
    ["give me a rendered answer", "what about that todo"],
    "both were sent, in the order typed",
  );
});

app.scene("the secretary opens beside the todo list at a laptop's width and shows the whole conversation", async () => {
  await app.resize(DESKTOP);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null`, { timeout: 15000 });
  await app.page.click(DOOR);
  const at = "#view > .prosopon-tile .panelbody";
  // The header is drawn from the source's first window, so this waits for text.
  await app.page.waitFor(`(document.querySelector("${at} .frameheader")?.textContent ?? "") !== ""`, { timeout: 15000 });
  const header = await app.page.evaluate<string>(`document.querySelector("${at} .frameheader").textContent`);
  assert.equal(/About /.test(header), false, "nothing is selected, so the secretary is the whole conversation");
  assert.match(header, /Whole conversation/);
  await app.page.waitFor(`document.querySelector("${at} .prosopon-talk") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<number>(`document.scrollingElement.scrollTop`), 0, "showing the secretary must not scroll the todo list");
  await app.page.waitFor(`document.querySelector("${at} #compose") !== null`, { timeout: 15000 });
  const composeRect = await app.page.evaluate<{ top: number; bottom: number }>(
    `(() => { const r = document.querySelector("${at} #compose").getBoundingClientRect(); return { top: r.top, bottom: r.bottom }; })()`,
  );
  assert.ok(composeRect.top >= 0 && composeRect.bottom <= DESKTOP[1], "the secretary's composer is inside the viewport");

  // A bare Enter sends where there is a keyboard.
  await sendsFrom(at, "said beside the list by Send", "button");
  await sendsFrom(at, "said beside the list by Enter", "Enter");

  // Under a phone's chrome the bar's Secretary is the door, so a page of many things has no secretary beside it.
  await app.resize(PHONE);
  await app.page.waitFor(`document.querySelector("#view .panelbody") === null && document.querySelector("${DOOR}") === null`, { timeout: 8000 });
  await app.resize(DESKTOP);
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .panelbody #compose") !== null`, { timeout: 8000 });
  // Hidden again by its own control, for the scenes after this one.
  await app.page.waitFor(`document.querySelector("#view > .prosopon-tile .hidesecretary") !== null`);
  await app.page.click("#view > .prosopon-tile .hidesecretary");
  await app.page.waitFor(`document.querySelector("${DOOR}") !== null && document.querySelector("#view .panelbody") === null`);
});

/** The conversation page is the document's scroll box, and a sent question is held at its top with a window's room beneath it. */
app.scene("a writer sends from the conversation page at desktop and phone width, and the composer stays on screen", async () => {
  for (const size of [DESKTOP, PHONE]) {
    await app.resize(size);
    const id = await freshConversation(app.page, WRITE_BASE);
    await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
    await app.page.waitFor(`document.querySelector("#view #compose") !== null`, { timeout: 8000 });
    assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("#view .panelbody").length`), 0, "no second secretary beside its own page");
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector("${DOOR}") === null`), true, "and no door to one");
    await sendsFrom("#view", `said on the page by Send at ${size[0]}`, "button");
    // A bare Enter is a new line on a phone; the chord sends at every width.
    await sendsFrom("#view", `said on the page by Enter at ${size[0]}`, size === PHONE ? "Ctrl+Enter" : "Enter");
  }
});

async function sendsFrom(scope: string, said: string, by: "button" | "Enter" | "Ctrl+Enter"): Promise<void> {
  await app.page.type(`${scope} #compose`, said);
  if (by === "button") await app.page.click(`${scope} .composesend`);
  else await app.page.press("Enter", { ctrl: by === "Ctrl+Enter" });
  await app.page.waitFor(
    `[...document.querySelectorAll(${JSON.stringify(`${scope} .turnheld[data-who=person] .turntext`)})].some((t) => t.textContent.includes(${JSON.stringify(said)}))`,
    { timeout: 15000 },
  );
  // The box empties when the seal's answer reaches the page, a step after the turn is drawn from the move the seal published.
  await app.page.waitFor(`document.querySelector(${JSON.stringify(`${scope} #compose`)}).value === ""`, { timeout: 15000 });
  const send = await app.page.evaluate<{ inside: boolean; hit: boolean }>(`(() => {
    const n = document.querySelector(${JSON.stringify(`${scope} .composesend`)});
    const r = n.getBoundingClientRect();
    const at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return { inside: r.top >= 0 && r.bottom <= innerHeight, hit: at !== null && n.contains(at) };
  })()`);
  assert.deepEqual(send, { inside: true, hit: true }, `${said}: Send is on screen and nothing covers it`);
}

/** Pictures for the eye, where the gallery files its own. */
const photographed = (name: string): Promise<void> => app.page.screenshot(join(PICTURES, `${name}.png`));

const CURRENT_QUESTION = ".prosopon-talk .turnheld[data-who=person]:not(.earlierattempt *)";

/** A picture with the first element at `selector` in the middle of the screen. */
async function pictured(selector: string, name: string): Promise<void> {
  await app.page.evaluate(`document.querySelector("${selector}").scrollIntoView({ block: "center" })`);
  await photographed(name);
}

/**
 * Erases the turn at `turn` by its two presses and waits until the box has said so. Pictures: the question, its
 * buttons, the page as the second press leaves it, and the empty turn.
 */
async function erased(turn: string, name: string): Promise<void> {
  await unfolded(app.page, `${turn} .turnmore > .prosopon-fold`);
  await app.page.click(`${turn} .turnerase .act-erase`);
  await app.page.waitFor(`document.querySelector("${turn} .turnerase .act-erase.confirming") !== null`, { timeout: 5000 });
  await photographed(`${name}-asked`);
  await pictured(`${turn} .turnerase .act-keep`, `${name}-buttons`);
  await app.page.click(`${turn} .turnerase .act-erase.confirming`);
  await app.page.waitFor(`document.querySelector("${turn}.gone .turngone") !== null`, { timeout: 20000 });
  await photographed(`${name}-pressed`);
  await pictured(`${turn}.gone`, `${name}-gone`);
}

app.scene("a photo sent in the chat stays through an edit of its question, and goes with the last turn erased", async () => {
  await app.resize(PHONE);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  const conversation = await app.page.evaluate<string>(opened("A photo"));
  await app.page.evaluate(`location.hash = "#/secretary/${conversation}"`);
  await app.page.waitFor(`document.querySelector(".compose input[type=file]") !== null`, { timeout: 8000 });
  // Picked as a person picks it, so the tab seals the turn with the file as the upload answered it.
  await app.page.evaluate(`(async () => {
    const canvas = document.createElement("canvas");
    canvas.width = 8;
    canvas.height = 8;
    const context = canvas.getContext("2d");
    context.fillStyle = "red";
    context.fillRect(0, 0, 8, 8);
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/jpeg"));
    const picked = new DataTransfer();
    picked.items.add(new File([blob], "photo.jpg", { type: "image/jpeg" }));
    const input = document.querySelector(".compose input[type=file]");
    input.files = picked.files;
    input.dispatchEvent(new Event("change"));
  })()`);
  await app.page.waitFor(`document.querySelector(".compose .turnphoto") !== null`, { timeout: 8000 });
  await app.page.type("#compose", "what is in this photo");
  await app.page.click(".composesend");
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnphoto")].some((img) => img.complete && img.naturalWidth === 8)`,
    { timeout: 20000 },
  );

  await app.page.waitFor(shown(".againbutton"), { timeout: 20000 });
  await app.page.clickText(".againbutton", "Edit question");
  await app.page.waitFor(`document.querySelector("#compose").value === "what is in this photo"`, { timeout: 5000 });
  await app.page.evaluate(`(() => {
    const box = document.querySelector("#compose");
    box.value = "";
    box.dispatchEvent(new Event("input"));
    return true;
  })()`);
  await app.page.type("#compose", "what colour is this photo");
  await app.page.click(".composesend");
  await app.page.waitFor(
    `[...document.querySelectorAll(".prosopon-talk .turnheld[data-who=person]")].some((t) => t.closest(".earlierattempt") === null && t.textContent.includes("what colour is this photo") && t.querySelector(".turnphoto") !== null)`,
    { timeout: 20000 },
  );

  // The box's address, once the turn is drawn from what the box holds.
  await app.page.waitFor(`document.querySelector("${CURRENT_QUESTION} .turnphoto").src.includes("/api/secretary/attachments/")`, { timeout: 20000 });
  const photo = await app.page.evaluate<string>(`document.querySelector("${CURRENT_QUESTION} .turnphoto").src`);
  const answered = `fetch(${JSON.stringify(photo)}).then((r) => r.status)`;
  await app.page.waitFor(shown(".againbutton"), { timeout: 20000 });
  await photographed("chat-photo-sent");
  await erased(CURRENT_QUESTION, "chat-photo-current");
  assert.equal(await app.page.evaluate<number>(answered), 200, "the earlier attempt still holds the photo");
  await unfolded(app.page, ".earlierattempt .prosopon-fold");
  await erased(".earlierattempt .turnheld[data-who=person]", "chat-photo-earlier");
  await app.page.waitFor(`${answered}.then((status) => status === 404)`, { timeout: 20000 });
});

/** Page script that hands the composer's input a one-page PDF saying `text`, as a picker would. */
const picking = (name: string, text: string): string => `(() => {
  const content = "BT /F1 24 Tf 20 100 Td (${text}) Tj ET";
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 4 0 R >> >> /MediaBox [0 0 200 200] /Contents 5 0 R >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    "<< /Length " + content.length + " >>\\nstream\\n" + content + "\\nendstream",
  ];
  let pdf = "%PDF-1.4\\n";
  const offsets = objects.map((object, i) => {
    const at = pdf.length;
    pdf += (i + 1) + " 0 obj\\n" + object + "\\nendobj\\n";
    return at;
  });
  const xref = pdf.length;
  pdf += "xref\\n0 " + (objects.length + 1) + "\\n0000000000 65535 f \\n";
  for (const at of offsets) pdf += String(at).padStart(10, "0") + " 00000 n \\n";
  pdf += "trailer\\n<< /Size " + (objects.length + 1) + " /Root 1 0 R >>\\nstartxref\\n" + xref + "\\n%%EOF";
  const picked = new DataTransfer();
  picked.items.add(new File([pdf], "${name}", { type: "application/pdf" }));
  const input = document.querySelector(".compose input[type=file]");
  input.files = picked.files;
  input.dispatchEvent(new Event("change"));
})()`;

app.scene("a PDF picked in the composer is sent and named on its turn", async () => {
  await app.page.navigate(`${WRITE_BASE}/#/`);
  const conversation = await app.page.evaluate<string>(`(async () => {
    const opened = { id: await ${opened("A PDF")} };
    return opened.id;
  })()`);
  // A full load, so a sheet an earlier scene left open is not over the page.
  await app.page.navigate(`${WRITE_BASE}/?fresh=${conversation}#/secretary/${conversation}`);
  await app.page.waitFor(`document.querySelector(".compose input[type=file]") !== null`, { timeout: 20000 });
  await app.page.evaluate(picking("lease.pdf", "Lease for unit 4"));
  await app.page.waitFor(`document.querySelector(".composethumb .filechip") !== null`, { timeout: 20000 });
  await photographed("chat-pdf-picked");
  await app.page.evaluate(`document.querySelector(".composesend").click()`);
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnphotos .filename")].some((name) => name.textContent === "lease.pdf")`,
    { timeout: 20000 },
  );
  await photographed("chat-pdf-sent");
});

/** A PDF naming an SSN is kept private only on the owner's say, and its sent turn has no link, since the box has nothing to show. */
app.scene("a PDF naming an SSN waits for the owner, then goes to the Drive", async () => {
  await app.resize(PHONE);
  await app.page.colorScheme("light");
  await app.page.navigate(`${WRITE_BASE}/#/`);
  const conversation = await app.page.evaluate<string>(`(async () => {
    const opened = { id: await ${opened("Taxes")} };
    return opened.id;
  })()`);
  await app.page.navigate(`${WRITE_BASE}/?fresh=${conversation}#/secretary/${conversation}`);
  await app.page.waitFor(`document.querySelector(".compose input[type=file]") !== null`, { timeout: 20000 });
  await app.page.evaluate(picking("w2.pdf", "SSN 123-45-6789 wages 70000"));
  await app.page.waitFor(`document.querySelector(".composeheld") !== null`, { timeout: 20000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".composeheld").textContent`),
    /w2\.pdf: its text names an identity number.*\/my-files\/Suzatary\/Private/,
  );
  await photographed("phone-light-chat-private-asked");
  await app.page.evaluate(`document.querySelector(".composeheldacts .prosopon-tap").click()`);
  await app.page.waitFor(
    `document.querySelector(".composeheld") === null && document.querySelector(".composethumb .filechip") !== null`,
    { timeout: 20000 },
  );
  await photographed("phone-light-chat-private-kept");
  await app.page.evaluate(`document.querySelector(".composesend").click()`);
  await app.page.waitFor(
    `[...document.querySelectorAll(".turnphotos .filechip")].some((chip) => chip.title.startsWith("Kept private in your Drive at /my-files/Suzatary/Private/"))`,
    { timeout: 20000 },
  );
  await photographed("phone-light-chat-private-sent");
});

app.scene("the strip says a new request asks for you, and Open lands on its row", async () => {
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(`document.querySelector("${ROWS}, .nothingnow") !== null`, { timeout: 15000 });
  const deposit = await app.page.evaluate<string>(opened("The deposit page"));
  void askAtTheTerminal(deposit, "look up the deposit page").catch(() => undefined);
  await app.page.waitFor(newsSays("asks for you"), { timeout: 30000 });
  await rowAct(app.page, "gov.uk", "Open");
  await app.page.waitFor(`location.hash.startsWith("#/inbox?open=")`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector(".opened") !== null`, { timeout: 15000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".opened").textContent`),
    /https:\/\/www\.gov\.uk\/tenancy-deposit-protection/,
    "the opened row is the request, with its exact URL",
  );
  const conversation = await app.page.evaluate<string>(`document.querySelector(".opened").getAttribute("data-conversation")`);
  await app.page.click(".opened .act-always");
  await app.page.click(".opened .act-always.confirming");
  // The card leaves the list at the tap; the box's own record says what it did.
  await app.page.waitFor(`document.querySelector(".inboxpage .opened") === null`, { timeout: 15000 });
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${conversation}`);
  await app.page.waitFor(`document.querySelector(".proposal.proposal-looked") !== null`, { timeout: 30000 });
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".proposal-looked .proposaloutcome").textContent`),
    "Opened https://www.gov.uk/tenancy-deposit-protection",
    "a look that failed has the same class, so the words tell them apart",
  );
});

/** How many tags of `topic` the box holds: one for each round tagged with it. */
const tagged = (topic: string): string =>
  `fetch("/api/stores/topics/objects").then((r) => r.json()).then((b) => b.objects.filter((o) => o.literal.includes("'${topic}'")).length)`;

/**
 * The filter is the address, so Back moves it, and a topic added by tap is checked by the type before it is written.
 * The rounds holding garden are counted from the box, since the scenes below add rounds and tags of garden.
 */
app.scene("two topics chosen show the rounds holding both, and a topic added by tap lands on the round", async () => {
  await app.resize(PHONE);
  await app.trust();
  await topicRounds(app.page);
  const gardens = await app.page.evaluate<number>(tagged("garden"));
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
  const chip = (topic: string): string => `.topicbar .topicchip[data-topic="${topic}"] .prosopon-toggle`;
  const shown = `[...document.querySelectorAll(".streamrounds .streamround")].map((r) => [...r.querySelectorAll(".roundtopic")].map((c) => c.textContent).join(" "))`;
  await app.page.waitFor(`document.querySelector('${chip("invoices")}') !== null`, { timeout: 15000 });

  await app.page.click(chip("garden"));
  await app.page.waitFor(`location.hash === "#/secretary?topics=garden"`, { timeout: 8000 });
  await app.page.waitFor(`${shown}.length === ${gardens}`, { timeout: 8000 });
  await app.page.click(chip("invoices"));
  await app.page.waitFor(`location.hash === "#/secretary?topics=garden%2Cinvoices"`, { timeout: 8000 });
  await app.page.waitFor(`${shown}.length === 1`, { timeout: 8000 });
  assert.deepEqual(await app.page.evaluate<string[]>(shown), ["garden invoices"], "only the round holding both");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".topicbar .topicchip.on").length`), 2);

  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`location.hash === "#/secretary?topics=garden" && ${shown}.length === ${gardens}`, { timeout: 8000 });
  await app.page.evaluate(`history.forward()`);
  await app.page.waitFor(`${shown}.length === 1`, { timeout: 8000 });

  await app.page.click(".streamround .roundtopicadd");
  await app.page.waitFor(`document.activeElement?.matches("[data-layer=topic] .prosopon-field-input") === true`, { timeout: 8000 });
  await app.page.type("[data-layer=topic] .prosopon-field-input", "Trip");
  await app.page.waitFor(`document.querySelector("[data-layer=topic] .prosopon-button.prosopon-main .prosopon-why")?.textContent.includes("lowercase") === true`, { timeout: 8000 });
  assert.equal(await app.page.evaluate<string | null>(`document.querySelector("[data-layer=topic] .prosopon-button.prosopon-main").getAttribute("aria-disabled")`), "true", "nothing the type refuses is written");
  await app.page.evaluate(`(() => { const f = document.querySelector("[data-layer=topic] .prosopon-field-input"); f.value = "trip"; f.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await app.page.waitFor(`document.querySelector("[data-layer=topic] .prosopon-button.prosopon-main:not([aria-disabled])") !== null`, { timeout: 8000 });
  await app.page.click("[data-layer=topic] .prosopon-button.prosopon-main");
  await app.page.waitFor(`document.querySelector("[data-layer=topic]") === null && ${shown}.join("|") === "garden invoices trip"`, { timeout: 15000 });
  await app.page.waitFor(
    `fetch("/api/stores/topics/objects").then((r) => r.json()).then((b) => b.objects.filter((o) => o.literal.includes("'trip'")).length === 2)`,
    { timeout: 15000 },
  );
});

/** Only the rule's own refusal, in a receipt, is final: a topic whose post the box answers 403 stays on its round unsent. It writes on the round holding trip alone. */
app.scene("a topic post the box will not take is said in words, stays, and lands once the box takes posts", async () => {
  await app.resize(PHONE);
  await app.trust();
  await topicRounds(app.page);
  await app.page.navigate(`${WRITE_BASE}/#/secretary?topics=trip`);
  const alone = `[...document.querySelectorAll(".streamrounds .streamround")].find((r) => [...r.querySelectorAll(".roundtopic")].map((c) => c.textContent).join(" ") === "trip")`;
  await app.page.waitFor(`${alone} !== undefined`, { timeout: 15000 });
  const before = await app.page.evaluate<number>(tagged("garden"));
  await app.page.refuseRequests(["/api/stores/topics/objects"], "this device is not trusted to write topics");
  await app.page.evaluate(`${alone}.querySelector(".roundtopicadd").click()`);
  await app.page.waitFor(`document.querySelector("[data-layer=topic] .topicoffers") !== null`, { timeout: 8000 });
  await app.page.evaluate(`[...document.querySelectorAll("[data-layer=topic] .topicoffers .chipbtn")].find((b) => b.textContent === "garden").click()`);
  await app.page.waitFor(`document.querySelector("[data-layer=topic]") === null`, { timeout: 8000 });
  await app.page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent.includes("The box did not take a post of this tab's writes yet: this device is not trusted to write topics") === true`, { timeout: 15000 });
  assert.match(await app.page.evaluate<string>(`[...document.querySelectorAll(".streamrounds .streamround")].map((r) => [...r.querySelectorAll(".roundtopic")].map((c) => c.textContent).join(" ")).join("|")`), /garden trip|trip garden/, "the topic stays on its round");
  await app.page.resumeRequests();
  // A load hands over what it holds unsent.
  await app.page.reload();
  await app.page.waitFor(`${tagged("garden")}.then((n) => n === ${before} + 1)`, { timeout: 15000 });
});

app.scene("search finds what was said and a hit opens its conversation", async () => {
  await app.resize(PHONE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
  await app.page.waitFor(`document.querySelector(".secretarystream #compose") !== null`, { timeout: 15000 });
  await app.page.type(".secretarystream #compose", "when is the zephyr filing due");
  await app.page.click(".secretarystream .composesend");
  await app.page.waitFor(
    `[...document.querySelectorAll(".streamround")].some((r) => r.querySelector(".streamasked")?.textContent.includes("when is the zephyr filing due") && (r.querySelector(".answerblock, .turntext:not(.streamasked)")?.textContent ?? "").includes("Nothing has changed since the last briefing."))`,
    { timeout: 30000 },
  );
  await app.page.waitFor(`document.querySelector("#chatsearch") !== null`, { timeout: 15000 });
  await app.page.type("#chatsearch", "zephyr");
  await app.page.waitFor(`document.querySelector(".chathit") !== null`, { timeout: 15000 });
  const excerpt = await app.page.evaluate<string>(`document.querySelector(".chathit .chatlast").textContent`);
  assert.equal(excerpt, "You: when is the zephyr filing due");
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".streamround").length`),
    0,
    "a search replaces the stream while it is on",
  );
  await app.page.click(".chathit");
  await app.page.waitFor(`/^#\\/secretary\\/default\\?at=\\d+$/.test(location.hash)`, { timeout: 15000 });
  await app.page.waitFor(
    `[...document.querySelectorAll(".turntext")].some((t) => t.textContent.includes("when is the zephyr filing due"))`,
    { timeout: 15000 },
  );
});

/** The composer stands in view where the stream opens, on a phone and at a desk. Its round joins the topics'. */
app.scene("a question typed at the stream's foot is answered in the stream, under the topic chosen", async () => {
  await app.trust();
  await topicRounds(app.page);
  const inView = `(() => { const r = document.querySelector(".secretarystream #compose")?.getBoundingClientRect(); return r !== undefined && r.top >= 0 && r.bottom <= innerHeight })()`;
  for (const size of [DESKTOP, PHONE]) {
    await app.resize(size);
    await app.page.navigate(`${WRITE_BASE}/#/secretary?topics=garden`);
    await app.page.waitFor(`document.querySelector(".secretarystream #compose") !== null && document.querySelector(".streamround") !== null`, { timeout: 15000 });
    await app.page.waitFor(inView, { timeout: 8000 });
  }
  const mine = `[...document.querySelectorAll(".streamrounds .streamround")].find((r) => r.querySelector(".streamasked")?.textContent.includes("what is in the garden composer"))`;
  await app.page.type(".secretarystream #compose", "what is in the garden composer");
  await app.page.click(".secretarystream .composesend");
  await app.page.waitFor(`${mine}?.querySelector(".roundtopic")?.textContent === "garden"`, { timeout: 20000 });
  await app.page.waitFor(`${mine}?.querySelector(".answerblock, .turntext:not(.streamasked)")?.textContent.includes("Nothing has changed since the last briefing.") === true`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".secretarystream #compose").value`), "", "kept, the box empties");
  assert.ok(await app.page.evaluate<boolean>(inView), "the page is still at its end, the composer in view");
  await photographed("stream-composer-phone");
});

app.scene("at a desk the conversations stand beside the conversation, and on a phone the way back is the list", async () => {
  await app.resize(DESKTOP);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/default`);
  await app.page.waitFor(`document.querySelector("#view.prosopon-tiled > .prosopon-tile .conversations .chatrow.current") !== null`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".conversations .chatrow.current .chattitle").textContent`),
    "Secretary",
  );
  assert.equal(await app.page.evaluate<string>(`location.hash`), "#/secretary/default", "the address is the hash a person has");
  await photographed("conversations-desk-beside");
  await app.resize(PHONE);
  await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent === "Secretary" && document.querySelector("${BACK}")?.textContent.includes("Conversations") === true`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("view").classList.contains("prosopon-tiled")`), false, "one page on a phone");
  await photographed("conversations-phone-over");
  await app.page.click(BACK);
  await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent === "Conversations" && document.querySelector(".conversations .chatrow") !== null`, { timeout: 15000 });
  await photographed("conversations-phone-list");
});

app.scene("a remembered fact shows as a receipt and on the memory page, and Forget erases it", async () => {
  const fact = `${owner.name} takes calls after ten in the morning`;
  await app.resize(PHONE);
  await converse(app.page, WRITE_BASE, "remember that I take calls after ten");
  await app.page.waitFor(`document.querySelector(".receipt .receipttext")?.textContent === "${fact}"`, { timeout: 20000 });
  assert.equal(
    await app.page.evaluate<boolean>(`document.querySelector(".receipt").closest(".roundfold") === null`),
    true,
    "the receipt is never folded into the trace",
  );
  const round = await app.page.evaluate<string>("location.hash");
  await app.page.click(".receipt a");
  await app.page.waitFor(`location.hash === "#/secretary/memory"`, { timeout: 15000 });
  await app.page.waitFor(
    `document.querySelector('.memorygroup[data-kind="preference"] .memoryfacttext')?.textContent === "${fact}"`,
    { timeout: 15000 },
  );
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".memoryfact .memorysaid").getAttribute("href")`),
    /^#\/secretary\/[0-9a-f-]+\?at=\d+$/,
    "the fact links to the round that said it",
  );
  // The ask is sealed in the tab and the page says so until the box's answer is read: a watcher sees every draw of it.
  await app.page.evaluate(
    `window.__forgetting = false; new MutationObserver(() => { if (document.querySelector(".memorydoing")?.textContent.includes("Forgetting")) window.__forgetting = true }).observe(document.body, { childList: true, subtree: true, characterData: true })`,
  );
  await app.page.click(".memoryfact .act.forget");
  await app.page.waitFor(`document.querySelector(".memoryfact") === null`, { timeout: 30000 });
  assert.equal(await app.page.evaluate<boolean>(`window.__forgetting`), true, "the fact said it was being forgotten until the box answered");
  assert.equal(
    await app.page.evaluate<boolean>(
      `fetch("/api/secretary/memory").then((r) => r.text()).then((t) => t.includes("calls after ten"))`,
    ),
    false,
    "the box no longer lists the fact",
  );
  await app.page.navigate(`${WRITE_BASE}/${round}`);
  await app.page.waitFor(`document.querySelector(".receipt")?.dataset.state === "forgotten"`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<boolean>(
      `document.querySelector(".receipt .receipttext") === null && !document.querySelector(".receipt").textContent.includes("calls after ten")`,
    ),
    true,
    "the receipt says the fact was remembered and forgotten, never its words",
  );
});

/** Whether the first match is drawn at all: a hidden place hides its buttons. */
const shown = (selector: string): string =>
  `(document.querySelector(${JSON.stringify(selector)})?.offsetParent ?? null) !== null`;

/** The words of the turns of `who`: a model's turn is its blocks, and its source is a fold that draws nothing while shut. */
const said = (who: string, within = ".prosopon-talk"): string =>
  `[...document.querySelectorAll(${JSON.stringify(`${within} .turnheld[data-who=${who}]`)})].map((t) => t.textContent).join("\\n")`;

app.scene("the thinking count runs from the question, not from the page's first draw", async () => {
  await app.resize(PHONE);
  const id = await converse(app.page, WRITE_BASE, "take your time");
  await app.page.waitFor(shown(".answerstate .elapsed"), { timeout: 15000 });
  await new Promise((done) => setTimeout(done, 3000));
  await app.page.evaluate(`location.hash = "#/inbox"`);
  await app.page.waitFor(`document.querySelector(".answerplace") === null`, { timeout: 8000 });
  await app.page.evaluate(`location.hash = "#/secretary/${id}"`);
  await app.page.waitFor(shown(".answerstate .elapsed"), { timeout: 15000 });
  const seconds = await app.page.evaluate<number>(`Number(/(\\d+) s$/.exec(document.querySelector(".answerstate .elapsed").textContent)?.[1])`);
  assert.ok(seconds >= 3, `the count read ${seconds} s after a 3 s wait and a return`);
  await app.page.click(".stopanswer");
  await app.page.waitFor(`${said("act")}.includes("stopped the answer")`, { timeout: 20000 });
});

app.scene("Stop ends the running answer, and its reply never lands", async () => {
  await app.resize(PHONE);
  await converse(app.page, WRITE_BASE, "take your time");
  await app.page.waitFor(shown(".stopanswer"), { timeout: 15000 });
  await app.page.click(".stopanswer");
  await app.page.waitFor(`${said("act")}.includes("You stopped the answer")`, { timeout: 20000 });
  await app.page.waitFor(`!${shown(".stopanswer")}`, { timeout: 15000 });
  await app.page.waitFor(shown(".againbutton"), { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<boolean>(`${said("model")}.includes("stopped before it landed")`),
    false,
    "the stopped round's reply was dropped, never appended",
  );
  assert.equal(
    await app.page.evaluate<number>(
      `[...document.querySelectorAll(".prosopon-talk .turnheld[data-who=model] .turntext")].filter((t) => (t.textContent ?? "").trim() === "").length`,
    ),
    0,
    "the act closes the question: no empty answer is drawn after it",
  );
});

app.scene("Regenerate answers again beside an earlier attempt, and ↑ edits the question", async () => {
  await converse(app.page, WRITE_BASE, "ask me again");
  await app.page.waitFor(shown(".againbutton"), { timeout: 20000 });
  await app.page.clickText(".againbutton", "Regenerate");
  await app.page.waitFor(`document.querySelector(".earlierattempt") !== null`, { timeout: 20000 });
  await unfolded(app.page, ".earlierattempt .prosopon-fold");
  await app.page.waitFor(shown(".againbutton"), { timeout: 20000 });
  assert.match(
    await app.page.evaluate<string>(said("model", ".earlierattempt")),
    /Nothing has changed/,
    "the first answer is kept, set aside",
  );
  // The regenerated answer is drawn after the earlier attempt is set aside, so the count is waited for.
  const current = `[...document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]")].filter((t) => t.closest(".earlierattempt") === null && t.textContent.trim() !== "").length`;
  await app.page.waitFor(`${current} === 1`, { timeout: 20000 }).catch(() => undefined);
  assert.equal(await app.page.evaluate<number>(current), 1, "one current answer, the regenerated one");

  await app.page.click("#compose");
  await app.page.press("ArrowUp");
  await app.page.waitFor(`document.querySelector("#compose").value === "ask me again"`, { timeout: 5000 });
  assert.ok(await app.page.evaluate<boolean>(shown(".composeediting")), "the composer says it is editing");
  await app.page.evaluate(`(() => {
    const box = document.querySelector("#compose");
    box.value = "";
    box.dispatchEvent(new Event("input"));
    return true;
  })()`);
  await app.page.type("#compose", "ask me once more");
  await app.page.click(".composesend");
  await app.page.waitFor(`${said("person", ".earlierattempt")}.includes("ask me again")`, { timeout: 20000 });
  await app.page.waitFor(shown(".againbutton"), { timeout: 20000 });
  assert.equal(
    await app.page.evaluate<number>(
      `[...document.querySelectorAll(".prosopon-talk .turnheld[data-who=person]")].filter((t) => t.closest(".earlierattempt") === null && t.textContent.includes("ask me once more")).length`,
    ),
    1,
    "the reworded question is the current one",
  );
  assert.equal(await app.page.evaluate<boolean>(shown(".composeediting")), false, "and the composer is asking again");
});

app.scene("a round the box asked reads as its title and answer, its prompt a tap away, at 390 px", async () => {
  await app.resize(PHONE);
  await app.open(PROPOSED_BASE);
  await app.page.evaluate(`location.hash = "#/secretary"`);
  const boxRounds = `[...document.querySelectorAll(".streamround")].filter((r) => r.querySelector(".streamtitle") !== null)`;
  await app.page.waitFor(`${boxRounds}.length === 3`, { timeout: 15000 });
  // Read off the DOM: a round off the screen is not laid out (`content-visibility: auto`) and has no `innerText` yet.
  const shown = `((r) => r.textContent)`;
  const drawn = await app.page.evaluate<{ title: string; lines: number; asked: boolean; text: string }[]>(`${boxRounds}.map((r) => {
    const head = r.querySelector(".streamtitle");
    return {
      title: head.querySelector("a").textContent,
      lines: Math.round(head.getBoundingClientRect().height / parseFloat(getComputedStyle(head).lineHeight)),
      asked: r.querySelector(".streamasked") !== null,
      text: ${shown}(r),
    };
  })`);
  assert.deepEqual(drawn.map((r) => r.title).sort(), ["Review of triage's batches", "Sweep of later mail", "The day's brief"]);
  for (const r of drawn) {
    assert.equal(r.lines, 1, `${r.title}: its title is one line`);
    assert.equal(r.asked, false, `${r.title}: no question is drawn in the title's place`);
    assert.ok(!r.text.includes("\\n") && !r.text.includes('{"'), `${r.title}: no JSON on the screen, got ${JSON.stringify(r.text)}`);
  }
  const answers: Record<string, string> = { "Sweep of later mail": "proposed nothing", "Review of triage's batches": "yours to say", "The day's brief": "nothing waits on you" };
  for (const r of drawn) assert.ok(r.text.includes(answers[r.title] ?? "?"), `${r.title}: its answer stands under it, got ${JSON.stringify(r.text)}`);

  const sweep = `${boxRounds}.find((r) => r.querySelector(".streamtitle a").textContent === "Sweep of later mail")`;
  await app.page.evaluate(`${sweep}.scrollIntoView()`);
  await app.page.click(`.streamround:has(.streamtitle a[href*="-sweep"]) .streamprompt .prosopon-fold`);
  await app.page.waitFor(`${sweep}.querySelector(".streamprompt .prosopon-fold").getAttribute("aria-expanded") === "true" && ${shown}(${sweep}).includes("candidate mail:3f2a")`, { timeout: 8000 });
});

const bubbles = (said: string): string =>
  `[...document.querySelectorAll(".turnheld[data-who=person] .turntext")].filter((t) => t.textContent === ${JSON.stringify(said)}).length`;

app.scene("a question sent in one tab is one bubble in both tabs, through its answer", async () => {
  const said = "give me a rendered answer";
  const id = await freshConversation(app.page, WRITE_BASE);
  const other = await app.tab();
  try {
    await other.navigate(`${WRITE_BASE}/#/secretary/${id}`);
    await other.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
    await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
    await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
    await app.page.type("#compose", said);
    await app.page.click(".composesend");
    await app.page.waitFor(`${bubbles(said)} === 1`, { timeout: 4000 });
    await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
    await other.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
    assert.equal(await app.page.evaluate<number>(bubbles(said)), 1, "the sending tab draws it once");
    assert.equal(await other.evaluate<number>(bubbles(said)), 1, "the other tab draws it once");
  } finally {
    await other.close();
  }
});

/** The line is the device's once sealed, so another tab draws it from the device's row before any post reaches the box. */
app.scene("a question sent in one tab is drawn in a second tab before the box holds it", async () => {
  const said = "drawn from the device";
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate("about:blank");
  await app.page.attachWorkers();
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  const other = await app.tab();
  try {
    await other.attachWorkers();
    await other.navigate(`${WRITE_BASE}/#/secretary/${id}`);
    await other.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
    for (const tab of [app.page, other]) await tab.block(["*/api/stores/lines/objects*"]);
    await app.page.type("#compose", said);
    await app.page.click(".composesend");
    await other.waitFor(`${bubbles(said)} === 1`, { timeout: 8000 });
    await app.page.block([]);
    await other.block([]);
  } finally {
    await other.close();
  }
});

/** The line is the device's once Send empties the composer, and its hand-over outlives the page. */
app.scene("a question whose page closed just after Send is answered and drawn once", async () => {
  const said = "give me a rendered answer";
  const id = await freshConversation(app.page, WRITE_BASE);
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  const other = await app.tab();
  await other.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await other.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  await other.type("#compose", said);
  await other.click(".composesend");
  await other.waitFor(`document.querySelector("#compose").value === ""`, { timeout: 4000 });
  await other.close();
  await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<number>(bubbles(said)), 1, "asked once, drawn once");
});

/** No tab of the device is left to hear the row, so the line goes by the hand-over that outlives the page, or the next load's. */
app.scene("a question whose page closed just after Send with no other tab open is asked once", async () => {
  const said = "give me a rendered answer";
  const id = await freshConversation(app.page, WRITE_BASE);
  // This tab runs no app now, so the only one is the one that sends and closes.
  await app.page.navigate("about:blank");
  const other = await app.tab();
  await other.attachWorkers();
  await other.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await other.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  // The hand-over's posts fail, as offline, so only the next load's can take the line; the reads still go.
  await other.block(["*/api/stores/lines/objects*"]);
  await other.type("#compose", said);
  await other.click(".composesend");
  await other.waitFor(`document.querySelector("#compose").value === ""`, { timeout: 4000 });
  await other.close();
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<number>(bubbles(said)), 1, "asked once, drawn once");
});

/** What each todo reference in an answer reads as: its words, and what follows them. */
const NAMED = `JSON.stringify([...document.querySelectorAll(".turnanswer .ref-todo")].map((a) => [a.getAttribute("href"), a.querySelector(".reflabel").textContent, a.querySelector(".refstate")?.textContent ?? ""]))`;

app.scene("the brief and the stream read a todo reference as its title, a done one says so, and one not held keeps its text", async () => {
  const title = (body: string): string => body.split("\n")[0] ?? "";
  const expected = [
    [`#/todo/${cast.world.todos.checklist.id}`, title(cast.world.todos.checklist.body), ""],
    [`#/todo/${cast.world.todos.resolved.id}`, title(cast.world.todos.resolved.body), ", done,"],
    ["#/todo/unheld", "todo:life/unheld", ""],
  ];
  for (const [at, rows] of [["#/briefings/today", ".briefingpage .turnanswer .reflink"], ["#/secretary", ".streamround .turnanswer .reflink"]] as const) {
    await app.page.navigate(`${PROPOSED_BASE}/${at}`);
    await app.page.waitFor(`document.querySelectorAll("${rows}").length >= 3`, { timeout: 20000 });
    await app.page.waitFor(`${NAMED}.includes(${JSON.stringify(JSON.stringify(expected[0]?.[1]).slice(1, -1))})`, { timeout: 20000 });
    assert.deepEqual(JSON.parse(await app.page.evaluate<string>(NAMED)), expected, `${at} names what it holds and keeps the text of what it does not`);
  }
});

app.scene("a block the box refuses is shown as its source, said once, and asked for once", async () => {
  const id = await freshConversation(app.page, WRITE_BASE);
  await askAtTheTerminal(id, "give me an undrawable answer");
  await app.page.answerAsUnprocessable(["/blocks/"], "typst did not render the answer");
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelectorAll(".turnanswer .answerrefused").length === 3`, { timeout: 20000 });
  // A redraw that found the block still missing would ask again within these seconds.
  await new Promise((later) => setTimeout(later, 4000));
  const asked = app.page.unprocessedUrls();
  assert.equal(asked.length, 3, `one request for each of the three blocks: ${asked.join(" ")}`);
  assert.equal(new Set(asked).size, 3, "no block asked for twice");
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".turnanswer .answerblock").textContent`),
    /An undrawable answer/,
    "the block is its source",
  );
});
