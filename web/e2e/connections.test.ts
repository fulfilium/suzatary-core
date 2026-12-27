/**
 * A connection's cards, on a server started with `--settings --connected calendar`: a link from an origin the calendar
 * may not reach is stored nowhere and travels in the tap's request alone, the card the box files names only the origin,
 * and its Allow writes the origin into the instance file. Remove takes the link out of the instance file and the box
 * stops asking for it, and the secretary, asked to add a calendar, files a Connect card whose tap adds it. A sign-in
 * that ends at the provider is drawn on the Settings page that started it, with nothing pressed; the box reaches no
 * provider here and reads the token answer from the file the scene writes.
 */

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { notInTheClear, suite, trustThisDevice, converse, unfolded } from "./harness";

const app = await suite("connections");

const CONNECT = process.env["E2E_BASE_CONNECT"] ?? "";
const INSTANCE = process.env["E2E_CONNECT_INSTANCE"] ?? "";
const STORE = process.env["E2E_CONNECT_STORE"] ?? "";
const TOKEN = process.env["E2E_CONNECT_TOKEN"] ?? "";

const NAME = "PLUGIN_ICS_HOME";
/** What the card calls the link: the card says a secret in the owner's words, never its name. */
const WORDS = "your Home calendar's secret link";
const ORIGIN = "https://cal.example.test";
const LINK = `${ORIGIN}/private-e2e-9b1c/basic.ics`;

const instance = (): string => readFileSync(INSTANCE, "utf8");
const stored = (): string => (existsSync(STORE) ? readFileSync(STORE, "utf8") : "");

/** The box's own cards stand in one Setup group, whose cards are drawn once it is open. */
const SETUP = ".inboxpage .setupgroup .prosopon-fold";
const openSetup = (): Promise<void> => unfolded(app.page, SETUP);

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
  await app.page.waitFor(`${linkCard} >= 0`, { timeout: 20000 });
  const index = await app.page.evaluate<number>(linkCard);
  const card = `.inboxpage .proposal[data-conversation="setup"][data-proposal="${index}"]`;
  const stopCapture = await app.page.captureNetwork(["/api/"]);
  await app.page.type(`${card} .proposalsecretfield input`, LINK);
  await app.page.click(`${card} .act-store`);
  const grant = '.inboxpage .proposal.proposal-act-grant[data-conversation="setup"]';
  await app.page.waitFor(`document.querySelector('${grant}') !== null`, { timeout: 20000 });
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
  await app.page.waitFor(`document.querySelector('${grant}') === null`, { timeout: 20000 });
  for (let waited = 0; !/"https:\/\/cal\.example\.test"/.test(instance()) && waited < 20000; waited += 250) await new Promise((done) => setTimeout(done, 250));
  assert.match(instance(), /"https:\/\/cal\.example\.test"/, "the tap allowed the origin in the instance file");

  await app.page.navigate(`${CONNECT}/#/inbox`);
  await app.page.reload();
  const removal = '.inboxpage .proposal.proposal-act-disconnect[data-conversation="connect"]';
  await app.page.waitFor(`document.querySelector('${removal} .act-remove') !== null`, { timeout: 20000 });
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
  await app.page.waitFor(`${linkCard} === -1`, { timeout: 20000 });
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
  await app.page.waitFor(asked, { timeout: 20000 });
});

const SENDER = "100000000000";

/** A phone-width picture of one state of connecting something, taken for the gallery (`phone-*` is uploaded). */
const SHOTS = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
const shootFile = async (file: string): Promise<void> => {
  mkdirSync(SHOTS, { recursive: true });
  await app.page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 400))))`);
  await app.page.screenshot(join(SHOTS, file));
};
const shoot = (name: string): Promise<void> => shootFile(`phone-light-${name}.png`);

/** A reply typed in the open conversation and sent. */
const reply = async (text: string): Promise<void> => {
  await app.page.type("#compose", text);
  await app.page.click(".composesend");
};

const PHONE_TOKEN = "e2e-phone-token-4f7a";

/** The app's object and what it told the page, and the box's `push` put in the overview's answer. */
const asPhone = (told: object, push: object, reads = false): string => `
  window.SuzataryShell = { forget() {}, notificationSettings() { window.__opened = true; } };
  sessionStorage.setItem("suzatary.pushtoken.held", ${JSON.stringify(JSON.stringify(told))});
  const real = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const answer = await real(input, init);
    const url = String(input instanceof Request ? input.url : input);
    if (${reads} && answer.ok && url.split("?")[0].endsWith("/me")) return new Response(JSON.stringify({ ...(await answer.json()), actor: null }), { status: answer.status, headers: answer.headers });
    if (!answer.ok || !url.includes("/api/overview")) return answer;
    return new Response(JSON.stringify({ ...(await answer.json()), push: ${JSON.stringify(push)} }), { status: answer.status, headers: answer.headers });
  };
`;

const NOTIFICATIONS = `document.querySelector('.settingsgroup[data-group="notifications"]')`;

app.scene("Settings says in one line whether this phone gets notifications, and the one thing to do", async () => {
  const key = await trustThisDevice(app.page, CONNECT, INSTANCE);
  const sends = { type: "Sends", phones: [{ key, token: createHash("sha256").update(PHONE_TOKEN, "utf8").digest("hex") }] };
  const allowed = { allowed: true, token: { type: "Held", token: PHONE_TOKEN } };
  const awaited = { allowed: true, token: { type: "Awaited" } };
  const barred = { allowed: false, token: { type: "Awaited" } };
  const states: readonly (readonly [string, object, object, string])[] = [
    ["gets", allowed, sends, "This phone gets notifications."],
    ["noplugin", allowed, { type: "NoPlugin" }, "declare the fcm plugin on the box"],
    ["nosender", allowed, { type: "NoSender" }, "the box has no Firebase sender"],
    ["nokey", allowed, { type: "NoKey" }, "cannot read the Firebase key"],
    ["outdated", { allowed: true, pushToken: PHONE_TOKEN }, sends, "Update the app to see"],
    ["refused", barred, sends, "allow them in the phone's settings"],
    ["awaited", awaited, sends, "Google has not given it an address"],
    ["denied", { allowed: true, token: { type: "Denied", e: "no answer in 30 seconds" } }, sends, "Google gave it no address (no answer in 30 seconds)"],
    // A token the page has not reported, which the box is told to leave waiting.
    ["register", { allowed: true, token: { type: "Held", token: `${PHONE_TOKEN}-new` } }, { type: "Sends", phones: [] }, "Registering this phone."],
    ["reads", allowed, sends, "this login only reads"],
    ["untrusted", awaited, sends, "until the box trusts this device"],
    ["cannotsign", awaited, sends, "this device cannot sign"],
  ];
  const shootBoth = async (state: string): Promise<void> => {
    for (const theme of ["light", "dark"] as const) {
      await app.page.colorScheme(theme);
      await shootFile(`phone-${theme}-notify-${state}.png`);
    }
    await app.page.colorScheme("light");
  };
  const asksSwitch = process.env["E2E_ASKS_SWITCH"] ?? "";
  const box = (setting: string): void => writeFileSync(asksSwitch, setting);
  // The tab pulls the box's answer when it hears the network is back.
  const answered = (words: string): Promise<unknown> =>
    app.page.waitFor(`(window.dispatchEvent(new Event("online")), ${NOTIFICATIONS}?.textContent.includes(${JSON.stringify(words)}))`, { timeout: 60000 });
  for (const [state, told, push, words] of states) {
    // The last two states: a key the box does not know, which the next scene's trust takes up, and then none.
    if (state === "untrusted" || state === "cannotsign") {
      await app.page.navigate(`${CONNECT}/manifest.webmanifest`);
      await app.page.evaluate(`new Promise((done) => { indexedDB.deleteDatabase("suzatary-keys").onsuccess = done; })`);
    }
    const noKeys = state === "cannotsign" ? `crypto.subtle.generateKey = () => Promise.reject(new Error("no Ed25519"));` : "";
    box(state === "register" ? "hold" : "");
    const stop = await app.page.beforeEveryDocument(asPhone(told, push, state === "reads") + noKeys);
    await app.page.navigate(`${CONNECT}/#/settings`);
    await app.page.reload();
    await app.page.waitFor(`${NOTIFICATIONS}?.textContent.includes(${JSON.stringify(words)})`, { timeout: 20000 });
    assert.equal(await app.page.evaluate<boolean>(`document.body.textContent.includes("${PHONE_TOKEN}")`), false, "the page never says the token");
    await app.page.evaluate(`${NOTIFICATIONS}.scrollIntoView({ block: "center" })`);
    await shootBoth(state);
    if (state === "refused") {
      await app.page.click(".act-phonesettings");
      await app.page.waitFor(`window.__opened === true`, { timeout: 5000 });
      await shootBoth("tapped");
      // The person allows them and comes back: the app tells the page again.
      await app.page.evaluate(`window.dispatchEvent(new MessageEvent("message", { data: ${JSON.stringify(JSON.stringify(allowed))} }))`);
      await app.page.waitFor(`${NOTIFICATIONS}.textContent.includes("This phone gets notifications.")`, { timeout: 10000 });
      await shootBoth("back");
    }
    if (state === "register") {
      box("refuse The box could not keep this phone's token.");
      await answered("could not keep this phone's token");
      await shootBoth("register-refused");
      box("hold");
      await app.page.click(".act-register");
      await app.page.waitFor(`${NOTIFICATIONS}.textContent.includes("Registering this phone.") && document.querySelector(".act-register") === null`, { timeout: 5000 });
      await shootBoth("register-tapped");
      // The box answers, and this scene's box still says it holds no token.
      box("");
      await answered("register it");
      await shootBoth("register-unheld");
    }
    await stop();
  }
  await app.page.colorScheme("light");
  // A browser is no phone: the group draws no line about one. Then the app on a wide screen.
  await trustThisDevice(app.page, CONNECT, INSTANCE);
  const atNotifications = `new Promise((done) => setTimeout(() => done((${NOTIFICATIONS} ?? document.querySelector(".settingsgroup:last-of-type")).scrollIntoView({ block: "center" })), 1000))`;
  await app.page.evaluate(`sessionStorage.clear()`);
  await app.page.navigate(`${CONNECT}/#/settings`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector(".settingsgroup") !== null`, { timeout: 20000 });
  await app.page.evaluate(atNotifications);
  assert.equal(await app.page.evaluate<boolean>(`document.body.textContent.includes("This phone")`), false, "a browser says nothing");
  await shoot("notify-browser");
  const stop = await app.page.beforeEveryDocument(asPhone(barred, sends));
  await app.page.viewport(1280, 800);
  await app.page.reload();
  await app.page.waitFor(`${NOTIFICATIONS}?.textContent.includes("allow them in the phone's settings")`, { timeout: 20000 });
  await app.page.evaluate(atNotifications);
  await shootFile("wide-light-notify-refused.png");
  await stop();
  await app.page.viewport(390, 844);
});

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
  await shoot("sender-asked");

  await reply("the Firebase number is 12a");
  await app.page.waitFor(`document.body.textContent.includes("That is not a Firebase project number")`, { timeout: 20000 });
  assert.equal(instance().includes("fcm_sender"), false, "a refused number writes nothing");
  await shoot("sender-refused");

  await reply(`the Firebase number is ${SENDER}`);
  const card = `.proposal.proposal-act-connect[data-conversation="${id}"]`;
  await app.page.waitFor(`document.querySelector('${card} .act-connect') !== null`, { timeout: 20000 });
  assert.equal(instance().includes("fcm_sender"), false, "nothing is written before the tap");
  await shoot("sender-card");

  await app.page.click(`${card} .act-connect`);
  await app.page.click(`${card} .act-connect.confirming`);
  await app.page.waitFor(`document.querySelector('.proposal.proposal-acted.proposal-act-connect[data-conversation="${id}"]') !== null`, { timeout: 20000 });
  assert.match(instance(), new RegExp(`fcm_sender = "${SENDER}"`), "the tap wrote the sender");

  await app.page.navigate(`${CONNECT}/#/settings`);
  await app.page.reload();
  const line = `[...document.querySelectorAll('.settingsgroup[data-group="notifications"] .settingsline')].some((l) => l.textContent.includes("${SENDER}"))`;
  await app.page.waitFor(line, { timeout: 20000 });
  await app.page.evaluate(`document.querySelector('.settingsgroup[data-group="notifications"]').scrollIntoView({ block: "start" })`);
  await shoot("sender-done");
  assert.equal(
    await app.page.evaluate<boolean>(`!!document.querySelector('.settingsoffers[data-group="notifications"]')`),
    false,
    "a connected sender is no longer offered",
  );
});

const MAIL = "ada@example.test";

/** A mail account that signs in, in the instance file, with the client its sign-in needs. */
const signsIn = (): void => {
  appendFileSync(INSTANCE, `\n[[mail.accounts]]\nemail = "${MAIL}"\nsubdir = "ada-at-example-test"\nsync = "plugin"\nplugin = "gmail"\ninbox_folders = ["INBOX"]\n`);
  appendFileSync(STORE, "PLUGIN_GMAIL_CLIENT_ID=e2e-client\nPLUGIN_GMAIL_CLIENT_SECRET=e2e-client-secret\n");
};

/** What the provider answers the token request with once the person has said yes there. */
const providerSaysYes = (): void => {
  const claims = btoa(JSON.stringify({ email: MAIL, email_verified: true })).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
  writeFileSync(TOKEN, JSON.stringify({ access_token: "ya29.e2e", refresh_token: "1//e2e", scope: "https://api.example.test/mail", id_token: `x.${claims}.x` }));
};

// The provider calls back while Settings stays open, as it does when the sign-in runs in another tab. No step here
// presses "Show", so an end that waited behind the updates line fails the scene.
app.scene("the end of a sign-in started on Settings is drawn there with nothing pressed, refused and then connected", async () => {
  signsIn();
  await trustThisDevice(app.page, CONNECT, INSTANCE);
  await app.page.colorScheme("light");
  await app.page.navigate(`${CONNECT}/#/settings`);
  const card = ".settingsbody .proposal-act-auth_code";
  const inView = `[...document.querySelectorAll(".settingsbody *")].find((e) => e.childElementCount === 0 && e.textContent.includes("${MAIL}"))`;
  const picture = async (state: string): Promise<void> => {
    await app.page.evaluate(`(() => { ${inView}?.scrollIntoView({ block: "start" }); scrollBy(0, -90); })()`);
    await shoot(`signin-${state}`);
  };
  const link = `${card} a[href^="/api/oauth/consent/"]`;

  /** Starts the sign-in and gives the `state` the provider would call back with. */
  const start = async (): Promise<string> => {
    await app.page.waitFor(`document.querySelector('${card} .act-sign_in') !== null`, { timeout: 30000 });
    await app.page.click(`${card} .act-sign_in`);
    await app.page.click(`${card} .act-sign_in.confirming`);
    await app.page.waitFor(`document.querySelector('${link}') !== null`, { timeout: 30000 });
    const href = await app.page.evaluate<string>(`document.querySelector('${link}').getAttribute("href")`);
    const left = await fetch(`${CONNECT}${href}`, { redirect: "manual" });
    return new URL(left.headers.get("location") ?? "").searchParams.get("state") ?? "";
  };
  const callback = (state: string, answer: Readonly<Record<string, string>>): Promise<Response> =>
    fetch(`${CONNECT}/api/oauth/callback?${new URLSearchParams({ state, ...answer })}`, { redirect: "manual" });

  await app.page.waitFor(`document.querySelector('${card} .act-sign_in') !== null`, { timeout: 30000 });
  await picture("before");
  const first = await start();
  await picture("on-its-way");
  await callback(first, { error: "access_denied" });
  await app.page.waitFor(`document.querySelector('${link}') === null`, { timeout: 20000 });
  await picture("refused");

  const second = await start();
  providerSaysYes();
  await callback(second, { code: "e2e-code" });
  await app.page.waitFor(`document.querySelector('${link}') === null && document.querySelector('${card} .act-sign_in') === null`, { timeout: 20000 });
  await picture("connected");
  assert.match(stored(), /PLUGIN_GMAIL_ACCOUNT=/, "the callback kept the account's grant");
});
