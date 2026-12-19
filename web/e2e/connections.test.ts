/**
 * A connection's cards, on a server started with `--settings --connected calendar`: a link from an origin the calendar
 * may not reach is stored nowhere and travels in the tap's request alone, the card the box files names only the origin,
 * and its Allow writes the origin into the instance file. Remove takes the link out of the instance file and the box
 * stops asking for it, and the secretary, asked to add a calendar, files a Connect card whose tap adds it.
 */

import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { notInTheClear, suite, trustThisDevice, converse, unfolded } from "./harness";

const app = await suite("connections");

const CONNECT = process.env["E2E_BASE_CONNECT"] ?? "";
const INSTANCE = process.env["E2E_CONNECT_INSTANCE"] ?? "";
const STORE = process.env["E2E_CONNECT_STORE"] ?? "";

const NAME = "PLUGIN_ICS_HOME";
/** What the card calls the link: the card says a secret in the owner's words, never its name. */
const WORDS = "your Home calendar's secret link";
const ORIGIN = "https://cal.example.test";
const LINK = `${ORIGIN}/private-e2e-9b1c/basic.ics`;

const instance = (): string => readFileSync(INSTANCE, "utf8");
const stored = (): string => (existsSync(STORE) ? readFileSync(STORE, "utf8") : "");

/** The box's own cards stand in one Setup group, whose cards are drawn once it is open. */
const SETUP = ".inboxpage .setupgroup .fold";
const openSetup = (): Promise<void> => unfolded(app.page, SETUP);

/** The condition, after pressing the updates line's Show if it stands: the box's own filings wait behind it. */
const showing = (condition: string): string =>
  `([...document.querySelectorAll("#toast .toastact")].find((b) => b.textContent === "Show")?.click(), ${condition})`;

/** The box's open card asking for the calendar's link, by its index, or -1 while there is none. */
const linkCard = `[...document.querySelectorAll('.inboxpage .proposal.proposal-act-secret[data-conversation="setup"]')]
  .filter(card => (card.textContent ?? '').includes("${WORDS}"))
  .map(card => Number(card.getAttribute('data-proposal')))
  .concat([-1])[0]`;

// Both halves read the one calendar the box was started with, which the removal takes away, so they are one scene.
app.scene("a link from an origin the calendar may not reach is stored nowhere and asks to allow the origin; removing the calendar then takes its link out of the instance file", async () => {
  await trustThisDevice(app.page, CONNECT, INSTANCE);
  await app.page.navigate(`${CONNECT}/#/inbox`);
  await openSetup();
  await app.page.waitFor(showing(`${linkCard} >= 0`), { timeout: 20000 });
  const index = await app.page.evaluate<number>(linkCard);
  const card = `.inboxpage .proposal[data-conversation="setup"][data-proposal="${index}"]`;
  const stopCapture = await app.page.captureNetwork(["/api/"]);
  await app.page.type(`${card} .proposalsecretfield input`, LINK);
  await app.page.click(`${card} .act-store`);
  const grant = '.inboxpage .proposal.proposal-act-grant[data-conversation="setup"]';
  // The box files the grant card after the store: another writer's reading, held behind the updates line until Show.
  await app.page.waitFor(showing(`document.querySelector('${grant}') !== null`), { timeout: 20000 });
  const traffic = await stopCapture();

  notInTheClear(traffic, LINK)
  for (const exchange of traffic) {
    assert.equal(exchange.responseBody.includes("private-e2e-9b1c"), false, `a response carried the link: ${exchange.url}`);
  }
  assert.equal(stored().includes(LINK), false, "nothing was stored");
  const said = await app.page.evaluate<string>(`document.querySelector('${grant}').textContent`);
  assert.match(said, /https:\/\/cal\.example\.test/, "the card names the origin");
  assert.equal(said.includes("private-e2e-9b1c"), false, "and never the link");
  assert.equal(instance().includes(`"${ORIGIN}"`), false, "nothing was allowed before the tap");

  await app.page.click(`${grant} .act-allow`);
  await app.page.click(`${grant} .act-allow.confirming`);
  // The card leaves at the tap; the box allows the origin after it.
  await app.page.waitFor(showing(`document.querySelector('${grant}') === null`), { timeout: 20000 });
  for (let waited = 0; !/"https:\/\/cal\.example\.test"/.test(instance()) && waited < 20000; waited += 250) await new Promise((done) => setTimeout(done, 250));
  assert.match(instance(), /"https:\/\/cal\.example\.test"/, "the tap allowed the origin in the instance file");

  await app.page.navigate(`${CONNECT}/#/inbox`);
  await app.page.reload();
  const removal = '.inboxpage .proposal.proposal-act-disconnect[data-conversation="connect"]';
  await app.page.waitFor(showing(`document.querySelector('${removal} .act-remove') !== null`), { timeout: 20000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector('${removal}').textContent`),
    /todos, cards and conversations/,
    "the card says what stays",
  );
  await app.page.click(`${removal} .act-remove`);
  await app.page.click(`${removal} .act-remove.confirming`);
  await app.page.waitFor(`document.querySelector('${removal}') === null`, { timeout: 20000 });
  for (let waited = 0; instance().includes(NAME) && waited < 20000; waited += 250) await new Promise((done) => setTimeout(done, 250));
  assert.equal(instance().includes(NAME), false, "the link's table is gone");

  await app.page.reload();
  await app.page.waitFor(`document.querySelector('.inboxpage') !== null`, { timeout: 20000 });
  await app.page.waitFor(showing(`${linkCard} === -1`), { timeout: 20000 });
});

// The secretary files a Connect card from the box's catalog, and once its tap writes the calendar the box asks for its link.
app.scene("asked to add a calendar, the secretary files a Connect card whose tap adds it", async () => {
  await trustThisDevice(app.page, CONNECT, INSTANCE);
  const id = await converse(app.page, CONNECT, "connect my Family calendar", "Setup");
  const card = `.proposal.proposal-act-connect[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-connect') !== null`, { timeout: 20000 });
  assert.equal(instance().includes("PLUGIN_ICS_FAMILY"), false, "nothing is written before the tap");

  await app.page.click(`${card} .act-connect`);
  await app.page.click(`${card} .act-connect.confirming`);
  await app.page.waitFor(`document.querySelector('.proposal.proposal-acted.proposal-act-connect[data-conversation="${id}"]') !== null`, { timeout: 20000 });
  assert.match(instance(), /PLUGIN_ICS_FAMILY/, "the tap wrote the calendar");

  await app.page.navigate(`${CONNECT}/#/inbox`);
  await app.page.reload();
  const asked = `[...document.querySelectorAll('.inboxpage .proposal.proposal-act-secret[data-conversation="setup"]')]
    .some(card => (card.textContent ?? '').includes("your Family calendar's secret link"))`;
  await openSetup();
  await app.page.waitFor(showing(asked), { timeout: 20000 });
});

const SENDER = "100000000000";

/** A phone-width picture of one state of connecting the Firebase sender, taken for the gallery (`phone-*` is uploaded). */
const SHOTS = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
const shoot = async (state: string): Promise<void> => {
  mkdirSync(SHOTS, { recursive: true });
  await app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 400))))`);
  await app.page.screenshot(join(SHOTS, `phone-light-sender-${state}.png`));
};

/** A reply typed in the open conversation and sent. */
const reply = async (text: string): Promise<void> => {
  await app.page.type("#compose", text);
  await app.page.click(".composesend");
};

// The tap on the offer asks for the number in a conversation, a reply that is no number is refused in words, and a
// number files a Connect card whose tap writes `[notify] fcm_sender`; Settings then draws the sender.
app.scene("the Firebase sender is asked for, refused when it is no number, connected by a tap, and drawn", async () => {
  await trustThisDevice(app.page, CONNECT, INSTANCE);
  await app.page.colorScheme("light");
  await app.page.navigate(`${CONNECT}/#/settings`);
  const offer = '.settingsoffered .settingsoffers[data-group="notifications"] .settingsoffer-fcm-sender';
  await app.page.waitFor(`document.querySelector('${offer}') !== null`, { timeout: 20000 });
  await app.page.click(offer);
  await app.page.waitFor(`location.hash.startsWith("#/secretary/") && !location.hash.startsWith("#/secretary/setup")`, { timeout: 15000 });
  const opening = "Connect the Firebase sender the Android app registers with.";
  await app.page.waitFor(`document.body.textContent.includes(${JSON.stringify(opening)})`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  const id = await app.page.evaluate<string>(`location.hash.slice("#/secretary/".length).split("?")[0]`);
  await shoot("asked");

  await reply("the Firebase number is 12a");
  await app.page.waitFor(`document.body.textContent.includes("That is not a Firebase project number")`, { timeout: 20000 });
  assert.equal(instance().includes("fcm_sender"), false, "a refused number writes nothing");
  await shoot("refused");

  await reply(`the Firebase number is ${SENDER}`);
  const card = `.proposal.proposal-act-connect[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-connect') !== null`, { timeout: 20000 });
  assert.equal(instance().includes("fcm_sender"), false, "nothing is written before the tap");
  await shoot("card");

  await app.page.click(`${card} .act-connect`);
  await app.page.click(`${card} .act-connect.confirming`);
  await app.page.waitFor(`document.querySelector('.proposal.proposal-acted.proposal-act-connect[data-conversation="${id}"]') !== null`, { timeout: 20000 });
  assert.match(instance(), new RegExp(`fcm_sender = "${SENDER}"`), "the tap wrote the sender");

  await app.page.navigate(`${CONNECT}/#/settings`);
  await app.page.reload();
  const line = `[...document.querySelectorAll('.settingsgroup[data-group="notifications"] .settingsline')].some((l) => l.textContent.includes("${SENDER}"))`;
  await app.page.waitFor(line, { timeout: 20000 });
  await app.page.evaluate(`document.querySelector('.settingsgroup[data-group="notifications"]').scrollIntoView({ block: "start" })`);
  await shoot("done");
  assert.equal(
    await app.page.evaluate<boolean>(`!!document.querySelector('.settingsoffers[data-group="notifications"]')`),
    false,
    "a connected sender is no longer offered",
  );
});
