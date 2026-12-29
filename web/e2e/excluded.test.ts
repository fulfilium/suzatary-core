/**
 * A reading is total over what this device holds (Prodrome SPEC law 44): a print this device cannot parse, put into the
 * things it keeps for the Inbox, is left out, and the page draws what it could read and says nothing:
 * Settings names it and why, in a closed list. Copies an earlier build left that do not read are named with the reset that writes over them.
 */

import assert from "node:assert/strict";

import { NEWS, newsSays, openPanel, panelRow, rowAct, WRITE_BASE, suite, untilReplica } from "./harness";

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
  return { kept: await got(db.transaction("things").objectStore("things").count()), strip: document.querySelector("${NEWS}")?.textContent ?? null };`);

app.scene("a print this device cannot read is left out, the page draws and says nothing, and Settings names it", async () => {
  await app.open(WRITE_BASE);
  await app.page.evaluate(`location.hash = "#/secretary"`);
  await app.page.waitFor(`document.querySelector(".column.secretarystream:not(.pagewaiting) .streamrounds") !== null`, { timeout: 15000 });
  await untilInbox();
  assert.equal(await app.page.evaluate<boolean>(newsSays("left out")), false, "nothing is left out yet");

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
  assert.equal(await app.page.evaluate<boolean>(newsSays("left out")), false, "no page says it");
}, HELD);

// The reset asks first: the question stands in the row's place, and the second press is the act.
const reset = async (row: string): Promise<void> => {
  await rowAct(app.page, row, "Reset this copy from the box");
  await app.page.waitFor(`${panelRow("Reset this copy from the box?")} != null`, { timeout: 4000 });
  await rowAct(app.page, "Reset this copy from the box?", "Reset this copy");
};

const SETTLED_ROWS = `[...document.querySelectorAll("#strip .elsewhere.settled")].filter((r) => r.textContent.includes("Nothing is left out here now.")).length`;

app.scene("the panel stays open while a reset settles its row; a log that does not read is set aside and named", async () => {
  await app.open(WRITE_BASE);
  await untilInbox();
  await untilReplica(app.page, "life");
  await spoil([
    ["replica", "chain/life/snapshot"],
    ["replica", "chain/suzatary/snapshot"],
  ]);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(newsSays("2 changes left out"), { timeout: 15000 });
  await untilInbox();
  await openPanel(app.page);
  const rows = await app.page.evaluate<string[]>(`[...document.querySelectorAll("#strip .elsewhere .elsewherewords")].map((r) => r.textContent)`);
  const aside = rows.filter((said) => said.includes("set aside"));
  assert.equal(aside.length, 2, `each todo store is named, and nothing else: ${JSON.stringify(rows)}`);
  await reset(aside[0]!);
  await app.page.waitFor(`${SETTLED_ROWS} === 1`, { timeout: 15000 });
  await reset(aside[1]!);
  await app.page.waitFor(`${SETTLED_ROWS} === 2 && !(${newsSays("left out")})`, { timeout: 15000 });
  await untilReplica(app.page, "life");
  await untilInbox();
});
