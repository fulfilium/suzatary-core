/**
 * A reading is total over what this device holds (Prodrome SPEC law 44): a print this device cannot parse, put into the
 * things it keeps for the Inbox, is left out, and the page draws what it could read and says nothing:
 * Settings names it and why, in a closed list. Copies an earlier build left that do not read are named with the reset that writes over them.
 */

import assert from "node:assert/strict";

import { WRITE_BASE, suite, untilReplica } from "./harness";

const app = await suite("excluded");

// A card as an older schema printed it, `Remember` with no `text`, in the Inbox's own prodrome: one of
// another prodrome is not the Inbox's to name.
const UNREAD =
  "Change(genesis='GENESIS', deps=(), event=Asked(proposal='p00000000000000000000000000000001', " +
  "at=datetime(2026, 9, 2, 12, 3, 26), actor='assistant', act=Remember(kind='person'), why='her signature says so', " +
  "sources=('mail:a1b2c3d4e5f6',), asked=None, serves=None, spec=None))";

/** Runs `body` over what this browser keeps for the Inbox, in the library's form: `things` at `[mark, name, place]`. */
const over = (body: string): string => `(async () => {
  const got = (request) => new Promise((resolve, reject) => { request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error); });
  if (!(await indexedDB.databases()).some(({ name }) => name === "kept inbox")) return false;
  const db = await got(indexedDB.open("kept inbox"));
  try { ${body} } finally { db.close(); }
})()`;

/** Adds a print of `template` to it, and answers the print's name. */
function hold(template: string): Promise<string> {
  return app.page.evaluate<string>(over(`
    const text = new TextDecoder();
    const things = await got(db.transaction("things").objectStore("things").getAll());
    const genesis = things.find((thing) => thing instanceof Uint8Array && text.decode(thing).startsWith("Genesis("));
    const digest = async (bytes) => new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const hex = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
    const print = new TextEncoder().encode(${JSON.stringify(template)}.replace("GENESIS", hex(await digest(genesis))));
    const name = await digest(print);
    const key = btoa(String.fromCharCode(...name));
    const mark = await got(db.transaction("mark").objectStore("mark").get("set"));
    const tx = db.transaction(["things", "mark"], "readwrite");
    tx.objectStore("things").put(print, [mark, key, 0]);
    tx.objectStore("mark").put(true, [mark, key, key]);
    await new Promise((resolve, reject) => { tx.oncomplete = resolve; tx.onerror = () => reject(tx.error); });
    return hex(name);`));
}

/** Until this browser keeps something of the Inbox. */
function untilInbox(): Promise<void> {
  return app.page.waitFor(over(`return (await got(db.transaction("things").objectStore("things").count())) > 0;`), { timeout: 15000 });
}

/**
 * Spoils these rows from a document of the same origin that runs no app, as a broken write or an older build leaves
 * them.
 */
async function spoil(copies: readonly (readonly [string, string])[]): Promise<void> {
  await app.page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
  await app.page.evaluate(`new Promise((resolve, reject) => {
    const request = indexedDB.open("suzatary");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      const copies = ${JSON.stringify(copies)};
      const tx = db.transaction([...new Set(copies.map(([store]) => store))], "readwrite");
      const snapshot = { through: 1, bytes: new Uint8Array([4, 0, 0, 0, 255, 255, 255, 255]) };
      for (const [store, key] of copies) tx.objectStore(store).put(snapshot, key);
      tx.oncomplete = () => { db.close(); resolve(true); };
      tx.onerror = () => reject(tx.error);
    };
  })`);
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
}

const HELD = over(`
  const line = document.getElementById("excluded");
  return { kept: await got(db.transaction("things").objectStore("things").count()), hidden: line?.hidden ?? null, line: line?.textContent ?? null };`);

app.scene("a print this device cannot read is left out, the page draws and says nothing, and Settings names it", async () => {
  await app.open(WRITE_BASE);
  await app.page.evaluate(`location.hash = "#/secretary"`);
  await app.page.waitFor(`document.querySelector(".column.secretarystream:not(.pagewaiting) .streamrounds") !== null`, { timeout: 15000 });
  await untilInbox();
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("excluded").hidden`), true, "nothing is left out yet");

  // Written from a document of the same origin that runs no app: the page reads what is kept as it opens.
  await app.page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
  const name = await hold(UNREAD);
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
  await app.page.waitFor(`document.querySelector(".column.secretarystream:not(.pagewaiting) .streamrounds") !== null`, { timeout: 15000 });
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".secretarystream .problem").length`),
    0,
    "the page drew what it could read",
  );
  await app.page.evaluate(`location.hash = "#/settings?at=device"`);
  await app.page.waitFor(`document.querySelector(".settingsleftout li") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".settingsleftout").open`), false, "the names wait for who asks");
  const named = await app.page.evaluate<string>(`document.querySelector(".settingsleftout li").textContent`);
  assert.ok(named.startsWith(name), `Settings names it, got ${named}`);
  assert.match(named, /failed to parse: Asked\.act: Remember\(\.\.\.\) is missing text/);
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("excluded").hidden`), true, "no page says it");
}, HELD);

const row = (copy: string): string => `#excluded li[data-row="store/chain/${copy}"]`;

// The reset asks first: the question stands in the row, and the second press is the act.
const reset = async (copy: string): Promise<void> => {
  await app.page.click(`${row(copy)} button`);
  await app.page.waitFor(`document.querySelector('${row(copy)} .confirming') !== null`, { timeout: 4000 });
  await app.page.click(`${row(copy)} .confirming`);
};

app.scene("the line stays open while a reset moves it; a log that does not read is set aside and named", async () => {
  await app.open(WRITE_BASE);
  await untilInbox();
  await untilReplica(app.page, "life");
  await spoil([
    ["replica", "chain/life/snapshot"],
    ["replica", "chain/suzatary/snapshot"],
  ]);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(`document.querySelector('${row("life")}') !== null && document.querySelector('${row("suzatary")}') !== null`, { timeout: 15000 });
  await app.page.waitFor(`[...document.querySelectorAll('${row("life")}')].some((li) => /set aside/.test(li.textContent))`, { timeout: 15000 });
  await untilInbox();
  // The line opens as the reader left it in the scene before, so it is opened only where it stands shut.
  await app.page.evaluate(`(() => { const d = document.querySelector("#excluded details"); if (!d.open) d.querySelector("summary").click(); })()`);
  await app.page.waitFor(`document.querySelector("#excluded details")?.open === true`, { timeout: 4000 });
  await reset("life");
  await app.page.waitFor(`document.querySelector('${row("life")}') === null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#excluded details").open`), true, "drawn again, the line is as the reader left it");
  await reset("suzatary");
  await app.page.waitFor(`document.querySelector('${row("suzatary")}') === null`, { timeout: 15000 });
  await untilReplica(app.page, "life");
  await untilInbox();
});
