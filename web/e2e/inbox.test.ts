/**
 * The Inbox end to end over the real `suzatary serve`, the real fold, a real triage card and a real scripted proposal,
 * so what these scenes read is what the page itself reads. A decision is a record: a card moves no chain until a tap, a
 * viewer is offered nothing to press, and a failed or uncertain send stays in the Inbox and never sends twice.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

import { atTheTerminal, fold, INBOX_HELD, PHONE, PROPOSED_BASE, SIGNED_POST, suite, tapAtTheFoot, WRITE_BASE, converse } from "./harness";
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

async function openInbox(base: string): Promise<void> {
  await app.page.navigate(`${base}/#/inbox`);
  await app.page.reload();
  await app.page.waitFor(
    `document.querySelector(".inboxpage .proposal, .inboxpage .empty") !== null && document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    { timeout: 15000 },
  );
}

/** The waiting count the tab bar's own badge reports, `""` for none waiting. */
const badge = (): Promise<string> =>
  app.page.evaluate<string | null>(`document.querySelector(".tabbar .tabbadge")?.textContent ?? null`).then(
    (found) => found ?? "",
  );

async function propose(base: string, said: string, index: number): Promise<string> {
  const id = await converse(app.page, base, said);
  await app.page.waitFor(`document.querySelector('.proposal[data-proposal="${index}"]') !== null`, {
    timeout: 20000,
  });
  return id;
}

/** The agent's writer run again: `scripts/web-e2e.sh` names the binary and the fixture's instance file. */
function rerunTriage(...flags: string[]): { ran: boolean; refused: string } {
  const bin = process.env["E2E_TRIAGE_BIN"];
  const instance = process.env["E2E_TRIAGE_INSTANCE"];
  if (bin === undefined || instance === undefined) {
    throw new Error("E2E_TRIAGE_BIN/E2E_TRIAGE_INSTANCE are unset — scripts/web-e2e.sh sets them");
  }
  const said = execFileSync(bin, ["fixture-triage", "--instance", instance, ...flags], { encoding: "utf8" });
  return JSON.parse(said.trim()) as { ran: boolean; refused: string };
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
  await openInbox(PROPOSED_BASE);
  await app.page.waitFor(`document.querySelector('${TRIAGE}') !== null`, { timeout: 10000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector('${TRIAGE} .proposaltag').textContent`), "Triage");
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${TRIAGE} .diffline').textContent`),
    `add ${proposed.id} · complete ${CLOSED}`,
  );
  await app.page.click(`${TRIAGE} .proposaldetails .fold`);
  await app.page.waitFor(`document.querySelector('${TRIAGE} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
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
  await app.page.click(`${card} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${card} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${card} [data-field^=reason]`, reason);
  await app.page.click(`${card} .act-dismiss.confirming`);
  await app.page.waitFor(`document.querySelector('${card}') === null`, { timeout: 15000 });
};

app.scene("a viewer reads the Inbox and is offered nothing to press", async () => {
  await openInbox(PROPOSED_BASE);
  await app.page.waitFor(`document.querySelector('${TRIAGE}') !== null`, { timeout: 10000 });
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll('${TRIAGE} .act-confirm').length`),
    0,
    "a login that cannot tap is not offered a button that taps",
  );
  // The door refuses its objects, whatever the page drew.
  const refused = await post(PROPOSED_BASE, "/api/stores/inbox/objects", { objects: [], since: "", keys: {} });
  assert.equal(refused.status, 403);
});

// Every scene from here scopes its queries by `[data-conversation="<id>"]`, never a bare count: `WRITE_BASE` is shared
// across this file's scenes, so a decision one leaves standing must not be read by a later scene's total.
app.scene("a card is drawn closed, and asking Send opens it whole before the question", async () => {
  const id = await propose(WRITE_BASE, "propose the reply opened by its question", 0);
  await openInbox(WRITE_BASE);
  const card = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 10000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`), false);
  // Who it goes to is read before any tap: on screen, outside the closed Details.
  const [seen, line] = await app.page.evaluate<[boolean, string]>(
    `(() => { const to = document.querySelector('${card} .proposalreaches .reachesto'); const r = to.getBoundingClientRect(); return [to.checkVisibility() && r.width > 0 && to.closest(".fold-body") === null, to.closest(".proposalreaches").textContent]; })()`,
  );
  assert.equal(seen, true, "the recipient is on screen with Details closed");
  assert.match(line, /^To counsel@example\.test · The reply opened by its question · from her@example\.invalid$/);
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll('${card} .proposalact-row button')].map((b) => b.textContent)`),
    ["Send", "Dismiss", "Reply"],
  );
  await app.page.click(`${card} .act-send`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`), true, "the message is on screen");
  await app.page.click(`${card} .act-cancelsend`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') === null`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`), true, "No leaves it as it was");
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
      await app.page.click(`${card} .act-cancelsend`);
      await app.page.click(`${card} .proposaldetails .fold`);
      await app.page.waitFor(`document.querySelector('${card} .proposaldetails .fold').getAttribute("aria-expanded") === "false"`, { timeout: 4000 });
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
  await openInbox(WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.click(`${row} .act-confirm`);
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
  await app.page.click(`${row} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${row}') === null`, { timeout: 15000 });
  // The card goes with the tap's own register; the badge is drawn when the box's answer lands, a later draw, so
  // the scene waits for the count to move rather than reading it at one instant.
  await app.page
    .waitFor(`(document.querySelector(".tabbar .tabbadge")?.textContent ?? "") !== ${JSON.stringify(before)}`, { timeout: 15000 })
    .catch(() => undefined);
  const after = await badge();
  assert.notEqual(after, before, `tapping settled the decision the proposal made: ${before} -> ${after}`);
  const entries = await fold(app.page);
  assert.ok(entries.some((entry) => entry.todo === "e2einboxtaptest"), "the tap really applied the changeset");
});

app.scene("a reason being typed stays in its own card while the card above it goes", async () => {
  const above = await propose(WRITE_BASE, "propose the reply that moves away", 0);
  const below = await propose(WRITE_BASE, "propose the reply being answered", 0);
  await openInbox(WRITE_BASE);
  const card = (id: string): string => `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card(above)}') !== null && document.querySelector('${card(below)}') !== null`, { timeout: 15000 });
  await app.page.click(`${card(below)} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${card(below)} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${card(below)} [data-field^=reason]`, "not yet, the");
  // The other card goes from under the one being typed in: the rows the Inbox draws move.
  atTheTerminal(["secretary", "dismiss", above, "0", "--reason", "e2e reorder"]);
  await app.page.waitFor(`document.querySelector('${card(above)}') === null`, { timeout: 15000 });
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
  await app.page.click(`${card(below)} .act-dismiss.confirming`);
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
      const chains = new core.Chains();
      try {
        const read = inbox.inbox(new Date().toISOString().slice(0, 19), chains);
        try {
          return JSON.parse(new TextDecoder().decode(read.text)).proposals;
        } finally {
          read.free();
        }
      } finally {
        chains.free();
        inbox.free();
      }
    })()`,
  );
  return proposals.find((p) => p.asked === `proposal:${conversation}/0`)?.state.kind;
}

async function answer(row: string, verb: string): Promise<void> {
  await app.page.click(`${row} .act-${verb}`);
  await app.page.waitFor(`document.querySelector('${row} .proposalconfirm') !== null`, { timeout: 4000 });
  await app.page.click(`${row} .act-${verb}.confirming`);
}

app.scene("a send that sent nothing offers Try again, and trying again sends it once", async () => {
  assert.notEqual(SENT, "", "the suite names a recorder file");
  const id = await propose(WRITE_BASE, "propose the failing reply", 0);
  writeFileSync(`${SENT}.failures`, "not_sent\n");
  await openInbox(WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await answer(row, "send");
  await app.page.waitFor(`document.querySelector('${row}.proposal-failed') !== null`, { timeout: 15000 });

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
  await openInbox(WRITE_BASE);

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
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${card} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`), false, "a card is drawn closed");

  assert.equal(await text(`${changeset} .diffline`), "add 2 todos · complete e2esummaryone");
  assert.equal(await text(`${changeset} .diffflag`), "");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${changeset} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`), false, "a card is drawn closed");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${changeset} .act-confirm').length`), 1);
  await app.page.click(`${changeset} .proposaldetails .fold`);
  await app.page.waitFor(`document.querySelector('${changeset} .proposaldetails .fold').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${changeset} .proposedobject').length`), 3);
  await shoot(changeset, "changeset-open");

  await app.page.click(`${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await app.page.click(`${card} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${card}') === null`, { timeout: 15000 });
  const entries = await fold(app.page);
  assert.equal(entries.find((entry) => entry.todo === HELD)?.state, "completed", "both acts are on the chain");

  // Nothing of this scene is left standing for a later file.
});

/** What a person can see of a card: the words and controls of its act row and its field, its outcome, and the toasts. */
const seen = (key: string): Promise<string> =>
  app.page.evaluate<string>(`(() => {
    const card = document.querySelector('.inboxpage .proposal[data-key="${key}"]');
    const toasts = document.querySelector("#toast:not([hidden])")?.textContent ?? "";
    if (card === null) return "gone · " + toasts;
    const row = card.querySelector(".proposalact-row");
    const controls = [...(row?.querySelectorAll("button") ?? [])].map((b) => b.className).join(",");
    return [row?.innerText, controls, card.querySelector(".proposalask:not([hidden])")?.innerText, card.querySelector(".proposaloutcome")?.textContent, toasts].join(" · ");
  })()`);

/** `seen` once it differs from `before`, or the failure that a tap ended with nothing seen in `ms`. */
async function changedFrom(key: string, before: string, what: string, ms = 5000): Promise<string> {
  const until = Date.now() + ms;
  for (;;) {
    const now = await seen(key);
    if (now !== before) return now;
    assert.ok(Date.now() < until, `${what}: nothing on the card changed and nothing was said in ${ms} ms (${before})`);
    await new Promise((done) => setTimeout(done, 100));
  }
}

// Every card kind the writer's Inbox draws, each of its acts pressed as a person presses it. Each press ends in a change
// the card shows or in words, within a bound. Every press is made while the hand-over to the box fails, so an answer
// must say that this device holds the tap and the box does not yet have it.
app.scene("every act of every card kind ends in something seen, also while the box has not taken the tap", async () => {
  await app.page.attachWorkers();
  rerunTriage("--hold", "e2eeveryact");
  for (const said of ["propose an act", "connect my Family calendar", "put the dentist in my calendar", "propose a test changeset", "propose the harrow reply"]) {
    await converse(app.page, WRITE_BASE, said);
  }
  const expanded = (): Promise<unknown> =>
    app.page.evaluate(`[...document.querySelectorAll('.inboxpage .setupgroup .fold[aria-expanded="false"]')].forEach((f) => f.click())`);
  await openInbox(WRITE_BASE);
  await expanded();
  const KINDS = ["changes", "email", "auth", "connect", "calendar_event", "secret", "disconnect"];
  await app.page.waitFor(`${JSON.stringify(KINDS)}.every((k) => document.querySelector(".inboxpage .proposal-standing.proposal-act-" + k + " .proposalact-row button") !== null)`, { timeout: 20000 });
  const pressed = new Set<string>();
  const keys = await app.page.evaluate<string[]>(`[...document.querySelectorAll(".inboxpage .proposal.proposal-standing")].map((card) => card.dataset.key)`);
  // The page is opened once, as a person opens it: a reload between two cards shows the list part drawn again.
  for (const key of keys) {
    await expanded();
    const card = `.inboxpage .proposal[data-key="${key}"]`;
    // A person presses a card once it offers an act. The page keeps replacing cards while it hears the box (a card
    // another one replaces goes), and an answer to one card can move another (a removal files its next step), so a
    // card that offers none within the wait is one the box settled meanwhile; the closing check names a kind no card of was pressed.
    await app.page.waitFor(`document.querySelector('${card}.proposal-standing .proposalact-row button') !== null`, { timeout: 30000 }).catch(() => undefined);
    // The kind and the acts of one reading, so a card that goes between two reads cannot split them.
    const standing = await app.page.evaluate<{ kind: string; acts: string[] } | null>(
      `(() => {
        const card = document.querySelector('${card}.proposal-standing');
        if (card === null) return null;
        const kind = [...card.classList].find((c) => c.startsWith("proposal-act-")) ?? "";
        const acts = [...card.querySelectorAll('.proposalact-row button, .proposalask:not([hidden]) button')].map((b) => [...b.classList].find((c) => c.startsWith("act-"))).filter((act) => act !== "act-replyto");
        return { kind, acts };
      })()`,
    );
    if (standing === null || standing.acts.length === 0) continue;
    const { kind, acts } = standing;
    pressed.add(kind);
    const press = async (selector: string, what: string): Promise<string> => {
      const before = await seen(key);
      await app.page.click(selector);
      return changedFrom(key, before, `${key}: ${what}`);
    };
    // The hand-over fails for every press: one that answers must say this device holds the tap and the box does not.
    const heldHere = async (act: string): Promise<void> =>
      app.page.waitFor(`(document.querySelector('${card} .proposalact-row')?.textContent ?? "").includes("not at the box yet")`, { timeout: 5000 }).catch(async () => {
        assert.fail(`${key} ${act}: the card does not say the box has not taken the tap (${await seen(key)})`);
      });
    await app.page.block(["*/api/stores/inbox/objects*"]);
    try {
      // Every act's first press, and every way back from its question; an act that asks nothing answers at once.
      let answered = false;
      for (const act of acts) {
        await press(`${card} .${act}`, act);
        if (act === "act-dismiss") {
          assert.match(await press(`${card} .act-dismiss.confirming`, "a dismissal with no reason"), /Say why first/);
          await press(`${card} .act-canceldismiss`, "keeping the card");
        } else if (await app.page.evaluate<boolean>(`document.querySelector('${card} .act-cancelsend') !== null`)) {
          await press(`${card} .act-cancelsend`, `no to ${act}`);
        } else if (!(await app.page.evaluate<boolean>(`document.querySelector('${card} .${act}') !== null`))) {
          await heldHere(act);
          answered = true;
          break;
        }
      }
      if (!answered) {
        const act = acts.find((a) => a !== "act-dismiss" && a !== "act-store") ?? "act-dismiss";
        await press(`${card} .${act}`, act);
        if (act === "act-dismiss") await app.page.type(`${card} [data-field^=reason]`, "e2e every act");
        await press(`${card} .${act}.confirming`, `${act}, answered`);
        await heldHere(act);
      }
    } finally {
      await app.page.block([]);
    }
  }
  assert.deepEqual([...pressed].sort(), KINDS.map((k) => `proposal-act-${k}`).sort(), "every card kind was pressed");
});

// A 403 is the box's word that it does not take the post for now, which is no verdict on the tap: the page keeps it
// unsent and posts it again, so lifting the refusal is all it needs.
app.scene("a tap the box refused for now is posted again and reaches the box", async () => {
  await app.page.attachWorkers();
  const id = await propose(WRITE_BASE, "propose a pulled inbox tap changeset", 0);
  await openInbox(WRITE_BASE);
  const row = `.inboxpage .proposal[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${row} .act-confirm') !== null`, { timeout: 15000 });
  await app.page.refuseRequests(["/api/stores/inbox/objects"], "the box is not taking posts");
  try {
    await app.page.click(`${row} .act-confirm`);
    await app.page.waitFor(`document.querySelector(".inboxpage .proposalconfirm") !== null`, { timeout: 4000 });
    await app.page.click(`${row} .act-confirm.confirming`);
    await app.page.waitFor(`(document.querySelector('${row} .proposalact-row')?.textContent ?? "").includes("not at the box yet")`, { timeout: 5000 });
  } finally {
    await app.page.resumeRequests();
  }
  await app.page.waitFor(`document.querySelector('${row}') === null`, { timeout: 40000 });
  assert.ok((await fold(app.page)).some((entry) => entry.todo === "e2epulledtap"), "the box performed the tap once it took posts again");
});
