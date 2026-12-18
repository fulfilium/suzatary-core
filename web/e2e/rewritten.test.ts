/**
 * A STORE REWRITTEN UNDER A REPLICA. A tab syncs a world, goes offline, taps a card that stands, dismisses a card the box
 * is about to leave out and asks a question in a conversation whose lines are about to take new names, and then meets the
 * box after it rewrote both stores in place (`suzatary-dev fixture-rewrite`, a plan of this scene's own). The tab starts
 * over on the second world. The tap on the card that stands is performed; the question is written again over the new
 * lines and performed; the dismissal, whose card is gone, is refused on the phone with the box's words, once; and a new tap
 * and a new question are performed. The tab is reloaded after the rewrite and before it meets the box, and the question
 * is still written again, from the device's own-lines row. The scene names no migration, so it stays after the migration is deleted.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

import { atTheTerminal, converse, PHONE, suite, tapped, WRITE_BASE } from "./harness";

const app = await suite("rewritten");

/** Where the gallery's pictures go: the gate uploads `phone-*.png` from here. */
const SHOTS = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
mkdirSync(SHOTS, { recursive: true });

const RETIRED = `.inboxpage .proposal.proposal-act-retired[data-conversation="retired"]`;
const OFFLINE = ["/api/", "/events"];
const GONE = "the box refused it: this proposal is not one the box holds";

/** `said` asked in the conversation `id`: the composer is empty once the tab has kept the line. */
async function ask(id: string, said: string): Promise<void> {
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 15000 });
  await app.page.type("#compose", said);
  await app.page.click(".composesend");
  await app.page.waitFor(`document.querySelector("#compose")?.value === ""`, { timeout: 8000 });
}

/** What the shell says of the writes this device holds, one entry to a line. */
const outbox = (): Promise<string[]> =>
  app.page.evaluate<string[]>(`[...document.querySelectorAll(".outboxbar li")].map((l) => l.textContent)`);

/** The questions the person asked in the conversation on the page. */
const asked = (): Promise<string[]> =>
  app.page.evaluate<string[]>(`[...document.querySelectorAll(".turn-person")].map((t) => t.textContent)`);

const picture = (state: string): Promise<void> => app.page.screenshot(join(SHOTS, `phone-light-rewritten-${state}.png`));

app.scene("a tab holding writes across a rewrite starts over, keeps what stands and is told what is gone", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE);
  // World one: a question in the retired card's conversation, so a line rests on the line that names the card.
  await ask("retired", "what did the lease letter say");
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length >= 1`, { timeout: 20000 });
  const standing = await converse(app.page, WRITE_BASE, "propose a pulled inbox tap changeset");
  const card = `.proposal[data-proposal="0"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 90000 });
  await picture("1-before");

  // Offline: the tap, the dismissal and the question are kept on the device.
  await app.page.failRequests(OFFLINE);
  await tapped(app.page, `${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${card} .act-confirm.confirming`);
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector('${RETIRED} .act-dismiss') !== null`, { timeout: 15000 });
  await tapped(app.page, `${RETIRED} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${RETIRED} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${RETIRED} [data-field^=reason]`, "old");
  await tapped(app.page, `${RETIRED} .act-dismiss.confirming`);
  await ask("retired", "and when is it due");
  await picture("2-held-offline");

  // The box rewrites its stores under the tab, and the tab is reloaded before it reaches the box: the question stays
  // where it was asked, and nothing new is said.
  atTheTerminal(["fixture-rewrite"]);
  await app.page.reload();
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2`, { timeout: 20000 });
  assert.match((await asked()).join(" | "), /and when is it due/);
  await picture("2b-reloaded");
  await app.page.resumeRequests();

  // The question is written again over the new lines and performed: both questions stand in the conversation, and the
  // box answered the second.
  await app.page.navigate(`${WRITE_BASE}/#/secretary/retired`);
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2`, { timeout: 60000 });
  assert.match((await asked()).join(" | "), /and when is it due/);
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2 && !document.body.innerText.includes("Sending…") && !document.body.innerText.includes("Thinking") && document.body.innerText.split("Nothing has changed").length > 2`, { timeout: 90000 });
  // The first post after the reconnect is answered "not taken yet" and says so for a moment; it goes again once sealed again.
  await app.page.waitFor(`!document.body.innerText.includes("The box has not taken")`, { timeout: 30000 });
  assert.ok(!(await app.page.evaluate<string>("document.body.innerText")).includes("The box refused a line"), "a question written again does not say it was refused");
  await picture("3-after");

  // The dismissal of the card that is gone is refused with the box's words, once, and nothing waits.
  await app.page.waitFor(`document.querySelectorAll(".outboxbar li").length === 1 && document.querySelector(".outboxbar li").textContent.includes(\`${GONE}\`)`, { timeout: 90000 });
  const held = await outbox();
  assert.equal(held.length, 1, `one write is left, ${JSON.stringify(held)}`);
  assert.ok(!held[0]!.includes("waiting for the box"), "and it waits for nothing");
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector(".inboxpage .proposals[data-box='Answered']") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${RETIRED}').length`), 0, "and the retired card is gone");
  await app.page.evaluate(`document.querySelector(".outboxbar summary")?.click()`);
  await app.page.evaluate(`document.querySelector(".outboxbar").scrollIntoView({ block: "start" })`);
  await picture("4-refused");

  // The tap on the card that stands was sent as it was.
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${standing}`);
  await app.page.waitFor(`document.querySelector('${card}')?.textContent.includes("Applied: 1 change")`, { timeout: 30000 });

  // A new question and a new tap are performed, as they were before the rewrite.
  await ask("retired", "a new question after the rewrite");
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 3`, { timeout: 30000 });
  assert.equal((await outbox()).length, 1, "nothing new is held back");
  await converse(app.page, WRITE_BASE, "propose an inbox tap test changeset");
  await app.page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 90000 });
  await tapped(app.page, `${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${card} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${card}').textContent.includes("Applied")`, { timeout: 30000 });
  await picture("5-new-writes");
});
