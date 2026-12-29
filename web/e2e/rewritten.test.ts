/**
 * STORES THAT CHANGED UNDER A REPLICA. A tab syncs a world, goes offline, taps a card that stands, dismisses a card the
 * box is about to lose and asks a question in a conversation whose lines are about to take new names, and then meets the
 * box after `suzatary-dev fixture-rewrite`: its lines are rewritten, and its Inbox came back without the card. The tab
 * starts over on the second world of the lines, and gives the Inbox back the card with the dismissal over it. So the tap
 * on the card that stands is performed, the question is written again over the new lines and performed, the dismissal
 * stands, nothing is refused, and a new tap and a new question are performed. The tab is reloaded before it meets the box,
 * and the question is still written again, from the device's journal. The scene names no migration, so it stays after the
 * migration is deleted.
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { atTheTerminal, converse, ELSEWHERE, OPEN_PILE, openPanel, PHONE, PILE_STATE, shutPanel, suite, tapped, WRITE_BASE, PICTURES } from "./harness";

const app = await suite("rewritten");

const LEASE = `.inboxpage .proposal.proposal-act-changes[data-conversation="lease"]`;
const OFFLINE = ["/api/", "/events"];

/** `said` asked in the conversation `id`: the composer is empty once the tab has kept the line. */
async function ask(id: string, said: string): Promise<void> {
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 15000 });
  await app.page.type("#compose", said);
  await app.page.click(".composesend");
  await app.page.waitFor(`document.querySelector("#compose")?.value === ""`, { timeout: 8000 });
}

/** What the strip's panel says stands elsewhere, one entry to a row. */
const elsewhere = async (): Promise<string[]> => {
  await openPanel(app.page);
  const rows = await app.page.evaluate<string[]>(`[...document.querySelectorAll("${ELSEWHERE}")].map((r) => r.textContent)`);
  await shutPanel(app.page);
  return rows;
};

/** What the pile says of the lease card: "on its way" until the box has taken the dismissal, and then "Cancelled" with a time. */
const DISMISSED = `(${OPEN_PILE}, [...document.querySelectorAll("[data-pile]")].find((item) => item.textContent.includes("add renewlease"))?.querySelector("${PILE_STATE}")?.textContent)`;

/** The questions the person asked in the conversation on the page. */
const asked = (): Promise<string[]> =>
  app.page.evaluate<string[]>(`[...document.querySelectorAll(".turn-person")].map((t) => t.textContent)`);

const picture = (state: string): Promise<void> => app.page.screenshot(join(PICTURES, `phone-light-rewritten-${state}.png`));

app.scene("a tab holding writes across a rewrite starts over, keeps what stands and gives back what the box lost", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE);
  // World one: a question in the lease card's conversation, so a line rests on the line that names the card.
  await ask("lease", "what did the lease letter say");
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
  await app.page.waitFor(`document.querySelector('${LEASE} .act-dismiss') !== null`, { timeout: 15000 });
  await tapped(app.page, `${LEASE} .act-dismiss`);
  await app.page.waitFor(`document.querySelector('${LEASE} [data-field^=reason]') !== null`, { timeout: 4000 });
  await app.page.type(`${LEASE} [data-field^=reason]`, "old");
  await tapped(app.page, `${LEASE} .act-dismiss.confirming`);
  await ask("lease", "and when is it due");
  await picture("2-held-offline");

  // The box's stores change under the tab, and the tab is reloaded before it reaches the box: the question stays
  // where it was asked, and nothing new is said.
  atTheTerminal(["fixture-rewrite"]);
  await app.page.reload();
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2`, { timeout: 20000 });
  assert.match((await asked()).join(" | "), /and when is it due/);
  await picture("2b-reloaded");
  await app.page.resumeRequests();

  // The question is written again over the new lines and performed: both questions stand in the conversation, and the
  // box answered the second.
  await app.page.navigate(`${WRITE_BASE}/#/secretary/lease`);
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2`, { timeout: 60000 });
  assert.match((await asked()).join(" | "), /and when is it due/);
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 2 && !document.body.innerText.includes("Sending…") && !document.body.innerText.includes("Thinking") && document.body.innerText.split("Nothing has changed").length > 2`, { timeout: 90000 });
  // The first post after the reconnect is answered "not taken yet" and says so for a moment; it goes again once sealed again.
  await app.page.waitFor(`!document.body.innerText.includes("The box has not taken")`, { timeout: 30000 });
  assert.ok(!(await app.page.evaluate<string>("document.body.innerText")).includes("The box refused a line"), "a question written again does not say it was refused");
  await picture("3-after");

  // The box has the lost card again, with the dismissal over it: nothing is refused and nothing waits.
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`document.querySelector(".inboxpage .proposals[data-box='Answered']") !== null`, { timeout: 15000 });
  await app.page.waitFor(`${DISMISSED}?.startsWith("Cancelled")`, { timeout: 90000 });
  assert.deepEqual(await elsewhere(), [], "nothing waits");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${LEASE} .act-dismiss').length`), 0, "the lease card asks for no tap");
  await picture("4-dismissed");

  // The tap on the card that stands was sent as it was.
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${standing}`);
  await app.page.waitFor(`document.querySelector('${card}')?.textContent.includes("Applied: 1 change")`, { timeout: 30000 });

  // A new question and a new tap are performed, as they were before the rewrite.
  await ask("lease", "a new question after the rewrite");
  await app.page.waitFor(`document.querySelectorAll(".turn-person").length === 3`, { timeout: 30000 });
  assert.deepEqual(await elsewhere(), [], "nothing is held back");
  await converse(app.page, WRITE_BASE, "propose an inbox tap test changeset");
  await app.page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 90000 });
  await tapped(app.page, `${card} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
  await tapped(app.page, `${card} .act-confirm.confirming`);
  await app.page.waitFor(`document.querySelector('${card}').textContent.includes("Applied")`, { timeout: 30000 });
  await picture("5-new-writes");
});
