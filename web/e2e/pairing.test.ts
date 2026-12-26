/**
 * A browser whose key nobody trusted sees This device first in Settings, is sent there from its own card, and types
 * the code `suzatary device pair` printed: a wrong code is refused with the tries left, and the right one trusts this
 * device even when its answer is lost, since the page draws trusted from the chain's `KeyAdded`. The card leaves the
 * Inbox, and the code then trusts nothing else but the same key asking again. A key trusted at the terminal instead
 * leaves no card behind either.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { atTheTerminal, pairAtTheBox, PHONE, SIGNED_POST, suite, unfolded, WRITE_BASE } from "./harness";

const app = await suite("pairing", PHONE);

const toast = `document.querySelector("#toast:not([hidden])")?.textContent ?? ""`;
const keyLine = `document.querySelector(".settingskey")?.textContent ?? ""`;

// A key nobody trusted in this browser's place, as "Use a new key on this device" makes one: its public half.
const untrustedKey = async (): Promise<string> => {
  await app.page.navigate(`${WRITE_BASE}/manifest.webmanifest`);
  return app.page.evaluate<string>(`(async () => {
    const request = (r) => new Promise((ok, no) => { r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
    const opening = indexedDB.open("suzatary-keys", 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore("keys");
    const db = await request(opening);
    const pair = await crypto.subtle.generateKey({ name: "Ed25519" }, false, ["sign", "verify"]);
    const raw = new Uint8Array(await crypto.subtle.exportKey("raw", pair.publicKey));
    const key = { public: Array.from(raw, (b) => b.toString(16).padStart(2, "0")).join(""), key: pair.privateKey };
    await request(db.transaction("keys", "readwrite").objectStore("keys").put(key, "device"));
    db.close();
    return key.public;
  })()`);
};

app.scene("an untrusted device is trusted with the code from the box, its card leaves, and the code works once", async () => {
  const key = await untrustedKey();

  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`(${keyLine}).includes("is not trusted yet")`, { timeout: 20000 });
  assert.equal(
    await app.page.evaluate<boolean>(`(() => { const here = document.querySelector(".settingshere"), ask = document.querySelector(".settingsask"); return here !== null && ask !== null && (here.compareDocumentPosition(ask) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0 })()`),
    true,
    "This device stands before everything else while it is untrusted",
  );

  await app.page.click(".settingshere .act-asktrust");
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await unfolded(app.page, ".inboxpage .setupgroup .prosopon-fold");
  await unfolded(app.page, ".inboxpage .proposal-act-device .proposaldetails .prosopon-fold");
  const mine = `[...document.querySelectorAll(".proposal-act-device.proposal-standing")].find((c) => c.textContent.includes(${JSON.stringify(key)}))`;
  await app.page.waitFor(`(${mine}) !== undefined`, { timeout: 20000 });
  assert.match(await app.page.evaluate<string>(`${mine}.querySelector(".readonly").textContent`), /^This device is not trusted yet\. Trust it →$/);
  assert.equal(await app.page.evaluate<string>(`${mine}.querySelector(".readonly a").getAttribute("href")`), "#/settings?at=device");

  const code = pairAtTheBox();
  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`document.querySelector(".settingshere .act-pair") !== null`, { timeout: 20000 });
  await app.page.click(".settingshere .act-pair");
  await app.page.waitFor(`document.querySelector(".settingshere #device") !== null`);
  await app.page.type(".settingshere #device", code === "ZZZZ-ZZZZ" ? "XXXX-XXXX" : "ZZZZ-ZZZZ");
  await app.page.click(".settingshere .act-paircode");
  await app.page.waitFor(`(document.querySelector(".settingshere .prosopon-field-said")?.textContent ?? "").includes("4 tries left")`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<string>(toast), "", "a wrong code is said under its field, not in a toast");
  const shots = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
  mkdirSync(shots, { recursive: true });
  await app.page.screenshot(join(shots, "phone-light-settings-code-refused.png"));

  await app.page.evaluate(`(() => { const f = document.querySelector(".settingshere #device"); f.value = ""; f.dispatchEvent(new Event("input")); return true })()`);
  await app.page.waitFor(`document.querySelector(".settingshere .prosopon-field-said") === null`, { timeout: 4000 });
  await app.page.type(".settingshere #device", code.toLowerCase());
  // The box takes the code and its answer is lost: the page goes on from the chain, and nothing it asked is left standing.
  await app.page.loseResponses(["/api/devices/ask"]);
  await app.page.click(".settingshere .act-paircode");
  await app.page.waitFor(`(${keyLine}).includes("which the chain trusts")`, { timeout: 30000 });
  await app.page.waitFor(`document.querySelector(".settingshere .settingsasked, .settingshere .act-askagain") === null`);
  await app.page.resumeRequests();

  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(
    `[...document.querySelectorAll(".proposal-act-device.proposal-standing")].every((c) => !c.textContent.includes(${JSON.stringify(key)}))`,
    { timeout: 20000 },
  );

  const again = await app.page.evaluate<{ status: number; trusted: string }>(
    `${SIGNED_POST}("/api/devices/ask", JSON.stringify({ code: ${JSON.stringify(code)} })).then(async (r) => ({ status: r.status, trusted: (await r.json()).trusted }))`,
  );
  // A lost answer is asked again by the same key, and the box answers it as trusted.
  assert.equal(again.status, 200);
  assert.equal(again.trusted, key);
});

app.scene("a key trusted at the terminal leaves no card waiting in the Inbox", async () => {
  const key = await untrustedKey();
  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`document.querySelector(".settingshere .act-asktrust") !== null`, { timeout: 20000 });
  await app.page.click(".settingshere .act-asktrust");
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await unfolded(app.page, ".inboxpage .setupgroup .prosopon-fold");
  await unfolded(app.page, ".inboxpage .proposal-act-device .proposaldetails .prosopon-fold");
  const standing = `[...document.querySelectorAll(".proposal-act-device.proposal-standing")].some((c) => c.textContent.includes(${JSON.stringify(key)}))`;
  await app.page.waitFor(standing, { timeout: 20000 });
  assert.match(atTheTerminal(["device", "trust", key]), /withdrew its card in the Inbox/);
  await app.page.navigate(`${WRITE_BASE}/#/inbox`);
  await app.page.waitFor(`!(${standing})`, { timeout: 20000 });
});

app.scene("Trust it → on Settings brings the device controls into view with focus on the first one", async () => {
  await untrustedKey();
  const trustIt = ".settingspage .act-trustit";
  await app.page.navigate(`${WRITE_BASE}/#/settings`);
  await app.page.waitFor(`(${keyLine}).includes("is not trusted yet")`, { timeout: 20000 });
  // The calendar's setup card says the key is untrusted instead of offering its tap.
  await app.page.waitFor(`document.querySelector('${trustIt}') !== null`, { timeout: 20000 });
  await app.page.evaluate(`document.querySelector('${trustIt}').scrollIntoView({ block: "center" })`);
  await app.page.click(trustIt);
  await app.page.waitFor(`location.hash === "#/settings?at=device"`);
  await app.page.waitFor(`document.activeElement?.matches(".settingshere .act-pair") === true`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<boolean>(`(() => { const r = document.activeElement.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight })()`),
    true,
    "the focused control is in sight",
  );
});
