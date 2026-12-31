/**
 * A connection's health and its links, on a server started with `--settings`: a link from an
 * origin the calendar may not reach gets its Allow card inside the link's own card, and allowing it stores the link
 * pasted once, checked at the tap, whose unreachable host the line names in words. A calendar added to the instance
 * file by hand is drawn with no restart or reload.
 */

import assert from "node:assert/strict";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { letIn, notInTheClear, PICTURES, suite, trustThisDevice } from "./harness";

const app = await suite("links");

const LINKS = process.env["E2E_BASE_LINKS"] ?? "";
const INSTANCE = process.env["E2E_LINKS_INSTANCE"] ?? "";
const STORE = process.env["E2E_LINKS_STORE"] ?? "";

/** Served from an origin the fixture's calendar may not reach, at a host that does not resolve. */
const LINK = "https://cal.example.test/private-links-4d2e/basic.ics";

const stored = (): string => (existsSync(STORE) ? readFileSync(STORE, "utf8") : "");

const line = (key: string): string => `.settingsline[data-line="${key}"]`;
const work = line("credential:ics/work");
const linkCard = `${work} .proposal.proposal-act-secret`;
const allow = `${linkCard} .proposalallow .proposal.proposal-act-grant`;

async function openSettings(waitFor: string): Promise<void> {
  await app.page.navigate(`${LINKS}/#/settings`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('${waitFor}') !== null`, { timeout: 20000 });
}

const text = (selector: string): Promise<string> => app.page.evaluate<string>(`document.querySelector('${selector}')?.textContent ?? ""`);

/** A picture for the gallery, `top` under the header. The suite's window is already the phone's. */
async function shot(name: string, top: string): Promise<void> {
  await app.page.evaluate(`(() => { const e = document.querySelector('${top}'); e.style.scrollMarginTop = "3rem"; e.scrollIntoView({ block: "start" }); })()`);
  await app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 150))))`);
  await app.page.screenshot(join(PICTURES, `phone-light-allow-${name}.png`));
}

// The second half edits the instance file, which the box answers by filing its cards again, so it follows the first in one scene.
app.scene("a link from a new origin is allowed on its own card, sent once, and checked at the tap; a calendar added to the instance file by hand is drawn with no restart", async () => {
  await trustThisDevice(app.page, LINKS, INSTANCE);
  await openSettings(`${linkCard} .proposalsecretfield input`);

  const stopCapture = await app.page.captureNetwork(["/api/"]);
  await app.page.type(`${linkCard} .proposalsecretfield input`, LINK);
  await app.page.click(`${linkCard} .act-store`);
  await app.page.waitFor(`document.querySelector('${allow} .act-allow') !== null`, { timeout: 20000 });
  assert.match(await text(`${linkCard} .proposaloutcome`), /first allow https:\/\/cal\.example\.test/, "the refusal is a step");
  assert.match(await text(allow), /https:\/\/cal\.example\.test/, "the Allow card names the origin");
  await shot("refused", `${linkCard} .proposaloutcome`);
  const details = `${allow} .proposaldetails .prosopon-fold`;
  await app.page.click(details);
  await app.page.waitFor(`document.querySelector('${details}').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
  await shot("details", allow);
  await app.page.click(details);
  await app.page.waitFor(`document.querySelector('${details}').getAttribute("aria-expanded") === "false"`, { timeout: 4000 });
  assert.equal(stored().includes(LINK), false, "nothing is stored before the origin is allowed");

  await app.page.click(`${allow} .act-allow`);
  await app.page.click(`${allow} .act-allow.confirming`);
  // The tab sends the link it kept with the Allow: no second paste.
  await app.page.waitFor(`document.querySelector('${work} .settingshealth')?.textContent.includes("could not be reached") === true`, {
    timeout: 30000,
  });
  const traffic = await stopCapture();
  assert.equal(stored().includes(LINK), true, "the link pasted once is stored");
  assert.match(readFileSync(INSTANCE, "utf8"), /"https:\/\/cal\.example\.test"/, "the origin is allowed in the instance file");
  notInTheClear(traffic, LINK)
  for (const exchange of traffic) assert.equal(exchange.responseBody.includes("private-links-4d2e"), false, `a response carried the link: ${exchange.url}`);

  // Checked at the tap, not at the timer: unreachable, in the owner's words, and asked for again on its line.
  const health = await text(`${work} .settingshealth`);
  assert.match(health, /its address could not be reached/, health);
  assert.equal(/\blost\b/.test(health), false, health);
  await app.page.waitFor(`document.querySelector('${linkCard}.proposal-standing .proposalsecretfield input') !== null`, { timeout: 20000 });

  await openSettings(work);
  const home = line("credential:ics/home");
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${home}') === null`), true);
  const declared = readFileSync(INSTANCE, "utf8");
  const one = `credentials = ["PLUGIN_ICS_WORK"]`;
  assert.ok(declared.includes(one), "the fixture declares its calendar inline");
  writeFileSync(INSTANCE, declared.replace(one, `credentials = ["PLUGIN_ICS_WORK", "PLUGIN_ICS_HOME"]`));
  await app.page.waitFor(letIn(`document.querySelector('${home} .proposal.proposal-act-secret') !== null`), { timeout: 30000 });
  assert.equal(await text(`${home} h3`), "Your Home calendar");
});
