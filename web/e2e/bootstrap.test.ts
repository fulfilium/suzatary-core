/**
 * Connecting the first model is the one step no model guides, so the box files the "Connect a model" card itself; the
 * server runs with `--model unanswered` and a fake `claude` on its `PATH`, so no real sign-in is ever reached. The
 * scene proves the code typed into the code card travels in the tap's request alone, and the token in no request or
 * response.
 */

import assert from "node:assert/strict";

import { notInTheClear, suite, trustThisDevice } from "./harness";

const app = await suite("bootstrap");

const BOOTSTRAP = process.env["E2E_BASE_BOOTSTRAP"] ?? "";
const INSTANCE = process.env["E2E_BOOTSTRAP_INSTANCE"];

/** What the fake `claude` accepts, and the token it prints for it: never a real one. */
const CODE = "e2e-code#e2e-state";
const TOKEN = "sk-ant-oat01-E2Efake-token-never-real";

const connect = '.settingsbody .proposal.proposal-act-sign_in[data-conversation="setup"]';
const code = '.settingsbody .proposal.proposal-act-sign_in_code[data-conversation="setup"]';

/** The condition, after pressing the updates line's Show if it stands: the box's own filings wait behind it. */
const showing = (condition: string): string =>
  `([...document.querySelectorAll("#toast .toastact")].find((b) => b.textContent === "Show")?.click(), ${condition})`;

app.scene("with no model answering, Settings connects one by signing in", async () => {
  await trustThisDevice(app.page, BOOTSTRAP, INSTANCE);
  await app.page.navigate(`${BOOTSTRAP}/#/settings`);
  // The card draws before the page knows this device may act, and its button once it does. The box filed it, so it
  // is another writer's reading, held behind the updates line until Show is pressed.
  await app.page.waitFor(showing(`document.querySelector('${connect} .act-connect') !== null`), { timeout: 15000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector(".settingsunanswered").textContent`),
    /No model answers/,
  );
  assert.match(
    await app.page.evaluate<string>(`document.querySelector('${connect} .proposaltag').textContent`),
    /^App$/,
    "the box filed it, with no model asked",
  );

  await app.page.click(`${connect} .act-connect`);
  await app.page.click(`${connect} .act-connect.confirming`);
  // The code card is filed by the box once the sign-in has begun: another writer's reading again.
  await app.page.waitFor(showing(`document.querySelector('${code} .proposallink') !== null`), { timeout: 30000 });
  assert.match(
    await app.page.evaluate<string>(`document.querySelector('${code} .proposallink').getAttribute("href")`),
    /^https:\/\/claude\.com\/cai\/oauth\/authorize\?/,
    "the button opens the link the CLI drew",
  );

  const stopCapture = await app.page.captureNetwork(["/api/"]);
  await app.page.type(`${code} .proposalsecretfield input`, CODE);
  await app.page.click(`${code} .act-finish`);
  await app.page.waitFor(showing(`document.querySelector(".settingsunanswered") === null`), { timeout: 30000 });

  const traffic = await stopCapture();
  notInTheClear(traffic, CODE)
  for (const exchange of traffic) {
    assert.equal(exchange.requestBody.includes(TOKEN), false, `a request carried the token: ${exchange.url}`);
    assert.equal(exchange.responseBody.includes(TOKEN), false, `a response carried the token: ${exchange.url}`);
    assert.equal(exchange.responseBody.includes(CODE), false, `a response carried the code: ${exchange.url}`);
  }
  const pageText = await app.page.evaluate<string>(`document.body.textContent`);
  assert.equal(pageText.includes(CODE) || pageText.includes(TOKEN), false, "neither reached the page");
});
