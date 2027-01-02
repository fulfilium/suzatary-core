/**
 * Settings as what is connected, on `--settings` servers whose model token and calendar link are declared over an
 * isolated `secretspec` store each, never this box's `pass`: only what is connected is drawn, no key name reaches the
 * page, the overview's answer or a card's row, a read-only login sees no control, and storing the failing calendar's
 * link heals its line with the value in the tap's request alone. A key revoked at the terminal is answered with the
 * wipe, which the next load finishes if a reload cut it short, and its node reads nothing until it is admitted again.
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { HERE, atTheBox, atTheTerminal, BASE, holdBoxSecrets, PHONE, notInTheClear, suite, WRITE_BASE, PICTURES } from "./harness";

const app = await suite("overview");

/** What the fixture declares and nothing stores, named once by `fixture.rs`; never drawn on a line. */
const NAMES = ["CLAUDE_CODE_OAUTH_TOKEN", "PLUGIN_ICS_WORK"];
/** What the owner reads instead of the link's name: the template's label for it. */
const LINK_LABEL = "your Work calendar's secret link";

/** The storage's record of a wipe begun and not ended (`web/src/app/wipe.ts`). */
const WIPING = "suzatary.wiping";

/** A fixture value — never a real one. */
const FIXTURE_VALUE = "https://calendar.example.test/private-fixture/basic.ics";

const calendarLine = '.settingsline[data-line="credential:ics/work"]';
const boxCard = `${calendarLine} .proposal.proposal-act-secret[data-conversation="setup"]`;

// The page draws from the overview first and each line's cards once they arrive: a scene reads both.
async function openSettings(base: string): Promise<void> {
  await app.page.navigate(`${base}/#/settings`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('${calendarLine}') !== null`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector(".settingscards") === null`, { timeout: 15000 });
}


app.scene("only what is connected is drawn, grouped, and no line names a key", async () => {
  await openSettings(BASE);
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll(".settingsbody h2")].map((h) => h.textContent)`),
    ["Models", "Mail", "Calendar", "Storage", "Other connections", "This box"],
    "a group nothing is connected to has no heading; the fixture's fcm table is a sink no template owns, so it is an other connection",
  );
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll(".settingsoffers h3")].map((h) => h.textContent)`),
    ["Mail", "Calendar", "Drive", "Notifications"],
    "every group the box can add to is offered, in the overview's order; Notifications because the fixture declares an fcm table",
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${calendarLine} h3').textContent`),
    "Your Work calendar",
    "a link is named by what its plugin does, with what the owner calls it",
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('.settingsline[data-line="plugin:fcm"] h3').textContent`),
    "Notifications on your phone",
    "a sink is named by what it does, and never by its table",
  );
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('.settingsline[data-line="plugin:fcm"] .settingshealth').textContent`),
    "Ready. No delivery is recorded yet.",
    "a failure from a day the sink was run as a source is not the sink's",
  );
  const said = await app.page.evaluate<string>(`document.body.textContent`);
  const answered = await app.page.evaluate<string>(`fetch("/api/overview").then((r) => r.text())`);
  // Every card the page draws, as the box answers its row: the act a secret card carries is in words too.
  const rows = await app.page.evaluate<string>(
    `Promise.all([...document.querySelectorAll(".settingsline .proposal")].map((c) =>
      fetch("/api/secretary/drawn?of=" + c.dataset.conversation + ":" + c.dataset.proposal).then((r) => r.text()))).then((rs) => rs.join("\\n"))`,
  );
  assert.match(rows, /"kind":"secret"/, "the page draws a secret card");
  for (const name of NAMES) {
    assert.equal(said.includes(name), false, `${name} is drawn on the page`);
    assert.equal(answered.includes(name), false, `${name} is in the overview's answer`);
    assert.equal(rows.includes(name), false, `${name} is in a card's row`);
  }
  assert.deepEqual(
    await app.page.evaluate<string[]>(
      `[...document.querySelectorAll('.settingsline[data-group="models"] h3')].map((h) => h.textContent)`,
    ),
    ["Chat, reviews and titles", "Compactor"],
    "the Models group lists which Claude model each job runs, and nothing to choose",
  );
  assert.match(
    await app.page.evaluate<string>(`document.querySelector('.settingsline[data-line="job:Chat, reviews and titles"] .settingshealth').textContent`),
    /^Answered /,
    "the model's line stands as its calls answered",
  );
});

app.scene("a terminal's command is folded behind its line, and the page names no path on the box", async () => {
  await openSettings(BASE);
  const repository = '.settingsline[data-line="repository"]';
  assert.match(
    await app.page.evaluate<string>(`document.querySelector('${repository} .settingshealth').textContent`),
    /^Set up at a terminal on the box: /,
    "the line says why in words",
  );
  assert.deepEqual(
    await app.page.evaluate<[boolean, string]>(
      `(() => { const d = document.querySelector('${repository} details.settingsatbox'); return [d.open, d.querySelector("summary").textContent] })()`,
    ),
    [false, "How to set this up at the box"],
    "the command waits, folded",
  );
  const shown = await app.page.evaluate<string>(
    `[...document.querySelectorAll(".settingsbody .settingsline")].map((l) => [...l.children].filter((c) => !c.matches("details")).map((c) => c.textContent).join(" ")).join("\\n")`,
  );
  assert.equal(/remote add|auth login|\/srv\/|\/tmp\/|\/home\//.test(shown), false, shown);
  const height = await app.page.evaluate<number>(`document.documentElement.scrollHeight`);
  await app.page.viewport(PHONE[0], height);
  await app.page.waitFor(`window.innerHeight === ${height}`);
  for (const theme of ["light", "dark"] as const) {
    await app.page.colorScheme(theme);
    await app.page.screenshot(join(PICTURES, `settings-390-${theme}.png`));
  }
  await app.page.colorScheme(null);
  await app.page.viewport(PHONE[0], PHONE[1]);
});

app.scene("a read-only login sees the lines and the cards, and no control", async () => {
  await openSettings(BASE);
  await app.page.waitFor(`document.querySelector(".settingshere h2")?.textContent === "This device"`);
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".settingsdevice").textContent`),
    /Rendered text kept here: \d+\.\d MB of 20\.0 MB .*Storage is|This browser cannot/,
  );
  await app.page.waitFor(`document.querySelector('${boxCard}') !== null`, { timeout: 15000 });
  assert.match(await app.page.evaluate<string>(`document.querySelector('${boxCard} .proposalact').textContent`), new RegExp(LINK_LABEL));
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector('${boxCard} .readonly') !== null`));
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".act-ask") === null`), true, "no Ask");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".settingspage input").length`), 0, "no field");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".settingspage button:not(.prosopon-fold, .settingschoices *)").length`), 0, "no button but this device's own choices");
});

app.scene("a calendar that lost its link draws its fix card, storing it heals the line without returning it, and the answered card names the link, never the value", async () => {
  await openSettings(WRITE_BASE);
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector('${calendarLine}.settingsline-failing') !== null`), "it starts failing");
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('${calendarLine} .settingshealth').textContent`),
    `Needs ${LINK_LABEL}.`,
  );
  await app.page.waitFor(`document.querySelector('${boxCard}') !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector('${boxCard} .proposaltag').textContent`), "Setup");
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector(".act-ask") !== null`), "a writer is offered Ask");

  const stopCapture = await app.page.captureNetwork(["/api/stores/inbox/letters", "/api/overview"]);
  await app.page.type(`${boxCard} .proposalsecretfield input`, FIXTURE_VALUE);
  // The box holds the tap before it performs it, and the page reads the overview in between: the reading that shows
  // the write as taken comes first, and the one with its result is still the person's own.
  const release = holdBoxSecrets();
  try {
    const tapped = await app.page.evaluate<number>(`performance.now()`);
    await app.page.click(`${boxCard} .act-store`);
    // The tap leaves after its Undo window. The box then has it, which the page's read of what waits on the person
    // shows, and the overview read after that one holds the write and no result of it.
    await app.page.waitFor(
      `(() => { const all = performance.getEntriesByType("resource");
        const taken = all.find((e) => e.startTime > ${tapped} && e.name.endsWith("/api/waiting"));
        return taken !== undefined && all.some((e) => e.startTime > taken.startTime && e.name.endsWith("/api/overview") && e.responseEnd > 0); })()`,
      { timeout: 15000 },
    );
  } finally {
    release();
  }
  await app.page.waitFor(`document.querySelector('${calendarLine}:not(.settingsline-failing)') !== null`, { timeout: 15000 });
  assert.match(await app.page.evaluate<string>(`document.querySelector('${calendarLine} .settingshealth').textContent`), /^Synced /);

  // ⚠️ NOT ONLY THE DOM: the one object the tab posts holds the value sealed to the card's key; no request holds it in the clear, and no response does.
  const traffic = await stopCapture();
  notInTheClear(traffic, FIXTURE_VALUE)
  for (const exchange of traffic) assert.equal(exchange.responseBody.includes(FIXTURE_VALUE), false, `a response carried the value: ${exchange.url}`);
  assert.equal((await app.page.evaluate<string>(`document.body.textContent`)).includes(FIXTURE_VALUE), false, "the value never reached the page");

  // The card is answered once, so its conversation page is read in the scene that answered it. It is over there:
  // one line, which says how it ended and opens to the card.
  await app.page.navigate(`${WRITE_BASE}/#/secretary/setup`);
  await app.page.waitFor(
    `[...document.querySelectorAll(".cardline .prosopon-unfolds-fact")].some((node) => node.textContent.includes(${JSON.stringify(`stored ${LINK_LABEL}`)}))`,
    { timeout: 15000 },
  );
  await app.page.click(".cardline .prosopon-unfolds-title");
  await app.page.waitFor(
    `[...document.querySelectorAll(".proposal.proposal-acted .proposaloutcome")].some((node) => node.textContent.includes(${JSON.stringify(`stored ${LINK_LABEL}`)}))`,
    { timeout: 15000 },
  );
  const outcome = await app.page.evaluate<string>(
    `[...document.querySelectorAll(".proposal.proposal-acted .proposaloutcome")].map((node) => node.textContent).join(" ")`,
  );
  assert.match(outcome, new RegExp(`stored ${LINK_LABEL}`), `the outcome, in the box's words: ${outcome}`);
  assert.equal((await app.page.evaluate<string>(`document.body.textContent`)).includes(FIXTURE_VALUE), false, "never the value");
});

// A tap on the catalog opens a conversation of its own already begun on that template.
app.scene("Settings offers each account the box can connect, and a tap begins its setup conversation", async () => {
  await app.page.viewport(PHONE[0], PHONE[1]);
  await openSettings(WRITE_BASE);
  const bridge = `.settingsoffered .settingsoffers[data-group="mail"] .settingsoffer-bridge`;
  await app.page.waitFor(`document.querySelector('${bridge}') !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".settingsoffered h2").textContent`), "Connect an account");
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector('.settingsoffers[data-group="mail"] button').textContent`),
    "A Proton Mail account",
    "a Proton Mail account comes first under Mail",
  );
  assert.ok(
    await app.page.evaluate<boolean>(`document.querySelector('${bridge}').getBoundingClientRect().bottom <= window.innerHeight`),
    "it is on the first screen at phone width",
  );
  await app.page.click(bridge);
  await app.page.waitFor(`${HERE}.startsWith("#/secretary/") && !${HERE}.startsWith("#/secretary/setup")`, { timeout: 15000 });
  const opening = "Connect a Proton Mail account. First, run one command at a terminal on the box";
  await app.page.waitFor(`document.body.textContent.includes(${JSON.stringify(opening)})`, { timeout: 15000 });
  assert.ok(await app.page.evaluate<boolean>(`document.querySelector("#compose") !== null`), "the reply it asks for is typed here");
});

// It revokes this browser's key and ends by trusting the new one, so a scene that writes after it signs with a trusted key.
app.scene("a key revoked at the terminal is answered with the wipe, and the device deletes what it holds", async () => {
  const key = await app.trust();
  const shown = `(document.querySelector(".settingskey")?.getAttribute("data-key") ?? "")`;
  // The section is read again as the replica learns the key's standing, so it is waited for, never opened again.
  await openSettings(WRITE_BASE);
  await app.page.waitFor(`${shown} === ${JSON.stringify(key)}`, { timeout: 15000 });

  // A second tab hears nothing from the box (a held stream takes none of the host's six connections), so it learns of
  // the wipe by the first tab's mark alone and must wipe too, never writing the revoked device's replica back.
  const other = await app.tab();
  await other.holdRequests(["/events", "/stream"]);
  await other.navigate(`${WRITE_BASE}/#/settings`);
  await other.waitFor(`${shown} === ${JSON.stringify(key)}`, { timeout: 15000 });
  const otherOrigin = await other.evaluate<number>(`performance.timeOrigin`);
  const deaf = await other.holdRequests(["/api/"]);

  // This browser's own key revoked: its next signed request, the reload's, is answered with the wipe, which reloads the
  // page once more as a new device. Its node was refused with the key, so the new key reads nothing, the widget's fold
  // included, until the node is admitted at the terminal.
  await app.page.evaluate(`localStorage.setItem("suzatary.e2e.kept", "1")`);
  const said = atTheBox(["device", "revoke", key]);
  await app.page.reload();
  await other.waitFor(`performance.timeOrigin !== ${otherOrigin} && document.readyState === "complete"`, { timeout: 15000 });
  await deaf();
  await other.close();
  await app.page.waitFor(`document.body.textContent.includes("revoked at the box")`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string | null>(`localStorage.getItem("suzatary.e2e.kept")`), null, "its storage went with it");
  assert.equal(await app.page.evaluate<number>(`fetch("/api/fold?limit=5").then((r) => r.status)`), 403, said);
  const [node] = atTheBox(["device", "nodes"]).trim().split("\t");
  atTheBox(["device", "admit", node ?? ""]);
  await app.page.reload();
  await app.page.waitFor(`/^[0-9a-f]{64}$/.test(${shown}) && ${shown} !== ${JSON.stringify(key)}`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector(".settingskey").textContent.includes("not trusted yet")`, { timeout: 15000 });

  // Trusted at the terminal while the page stays open: the box moves first and the replica takes the key's object after,
  // and the section says so when the replica does, with no reload.
  const fresh = await app.page.evaluate<string>(shown);
  const origin = await app.page.evaluate<number>(`performance.timeOrigin`);
  atTheTerminal(["device", "trust", fresh]);
  await app.page.waitFor(`document.querySelector(".settingskey").textContent.includes("which the chain trusts")`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<number>(`performance.timeOrigin`), origin, "the page was not loaded again");

  // A wipe a reload cut short leaves its mark, and the next load finishes it before it signs anything: the key it had
  // goes with the storage.
  const cut = await app.page.evaluate<string>(shown);
  await app.page.evaluate(`localStorage.setItem("suzatary.e2e.kept", "1"), localStorage.setItem(${JSON.stringify(WIPING)}, "1")`);
  await app.page.reload();
  await app.page.waitFor(`/^[0-9a-f]{64}$/.test(${shown}) && ![${JSON.stringify(key)}, ${JSON.stringify(cut)}].includes(${shown})`, { timeout: 15000 });
  assert.deepEqual(
    await app.page.evaluate<(string | null)[]>(`["suzatary.e2e.kept", ${JSON.stringify(WIPING)}].map((k) => localStorage.getItem(k))`),
    [null, null],
    "the storage went, mark and all",
  );
  atTheTerminal(["device", "trust", await app.page.evaluate<string>(shown)]);
});
