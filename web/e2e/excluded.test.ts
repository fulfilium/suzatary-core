/**
 * A reading is total over what this device holds (Prodrome SPEC law 44): a print this device cannot parse, put into the
 * inbox it keeps as the frames a pull would leave, is left out, and the page draws what it could read and says nothing:
 * Settings names it and why, in a closed list. Copies an earlier build left that do not read are named with the reset that writes over them.
 */

import assert from "node:assert/strict";

import { WRITE_BASE, suite, untilReplica } from "./harness";

const app = await suite("excluded");

// A card as an older schema printed it, `Remember` with no `text`, in the inbox's own prodrome: a print of a
// prodrome the box does not name is dropped at the next pull, and is not this case.
const UNREAD =
  "Change(genesis='GENESIS', deps=(), event=Asked(proposal='p00000000000000000000000000000001', " +
  "at=datetime(2026, 9, 2, 12, 3, 26), actor='assistant', act=Remember(kind='person'), why='her signature says so', " +
  "sources=('mail:a1b2c3d4e5f6',), asked=None, serves=None, spec=None))";

/** The inbox's frames and snapshot this browser keeps, by their keys in the database's `replica` store. */
const INBOX = `IDBKeyRange.bound("inbox/", "inbox/\\uffff")`;

/** Adds a print of `template` to the inbox this browser keeps as a pull that brought it would, and answers its name. */
function hold(template: string): Promise<string> {
  return app.page.evaluate<string>(`(async () => {
    const core = await import("/b/dev/prodrome.js");
    await core.default({ module_or_path: "/b/dev/prodrome_bg.wasm" });
    const held = await (await fetch("/api/stores/inbox/skeleton")).json();
    const genesis = held.nodes.find((n) => n.header.node === "structure" && n.header.kind === "Genesis").hash;
    const literal = ${JSON.stringify(template)}.replace("GENESIS", genesis);
    const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(literal));
    const hash = [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, "0")).join("");
    // The box's skeleton, and one more card whose literal this schema cannot read.
    const node = { hash, parents: [genesis], size: literal.length, header: { node: "asked", proposal: "p00000000000000000000000000000001" } };
    const store = new core.Proposals();
    const piece = store.piece(JSON.stringify({ ...held, heads: { are: "these", heads: [...held.heads.heads, hash] }, nodes: [...held.nodes, node] }), Date.now());
    const landing = store.land();
    const frames = [piece, landing.delta];
    landing.free();
    store.free();
    return new Promise((resolve, reject) => {
      const request = indexedDB.open("suzatary");
      request.onerror = () => reject(request.error);
      request.onsuccess = () => {
        const db = request.result;
        const tx = db.transaction(["replica", "content"], "readwrite");
        tx.objectStore("content").put(literal, hash);
        const replica = tx.objectStore("replica");
        const keys = replica.getAllKeys(${INBOX});
        const snapshot = replica.get("inbox/snapshot");
        tx.oncomplete = () => { db.close(); resolve(hash); };
        tx.onerror = () => reject(tx.error);
        keys.onsuccess = () => snapshot.onsuccess = () => {
          const ats = keys.result.filter((k) => k.startsWith("inbox/log/")).map((k) => Number(k.slice("inbox/log/".length)));
          let at = Math.max(snapshot.result?.through ?? 0, ...ats);
          for (const frame of frames) replica.put(frame, "inbox/log/" + String((at += 1)).padStart(12, "0"));
        };
      };
    });
  })()`);
}

/** Until the inbox this browser keeps holds what a pull landed. */
function untilInbox(): Promise<void> {
  return app.page.waitFor(
    `new Promise((resolve) => {
      const request = indexedDB.open("suzatary");
      request.onerror = () => resolve(false);
      request.onsuccess = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains("replica")) { db.close(); resolve(false); return; }
        const query = db.transaction("replica", "readonly").objectStore("replica").getAllKeys(${INBOX});
        query.onerror = () => { db.close(); resolve(false); };
        query.onsuccess = () => { db.close(); resolve(query.result.length > 0); };
      };
    })`,
    { timeout: 15000 },
  );
}

/**
 * Spoils these rows from a document of the same origin that runs no app, as a broken write or an older build leaves
 * them: a snapshot that does not read (`"unread"`), or one of an earlier form (`"earlier"`).
 */
async function spoil(copies: readonly (readonly [string, string, ("unread" | "earlier")])[]): Promise<void> {
  await app.page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
  await app.page.evaluate(`new Promise((resolve, reject) => {
    const request = indexedDB.open("suzatary");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      const copies = ${JSON.stringify(copies)};
      const tx = db.transaction([...new Set(copies.map(([store]) => store))], "readwrite");
      const snapshot = (bytes) => ({ through: 1, bytes: new Uint8Array(bytes) });
      for (const [store, key, value] of copies) tx.objectStore(store).put(value === "unread" ? snapshot([4, 0, 0, 0, 255, 255, 255, 255]) : snapshot([1, 2, 3, 4, 5]), key);
      tx.oncomplete = () => { db.close(); resolve(true); };
      tx.onerror = () => reject(tx.error);
    };
  })`);
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
}

const HELD = `new Promise((resolve) => {
  const request = indexedDB.open("suzatary");
  request.onerror = () => resolve(null);
  request.onsuccess = () => {
    const query = request.result.transaction("replica", "readonly").objectStore("replica").getAllKeys(${INBOX});
    query.onsuccess = () => resolve({ kept: query.result, hidden: document.getElementById("excluded")?.hidden ?? null, line: document.getElementById("excluded")?.textContent ?? null });
  };
})`;

app.scene("a print this device cannot read is left out, the page draws and says nothing, and Settings names it", async () => {
  await app.open(WRITE_BASE);
  await app.page.evaluate(`location.hash = "#/secretary"`);
  await app.page.waitFor(`document.querySelector(".column.secretarystream:not(.pagewaiting) .streamrounds") !== null`, { timeout: 15000 });
  await untilInbox();
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("excluded").hidden`), true, "nothing is left out yet");

  // Written from a document of the same origin that runs no app, so no pull of the page before can write the row
  // back without the print.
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

// An earlier build's copy of a store the box alone writes goes without a word, since the store is taken again from the box.
app.scene("the line stays open while a reset moves it; a log that does not read is set aside and named, and an earlier build's inbox goes unsaid", async () => {
  await app.open(WRITE_BASE);
  await untilInbox();
  await untilReplica(app.page, "life");
  await spoil([
    ["replica", "chain/life/snapshot", "unread"],
    ["replica", "chain/suzatary/snapshot", "unread"],
    ["replica", "inbox/snapshot", "earlier"],
  ]);
  await app.page.navigate(`${WRITE_BASE}/#/`);
  await app.page.waitFor(`document.querySelector('${row("life")}') !== null && document.querySelector('${row("suzatary")}') !== null`, { timeout: 15000 });
  await app.page.waitFor(`[...document.querySelectorAll('${row("life")}')].some((li) => /set aside/.test(li.textContent))`, { timeout: 15000 });
  await untilInbox();
  // The line opens as the reader left it in the scene before, so it is opened only where it stands shut.
  await app.page.evaluate(`(() => { const d = document.querySelector("#excluded details"); if (!d.open) d.querySelector("summary").click(); })()`);
  await app.page.waitFor(`document.querySelector("#excluded details")?.open === true`, { timeout: 4000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('#excluded li[data-row="store/inbox"]').length`), 0, "the inbox's earlier copy is named nowhere");
  await reset("life");
  await app.page.waitFor(`document.querySelector('${row("life")}') === null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#excluded details").open`), true, "drawn again, the line is as the reader left it");
  await reset("suzatary");
  await app.page.waitFor(`document.querySelector('${row("suzatary")}') === null`, { timeout: 15000 });
  await untilReplica(app.page, "life");
  await untilInbox();
});
