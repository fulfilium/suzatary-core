/**
 * A trusted device that holds an answer it could not make says so to the box: the report is signed by the device key,
 * the box joins it into the sources' health, and Settings draws one line for the device, in the box's words and with
 * none of the device's. A report of zeros ends the line. The device's own decision journal is not built yet, so the
 * report is posted as the worker would send it from that journal.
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
    `${SIGNED_POST}("/api/devices/report", JSON.stringify(${JSON.stringify({ build, at: "2026-12-14T06:10:00.000", holding, unmade: entries })})).then((r) => r.status)`,
  );

const line = (key: string): string => `.settingsline[data-line="device:${key}"]`;

app.scene("a held unmade decision reaches the sources' health, and a report of zeros ends it", async () => {
  const key = await app.trust();
  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`document.querySelector(".settingsline") !== null`, { timeout: 15000 });
  assert.equal(await post({ ...ZEROS, unmade: 3 }, [unmade]), 204);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('${line(key)}') !== null`, { timeout: 15000 });
  const said = await app.page.evaluate<string>(`document.querySelector('${line(key)}').textContent`);
  assert.match(said, /2\.1\.499 \(abcd123\): 3 answers it could not make since 2026-12-14 05:50 UTC: the Inbox store: the inbox does not read: object 9f2c/);

  assert.equal(await post(ZEROS, []), 204);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('.settingsline[data-line="build"]') !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${line(key)}') === null`), true, "a device that holds nothing has no line");
});
