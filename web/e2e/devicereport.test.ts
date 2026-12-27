/**
 * A trusted device that holds an answer it could not make says so to the box: the report is signed by the device key,
 * the box joins it into the sources' health, and Settings draws one line for the device, in the box's words and with
 * none of the device's. A report of zeros ends the line. The report is posted as the worker sends it from the journal
 * (`decisions.unmade`).
 */

import assert from "node:assert/strict";

import { PHONE, SIGNED_POST, suite, WRITE_BASE } from "./harness";

const app = await suite("devicereport", PHONE);

const ZEROS = { kept: 0, unmade: 0, spelled: 0, signed: 0, sent: 0, awaiting_trust: 0 };
const build = { version: "2.1.499", build: "abcd123" };
const unmade = {
  class: "unreadable",
  store: "inbox",
  since: "2026-12-14T05:50:00.000",
  tries: 4,
  error: "the inbox does not read: object 9f2c",
};

const post = (holding: object, entries: readonly object[]): Promise<number> =>
  app.page.evaluate<number>(
    `${SIGNED_POST}("/api/devices/report", JSON.stringify(${JSON.stringify({ build, app: { type: "Browser" }, at: "2026-12-14T06:10:00.000", holding, unmade: entries })})).then((r) => r.status)`,
  );

const line = (key: string): string => `.settingsline[data-line="device:${key}"]`;

app.scene("a held unmade decision reaches the sources' health, and a report of zeros ends it", async () => {
  const key = await app.trust();
  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`document.querySelector(".settingsline") !== null`, { timeout: 15000 });
  // The worker's own report of zeros goes with the page's first reads; this one comes after it.
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 1500))`);
  assert.equal(await post({ ...ZEROS, unmade: 3 }, [unmade]), 204);
  await app.page.waitFor(`document.querySelector('${line(key)}') !== null`, { timeout: 15000 });
  const said = await app.page.evaluate<string>(`document.querySelector('${line(key)}').textContent`);
  assert.match(said, /2\.1\.499 \(abcd123\): 3 answers it could not make, the oldest since 2026-12-14 05:50 UTC: the Inbox store: the inbox does not read: object 9f2c/);

  assert.equal(await post({ ...ZEROS, unmade: 1 }, [{ ...unmade, store: { chain: "life" }, error: "no parent" }]), 204);
  await app.page.waitFor(`document.querySelector('${line(key)}').textContent.includes("05:50 UTC: My todos: no parent")`, { timeout: 15000 });

  assert.equal(await post(ZEROS, []), 204);
  await app.page.waitFor(`document.querySelector('${line(key)}') === null`, { timeout: 15000 });
});
