/**
 * The Inbox end to end over the real `suzatary serve`, the real fold, a real triage card and a real scripted proposal,
 * so what these scenes read is what the page itself reads. A decision is a record: a card moves no chain until a tap, a
 * viewer is offered nothing to press, and a failed or uncertain send stays in the Inbox and never sends twice.
 */

import assert from "node:assert/strict";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

import { HERE, SCROLLER, WAITING, fromHome, newsSays, atTheTerminal, fold, INBOX_HELD, openInbox, PHONE, PROPOSED_BASE, rerunTriage, SIGNED_POST, statePicture, suite, tapAtTheFoot, tapped, updatesPicture, WRITE_BASE, converse } from "./harness";
import cast from "../test/cast";

const { proposed } = cast.world;

const app = await suite("inbox");

/** The todo the fixture's run proposes adding, and the one it proposes closing. */
const ADDED = proposed.id;
const CLOSED = proposed.id;

// Drawn again in the same tab, never a reload, so what a card shows after came from its register, not the old nodes.
// A page left for another workspace keeps running behind it, so the scene comes back by an Inbox address the tab holds no page of.
async function drawnAgain(base: string, card: string): Promise<void> {
  await app.page.evaluate(`window.__inbox = document.querySelector(".inboxpage")`);
  await app.page.navigate(`${base}/#/secretary`);
  await app.page.navigate(`${base}/#/inbox?open=e2e-no-card`);
  await app.page.waitFor(`document.querySelector(${JSON.stringify(card)}) !== null && document.querySelector(".inboxpage") !== window.__inbox`, { timeout: 15000 });
}

const valueOf = (selector: string): Promise<string> =>
  app.page.evaluate<string>(`document.querySelector(${JSON.stringify(selector)})?.value ?? "(none)"`);

/** The waiting count Home's line of the Inbox reports, `""` for none waiting. */
const badge = (): Promise<string> =>
  app.page.evaluate<string | null>(`document.querySelector('${WAITING}')?.textContent ?? null`).then(
    (found) => found ?? "",
  );

async function propose(base: string, said: string, index: number): Promise<string> {
  const id = await converse(app.page, base, said);
  await app.page.waitFor(`document.querySelector('.proposal[data-proposal="${index}"]') !== null`, {
    timeout: 20000,
  });
  return id;
}

async function post(base: string, path: string, body: unknown): Promise<{ status: number; body: unknown }> {
  await app.page.navigate(`${base}/#/`);
  const said = await app.page.evaluate<string>(`(async () => {
    const answer = await ${SIGNED_POST}(${JSON.stringify(path)}, ${JSON.stringify(JSON.stringify(body))});
    return JSON.stringify({ status: answer.status, body: await answer.json() });
  })()`);
  return JSON.parse(said) as { status: number; body: unknown };
}

/** The fixture's triage card: the first the triage agent filed. */
const TRIAGE = `.inboxpage .proposal[data-conversation="triage"]`;

app.scene("a triage card appears in the Inbox, tagged as the agent's and drawn as its diff", async () => {
  await openInbox(app.page, PROPOSED_BASE);
  await app.page.waitFor(`document.querySelector('${TRIAGE}') !== null`, { timeout: 10000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector('${TRIAGE} .proposaltag').textContent`), "Triage");
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${TRIAGE} .diffline').textContent`),
    `add ${proposed.id} · complete ${CLOSED}`,
  );
  await tapped(app.page, `${TRIAGE} .proposaldetails .prosopon-fold`);
  await app.page.waitFor(`document.querySelector('${TRIAGE} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${TRIAGE} .proposedobject').length`), 2, "one card, two acts");
  const text = await app.page.evaluate<string>(`document.querySelector('${TRIAGE}').textContent`);
  assert.match(text, new RegExp(proposed.body), "the body is shown in full");
  assert.match(text, /the rain did it/, "and so is the note on the completion");

  // Nothing here is on the chain until a tap.
  const entries = await fold(app.page);
  assert.equal(entries.find((entry) => entry.todo === ADDED), undefined, "the added todo is not on the chain");
  assert.equal(await badge(), "1", "one card is waiting, and the bar says so");
});

// A card dismissed by its own page: the reason typed and the dismissal confirmed, the card gone once the box holds it.
const dismissed = async (card: string, reason: string): Promise<void> => {
  await tapped(app.page, `${card} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${card} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${card} [data-field^=reason]`, reason);
  await tapped(app.page, `${card} .act-dismiss.confirming`);
  await app.page.waitFor(`document.querySelector('${card}') === null`, { timeout: 15000 });
};

app.scene("a viewer reads the Inbox and is offered nothing to press", async () => {
  await openInbox(app.page, PROPOSED_BASE);
  await app.page.waitFor(`document.querySelector('${TRIAGE}') !== null`, { timeout: 10000 });
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll('${TRIAGE} .act-confirm').length`),
    0,
    "a login that cannot tap is not offered a button that taps",
  );
  // The door refuses its letters, whatever the page drew.
  const refused = await post(PROPOSED_BASE, "/api/stores/inbox/letters", {});
  assert.equal(refused.status, 403);
});

// Every scene from here scopes its queries by `[data-conversation="<id>"]`, never a bare count: `WRITE_BASE` is shared
// across this file's scenes, so a decision one leaves standing must not be read by a later scene's total.
app.scene("a card is drawn closed, and asking Send opens it whole before the question", async () => {
  const id = await propose(WRITE_BASE, "propose the reply opened by its question", 0);
  await openInbox(app.page, WRITE_BASE);
  const card = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 10000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`), false);
  // Who it goes to is read before any tap: on screen, outside the closed Details.
  const [seen, line] = await app.page.evaluate<[boolean, string]>(
    `(() => { const to = document.querySelector('${card} .proposalreaches .reachesto'); const r = to.getBoundingClientRect(); return [to.checkVisibility() && r.width > 0 && to.closest(".prosopon-fold-body") === null, to.closest(".proposalreaches").textContent]; })()`,
  );
  assert.equal(seen, true, "the recipient is on screen with Details closed");
  assert.match(line, /^To counsel@example\.test · The reply opened by its question · from her@example\.invalid$/);
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll('${card} .proposalact-row button')].map((b) => b.textContent)`),
    ["Send", "Dismiss", "Reply"],
  );
  await tapped(app.page, `${card} .act-send`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`), true, "the message is on screen");
  await tapped(app.page, `${card} .act-cancelsend`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') === null`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`), true, "No leaves it as it was");
  await dismissed(card, "e2e cleanup");
});

// The question that asks for the second tap stands in the window, clear of the composer, however far the opened details
// pushed it down: it is the one act the app asks to confirm, and a phone's screen shows little at once.
const IN_VIEW = (card: string): string =>
  `(() => { const q = document.querySelector('${card} .proposalconfirm').getBoundingClientRect(); const yes = document.querySelector('${card} .act-send.confirming').getBoundingClientRect(); const c = document.querySelector(".compose")?.getBoundingClientRect(); return q.top >= 0 && yes.bottom <= (c?.top ?? window.innerHeight); })()`;

app.scene("the first tap on Send brings its question into view, in the Inbox and in the conversation, at 360 and 412 px", async () => {
  const id = await propose(WRITE_BASE, "propose the reply seen on a phone", 0);
  const inboxCard = `.inboxpage .proposal[data-conversation="${id}"]`;
  for (const width of [360, 412]) {
    await app.resize([width, 800]);
    for (const [where, card] of [[`${WRITE_BASE}/#/inbox`, inboxCard], [`${WRITE_BASE}/#/secretary/${id}`, ".proposal"]] as const) {
      await app.page.navigate(where);
      await app.page.reload();
      await app.page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 15000 });
      await tapAtTheFoot(app.page, `${card} .act-send`);
      await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
      await app.page.waitFor(IN_VIEW(card), { timeout: 4000 });
      // Back to a closed card, so the next tap opens the details again.
      await tapped(app.page, `${card} .act-cancelsend`);
      await tapped(app.page, `${card} .proposaldetails .prosopon-fold`);
      await app.page.waitFor(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "false"`, { timeout: 4000 });
    }
  }
  await app.resize(PHONE);
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector('${inboxCard}') !== null`, { timeout: 15000 });
  await dismissed(inboxCard, "e2e cleanup");
});

// A changeset, not an email, so it never touches `$SUZATARY_E2E_SENT`, whose exact count `secretary.test.ts` asserts.
app.scene("tapping a proposal in the Inbox confirms it and drops the count", async () => {
  const id = await propose(WRITE_BASE, "propose an inbox tap test changeset", 0);
  await openInbox(app.page, WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await tapped(app.page, `${row} .act-confirm`);
  await app.page.waitFor(`document.querySelector(".inboxpage .proposalconfirm") !== null`, { timeout: 4000 });
  // The confirm step and its note outlive a redraw: they are the card's register, not its nodes.
  await app.page.type(`${row} [data-field^=note]`, "applied from");
  await drawnAgain(WRITE_BASE, row);
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${row} .proposalconfirm') !== null`), true, "the confirm step survives");
  await app.page.type(`${row} [data-field^=note]`, " the Inbox");
  assert.equal(await valueOf(`${row} [data-field^=note]`), "applied from the Inbox", "and so do the words, typed on from where they were");
  // The count the page drew just now: the shell's startup badge counts standing proposals only, and may be what
  // showed before the page was drawn again.
  const before = await badge();
  await tapped(app.page, `${row} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${row}') === null`, { timeout: 15000 });
  // The card goes with the tap's own register; the badge is drawn when the box's answer lands, a later draw, so
  // the scene waits for the count to move rather than reading it at one instant.
  await app.page
    .waitFor(`(document.querySelector('${WAITING}')?.textContent ?? "") !== ${JSON.stringify(before)}`, { timeout: 15000 })
    .catch(() => undefined);
  const after = await badge();
  assert.notEqual(after, before, `tapping settled the decision the proposal made: ${before} -> ${after}`);
  await eventually(async () => (await fold(app.page)).some((entry) => entry.todo === "e2einboxtaptest"));
  const entries = await fold(app.page);
  assert.ok(entries.some((entry) => entry.todo === "e2einboxtaptest"), "the tap really applied the changeset");
});

app.scene("a reason being typed stays in its own card while the card above it goes", async () => {
  const above = await propose(WRITE_BASE, "propose the reply that moves away", 0);
  const below = await propose(WRITE_BASE, "propose the reply being answered", 0);
  await openInbox(app.page, WRITE_BASE);
  const card = (id: string): string => `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card(above)}') !== null && document.querySelector('${card(below)}') !== null`, { timeout: 15000 });
  await tapped(app.page, `${card(below)} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${card(below)} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${card(below)} [data-field^=reason]`, "not yet, the");
  // The other card goes in the box: the line stands for it, and the card being typed in is not moved.
  atTheTerminal(["secretary", "dismiss", above, "0", "--reason", "e2e reorder"]);
  await app.page.waitFor(`/^\\d+ (new|updates?)/.test(document.getElementById("toast")?.hidden === false ? document.getElementById("toast").textContent : "")`, { timeout: 15000 });
  await app.page.type(`${card(below)} [data-field^=reason]`, " deadline");
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${card(below)} [data-field^=reason]').value`),
    "not yet, the deadline",
    "every character is in the field it was typed into",
  );
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll('.inboxpage [data-field^=reason]')].map((f) => f.value).filter((v) => v !== "")`),
    ["not yet, the deadline"],
    "and in no other",
  );
  await updatesPicture(app.page, "the Inbox", "2-held");
  await app.page.click("#toast:not([hidden]) .prosopon-toastact");
  await app.page.waitFor(`document.querySelector('${card(above)}') === null`, { timeout: 15000 });
  await updatesPicture(app.page, "the Inbox", "3-shown");
  await tapped(app.page, `${card(below)} .act-dismiss.confirming`);
  await app.page.waitFor(`document.querySelector('${card(below)}') === null`, { timeout: 15000 });
});

// `--smtp-fixture <file>` reads `<file>.failures` before each send and fails the next one as its first line says
// (`not_sent` or `unknown`), recording nothing; the recorder is shared, so scenes count their own subject.
const SENT = process.env["SUZATARY_E2E_SENT"] ?? "";

const sentWith = (subject: string): number =>
  (existsSync(SENT) ? readFileSync(SENT, "utf8") : "")
    .split("\n")
    .filter(Boolean)
    .filter((line) => (JSON.parse(line) as { subject?: string }).subject === subject).length;

/** Where a conversation's first proposal stands, read as the tab reads it: the inbox's objects through the module. */
async function decisionOf(conversation: string): Promise<string | undefined> {
  const proposals = await app.page.evaluate<{ state: { kind: string }; asked: string }[]>(
    `(async () => {
      const core = await import("/b/dev/prodrome.js");
      await core.default({ module_or_path: "/b/dev/prodrome_bg.wasm" });
      ${INBOX_HELD}
      try {
        return JSON.parse(inbox.inbox(new Date().toISOString().slice(0, 19))).proposals;
      } finally {
        inbox.free();
      }
    })()`,
  );
  return proposals.find((p) => p.asked === `proposal:${conversation}/0`)?.state.kind;
}

/** Waits for what the hold sends: an answer leaves its card at the tap and reaches the box when the hold ends. */
async function eventually(read: () => boolean | Promise<boolean>, within = 25000): Promise<void> {
  const end = Date.now() + within;
  while (!(await read()) && Date.now() < end) await new Promise((r) => setTimeout(r, 250));
}

async function answer(row: string, verb: string): Promise<void> {
  await tapped(app.page, `${row} .act-${verb}`);
  await app.page.waitFor(`document.querySelector('${row} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${row} .act-${verb}.confirming`);
}

app.scene("a send that sent nothing offers Try again, and trying again sends it once", async () => {
  assert.notEqual(SENT, "", "the suite names a recorder file");
  const id = await propose(WRITE_BASE, "propose the failing reply", 0);
  writeFileSync(`${SENT}.failures`, "not_sent\n");
  await openInbox(app.page, WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await answer(row, "send");
  // The person's own send: its failure is drawn with no Show.
  await app.page.waitFor(`document.querySelector('${row}.proposal-failed') !== null`, { timeout: 30000 });

  assert.match(
    await app.page.evaluate<string>(`document.querySelector('${row} .proposaloutcome').textContent`),
    /^Not sent, tried once: /,
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${row} .act-send').textContent`),
    "Try again",
  );
  assert.equal(sentWith("The failing reply"), 0, "nothing was recorded");
  assert.equal(await decisionOf(id), "open");

  await answer(row, "send");
  await app.page.waitFor(`document.querySelector('${row}') === null`, { timeout: 15000 });
  await eventually(() => sentWith("The failing reply") === 1);
  assert.equal(sentWith("The failing reply"), 1, "the second tap sent it, once");
  assert.equal(await decisionOf(id), "completed", "sending it closed its decision");
});

/** Where the phone-width pictures of a folded and an opened diff go, when a run asks for them. */
const SHOTS = process.env["SUZATARY_DIFF_SHOTS"];
const shoot = async (selector: string, name: string): Promise<void> => {
  if (SHOTS === undefined) return;
  await app.page.evaluate(`document.querySelector('${selector}').scrollIntoView({ block: "center" })`);
  await app.page.screenshot(`${SHOTS}/${name}.png`);
};

app.scene("a triage card and a changeset open on their summary, and a tap performs every act of the card", async () => {
  const HELD = "e2esummarybatch";
  const ran = rerunTriage("--hold", HELD);
  assert.equal(ran.ran, true, `the triage run: ${ran.refused}`);
  const id = await propose(WRITE_BASE, "propose a summary changeset", 0);
  await openInbox(app.page, WRITE_BASE);

  const index = await app.page.evaluate<string>(
    `[...document.querySelectorAll('${TRIAGE}')].find((c) => c.textContent.includes("${HELD}"))?.getAttribute("data-proposal") ?? ""`,
  );
  assert.notEqual(index, "", "the triage run is drawn as a card");
  const card = `${TRIAGE}[data-proposal="${index}"]`;
  const changeset = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 10000 });
  await shoot(card, "triage-folded");
  await shoot(changeset, "changeset-folded");
  const text = (selector: string): Promise<string> =>
    app.page.evaluate<string>(`document.querySelector('${selector}')?.textContent ?? ""`);

  assert.equal(await text(`${card} .diffline`), `add ${HELD} · complete ${HELD}`);
  // A todo has no price of its own, so a card holds no price for the review to hold on.
  assert.equal(await text(`${card} .diffflag`), "");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`), false, "a card is drawn closed");

  assert.equal(await text(`${changeset} .diffline`), "add 2 todos · complete e2esummaryone");
  assert.equal(await text(`${changeset} .diffflag`), "");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${changeset} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`), false, "a card is drawn closed");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${changeset} .act-confirm').length`), 1);
  await tapped(app.page, `${changeset} .proposaldetails .prosopon-fold`);
  await app.page.waitFor(`document.querySelector('${changeset} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${changeset} .proposedobject').length`), 3);
  await shoot(changeset, "changeset-open");

  await tapped(app.page, `${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${card} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${card}') === null`, { timeout: 15000 });
  let entries = await fold(app.page);
  await eventually(async () => {
    entries = await fold(app.page);
    return entries.find((entry) => entry.todo === HELD)?.state === "completed";
  });
  assert.equal(entries.find((entry) => entry.todo === HELD)?.state, "completed", "both acts are on the chain");

  // Nothing of this scene is left standing for a later file.
});

// A 403 is the box's word that it does not take the post for now, which is no verdict on the tap: the page keeps it
// unsent and posts it again, so lifting the refusal is all it needs.
app.scene("a tap the box refused for now is posted again and reaches the box", async () => {
  await app.page.attachWorkers();
  const id = await propose(WRITE_BASE, "propose a pulled inbox tap changeset", 0);
  await openInbox(app.page, WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${row} .act-confirm') !== null`, { timeout: 15000 });
  await app.page.refuseRequests(["/api/stores/inbox/letters"], "the box is not taking posts");
  try {
    await app.page.click(`${row} .act-confirm`);
    await app.page.waitFor(`document.querySelector(".inboxpage .proposalconfirm") !== null`, { timeout: 4000 });
    await app.page.click(`${row} .act-confirm.confirming`);
    // The tap took: the card leaves at once, and the mark says the box has not taken it once it is late.
    await app.page.waitFor(`document.querySelector('${row}') === null`, { timeout: 5000 });
    await app.page.waitFor(newsSays("not sent"), { timeout: 15000 });
  } finally {
    await app.page.resumeRequests();
  }
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "e2epulledtap"))`, { timeout: 40000 });
  assert.ok((await fold(app.page)).some((entry) => entry.todo === "e2epulledtap"), "the box performed the tap once it took posts again");
});


const holds = async (todo: string): Promise<number> => (await fold(app.page)).filter((entry) => entry.todo === todo).length;

// The page is left in the task of the press, and its timers go with it.
app.scene("a tap whose page is left in the same moment is kept, and goes to the box when its time for Undo is over", async () => {
  const id = await propose(WRITE_BASE, "propose a changeset left at once", 0);
  await openInbox(app.page, WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${row} .act-confirm') !== null`, { timeout: 15000 });
  await app.page.click(`${row} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${row} .act-confirm.confirming') !== null`, { timeout: 4000 });
  await app.page.evaluate(`(document.querySelector('${row} .act-confirm.confirming').click(), location.hash = "#/")`);
  await app.page.waitFor(`document.querySelector(".inboxpage") === null`, { timeout: 4000 });
  await eventually(async () => (await holds("e2eleftatonce")) === 1);
  assert.equal(await holds("e2eleftatonce"), 1);
});

// A tab offers what the device holds unsent, whoever wrote it.
app.scene("a tap whose tab is closed goes to the box once, from another tab that was still pulling", async () => {
  const id = await propose(WRITE_BASE, "propose a changeset whose tab closes", 0);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await openInbox(app.page, WRITE_BASE);
  await app.page.waitFor(`document.querySelector('${row} .act-confirm') !== null`, { timeout: 15000 });
  await app.page.attachWorkers();
  await app.page.refuseRequests(["/api/stores/inbox/letters"], "the box is not taking posts");
  try {
    const writer = await app.tab();
    await writer.attachWorkers();
    await writer.refuseRequests(["/api/stores/inbox/letters"], "the box is not taking posts");
    await openInbox(writer, WRITE_BASE);
    await writer.waitFor(`document.querySelector('${row} .act-confirm') !== null`, { timeout: 15000 });
    await writer.click(`${row} .act-confirm`);
    await writer.waitFor(`document.querySelector('${row} .act-confirm.confirming') !== null`, { timeout: 4000 });
    await writer.click(`${row} .act-confirm.confirming`);
    await writer.waitFor(`document.querySelector('${row}') === null`, { timeout: 5000 });
    await writer.close();
    assert.equal(await holds("e2etabclosed"), 0);
  } finally {
    await app.page.resumeRequests();
  }
  await eventually(async () => (await holds("e2etabclosed")) === 1);
  assert.equal(await holds("e2etabclosed"), 1);
});

// Cards of three conversations and the box's own run stand interleaved, as the deployment's Inbox draws them. Once the
// cards are drawn they stay as they were: a card under a press is never carried off by a price that arrives after.
app.scene("cards of interleaved conversations stay where they were first drawn", async () => {
  const ids = [
    await propose(WRITE_BASE, "propose the first interleaved reply", 0),
    await propose(WRITE_BASE, "propose the second interleaved reply", 0),
    await propose(WRITE_BASE, "propose the third interleaved reply", 0),
  ];
  rerunTriage("--hold", "e2einterleavedone");
  const stop = await app.page.beforeEveryDocument(`
    window.__layouts = [];
    const tick = () => {
      const page = document.querySelector(".inboxpage");
      const cards = page === null ? [] : [...page.querySelectorAll(".proposals > *")].map((c) => (c.getAttribute("data-conversation") ?? c.className) + "@" + Math.round(c.getBoundingClientRect().top - page.getBoundingClientRect().top));
      const shown = ${JSON.stringify(ids)}.every((id) => page !== null && page.querySelector('.proposal[data-conversation="' + id + '"]') !== null) && page.textContent.includes("e2einterleavedone");
      if (shown && cards.join(" ") !== window.__layouts[window.__layouts.length - 1]) window.__layouts.push(cards.join(" "));
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  `);
  await openInbox(app.page, WRITE_BASE);
  await new Promise((done) => setTimeout(done, 2500));
  const layouts = await app.page.evaluate<string[]>(`window.__layouts`);
  await stop();
  assert.equal(layouts.length, 1, `the cards moved after they were drawn:\n${layouts.join("\n")}`);
});

// A card comes with the price of the todo it serves, so a price changed elsewhere alone draws the cards again. The new
// order waits behind the line, as any reading that would move what is in view.
app.scene("a price changed elsewhere moves its card once Show is pressed", async () => {
  const price = (which: string, percent: string): string =>
    atTheTerminal(["todo", "update", `e2epriced${which}`, "--percent", percent, "--rationale", "a scene's own price"]);
  for (const [which, percent] of [["first", "96"], ["second", "98"]] as const) {
    atTheTerminal(["todo", "add", `e2epriced${which}`, "--body", `Priced ${which}`]);
    price(which, percent);
  }
  const first = await propose(WRITE_BASE, "propose the reply priced first", 0);
  const second = await propose(WRITE_BASE, "propose the reply priced second", 0);
  const card = (id: string): string => `.inboxpage .proposal[data-conversation="${id}"]`;
  const order = `[...document.querySelectorAll(${JSON.stringify(`${card(first)}, ${card(second)}`)})].map((c) => c.dataset.conversation).join(" ")`;
  const line = `(document.querySelector("#toast:not([hidden])")?.textContent ?? "")`;
  await openInbox(app.page, WRITE_BASE);
  await app.page.waitFor(`${order} === "${first} ${second}"`, { timeout: 15000 });
  // A page nobody has touched yet holds nothing back.
  await app.page.wheel(300);
  await app.page.evaluate(`document.querySelector('${card(first)}').scrollIntoView({ block: "center" })`);
  await app.page.scrollSettled();
  price("second", "94");
  await app.page.waitFor(`/^\\d+ updates?/.test(${line})`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(order), `${first} ${second}`, "the cards stand until Show is pressed");
  await app.page.click("#toast:not([hidden]) .prosopon-toastact");
  await app.page.waitFor(`${order} === "${second} ${first}"`, { timeout: 8000 });
});

// A deploy restarts the box under an open page. What a card's read did not get is asked again when the stream reopens.
app.scene("a card read while the box is away says so in the page's words, and has its buttons once it is back, with no reload", async () => {
  // Its own reply: one that an earlier scene answered makes no new card.
  const id = await propose(WRITE_BASE, "propose the reply met while the box restarts", 0);
  const card = `.inboxpage .proposal[data-conversation="${id}"]`;
  await openInbox(app.page, WRITE_BASE);
  await app.page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 15000 });
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.failRequests(["/events", "/drawn"]);
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.reload();
  // Unread, the card carries no conversation of its own to find it by: its subject names it.
  const unread = `[...document.querySelectorAll(".inboxpage .decision-unresolved")].find((e) => e.textContent.includes("The reply met while the box restarts") && e.querySelector(".problem") !== null)`;
  await app.page.waitFor(`${unread} !== undefined`, { timeout: 15000 });
  const said = await app.page.evaluate<string>(`${unread}.textContent`);
  assert.match(said, /the box could not be reached/);
  assert.equal((await app.page.evaluate<string>(`document.querySelector(".inboxpage").textContent`)).includes("Failed to fetch"), false);
  await app.page.evaluate(`(window.e2eSameDocument = true)`);
  await app.page.resumeRequests();
  await app.page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 45000 });
  assert.equal(await app.page.evaluate<boolean>(`window.e2eSameDocument === true`), true);
  await dismissed(card, "e2e cleanup");
});

// The page that opens is the talk about the card: the card with its buttons, then what was said of it. A question asked
// there is about the card, the second as the first, and the way back is the Inbox at the card.
app.scene("Reply on a card opens the talk about it in the Inbox tab, and Back returns to the card", async () => {
  await app.resize(PHONE);
  // Its own card: one that an earlier scene answered is not made again.
  const id = await converse(app.page, WRITE_BASE, "propose what the trip needs");
  await app.page.waitFor(`document.querySelector('.proposal[data-proposal="0"]') !== null`, { timeout: 20000 });
  await openInbox(app.page, WRITE_BASE);
  const reply = `.inboxpage .proposal[data-conversation="${id}"] .act-replyto`;
  await app.page.waitFor(`document.querySelector('${reply}') !== null`, { timeout: 10000 });
  await app.page.evaluate(`document.querySelector('${reply}').scrollIntoView({ block: "center" })`);
  // In its window, which a notice over the desk moves down whole.
  const top = `((document.querySelector('${reply}')?.getBoundingClientRect().top ?? NaN) - Math.max(0, ${SCROLLER}.getBoundingClientRect().top))`;
  const read = await app.page.evaluate<number>(top);
  const asked = (words: string): string =>
    `[...document.querySelectorAll(".panelbody .turnheld[data-who=person] .turntext")].some((t) => t.textContent.includes(${JSON.stringify(words)}))`;
  const ask = async (words: string): Promise<void> => {
    await app.page.waitFor(`document.querySelector("#compose")?.value === ""`);
    await app.page.type("#compose", words);
    await tapped(app.page, ".composesend");
    await app.page.waitFor(asked(words), { timeout: 20000 });
  };
  await statePicture(app.page, "cardtalk", "inbox");

  await tapped(app.page, reply);
  await app.page.waitFor(`document.querySelector(".panelcard .proposal .act-confirm") !== null`, { timeout: 15000 });
  assert.match(await app.page.evaluate<string>(`document.querySelector(".panelbody .frameheader").textContent`), /^About Proposed changes/);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".panelbody .proposal").length`), 1, "the card is drawn once");
  await app.page.evaluate(`${SCROLLER}.scrollTo(0, 0)`);
  // The window's change makes the page read its edges again, and that moves no row of it.
  for (const size of [[360, 780], PHONE] as const) await app.resize(size);
  await app.page.waitFor(
    `document.querySelector(".panelheader").getBoundingClientRect().bottom <= document.querySelector(".panelcard").getBoundingClientRect().top`,
    { timeout: 3000 },
  );
  await statePicture(app.page, "cardtalk", "none");

  const release = await app.page.holdRequests(["/objects"]);
  await ask("why these two together");
  await statePicture(app.page, "cardtalk", "sent");
  await release();
  await app.page.waitFor(`[...document.querySelectorAll(".panelbody .turnheld[data-who=model]")].length > 1`, { timeout: 20000 });
  await statePicture(app.page, "cardtalk", "answered");

  await app.page.failRequests(["/api/", "/events"]);
  await ask("and the second one");
  await app.page.waitFor(`[...document.querySelectorAll(".panelbody .prosopon-reached")].some((said) => /^Not sent: the box cannot be reached/.test(said.textContent))`, { timeout: 30000 });
  await statePicture(app.page, "cardtalk", "offline");
  // The notice stands above the page and takes room there, so the page goes back to its place under it.
  await app.page.network({ offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
  await app.page.waitFor(`!document.getElementById("stale").hidden`, { timeout: 15000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`Math.abs(${top} - ${String(read)}) < 4`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(HERE), "#/inbox");
  await app.page.network(null);
  await app.page.resumeRequests();
  await app.page.waitFor(`document.getElementById("stale").hidden`, { timeout: 30000 });

  await app.resize([1440, 900]);
  // The page keeps the room of the notice that stood at its foot until it is scrolled out of it.
  await app.page.evaluate(`${SCROLLER}.scrollTo(0, 0)`);
  await app.page.waitFor(`getComputedStyle(${SCROLLER}).getPropertyValue("--room") === "0px"`, { timeout: 5000 });
  await app.page.evaluate(`document.querySelector('${reply}').scrollIntoView({ block: "center" })`);
  const wide = await app.page.evaluate<number>(top);
  await tapped(app.page, reply);
  await app.page.waitFor(`document.querySelectorAll(".panelbody .turnheld[data-who=model]").length > 2`, { timeout: 30000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".prosopon-tile[data-focus] .panelcard") !== null`), true, "the talk keeps the focus beside the card it was opened from");
  const beside = await app.page.evaluate<number>(top);
  assert.ok(Math.abs(beside - wide) < 4, `the card stays where it was read: ${String(wide)}, then ${String(beside)}`);
  await statePicture(app.page, "cardtalk", "wide");

  // Words half typed in the card's own talk stand there after another page was read.
  await app.page.type("#compose", "half a thought");
  await fromHome(app.page, "#/");
  await app.page.waitFor(`document.querySelector("#view .panelcard") === null && document.querySelector("#view .todo-next") !== null`, { timeout: 20000 });
  await app.page.evaluate(`history.back()`);
  await app.page.waitFor(`document.querySelector("#view .panelcard .proposal") !== null`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#compose").value`), "half a thought");
  await statePicture(app.page, "cardtalk", "halftyped");
  await app.page.evaluate(`(() => { const c = document.querySelector("#compose"); c.value = ""; c.dispatchEvent(new Event("input", { bubbles: true })); })()`);

  await app.resize(PHONE);
  await app.page.refuseObjects(["/objects"], "this device may not ask here");
  await app.page.waitFor(`document.querySelector("#compose")?.value === ""`);
  await app.page.type("#compose", "and a third");
  await app.page.evaluate(`[...document.querySelectorAll(".panelbody .turnheld[data-who=person]")].at(-1).scrollIntoView({ block: "center" })`);
  await tapped(app.page, ".composesend");
  await app.page.waitFor(`document.querySelector("#toast")?.textContent.includes("this device may not ask here")`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector("#compose")?.value === "and a third"`, { timeout: 4000 });
  await statePicture(app.page, "cardtalk", "refused");
  await app.page.resumeRequests();
  await openInbox(app.page, WRITE_BASE);
  await dismissed(`.inboxpage .proposal[data-conversation="${id}"]`, "e2e cleanup");
});
