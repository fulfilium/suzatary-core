/**
 * What every browser test needs: a browser, the fixture servers' addresses, and a screenshot when a scene fails.
 * One browser per file: node's test runner gives each file its own process, so each file has its own profile and its
 * own `localStorage`, which the local-first tests depend on.
 */

import assert from "node:assert/strict";
import { after } from "node:test";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { execFile, execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { basename, join, normalize } from "node:path";

import type { Browser, Conditions, Journal, Page } from "./cdp";
import { HERE, SCROLLER, WAIT_MS, launch } from "./cdp";
import { BASELINE_MS } from "./budget";
import { dealer } from "./slice";
import type { Fulfillment } from "../src/wire/generated/wire";
import * as box from "../src/wire/box";
import http from "../src/wire/http";
import site from "../src/app/site";
import stay from "../src/prosopon/stay";

// The Typst module's name in the build under test, which names it by its bytes (`site.manifest.content`).
export const TYPST_MODULE: string = (() => {
  const named = readdirSync("web/dist").find((f) => site.byContent(f)?.plain === "typeset_bg.wasm");
  if (named === undefined) throw new Error("web/dist holds no Typst module named by its bytes — run scripts/build-web.sh");
  return named;
})();

export function required(name: string): string {
  const value = process.env[name];
  if (value === undefined || value === "") {
    throw new Error(`${name} is unset — these tests are run by scripts/web-e2e.sh, which starts the servers`);
  }
  return value;
}

/** The middle of the runs, the lower of the two where their count is even: always a run that happened. */
export const median = (xs: readonly number[]): number => [...xs].sort((a, b) => a - b)[Math.floor((xs.length - 1) / 2)] ?? NaN;

/** The read side, gated to a viewer who is not an actor, so its chain cannot change. */
export const BASE = required("E2E_BASE");

/** The same viewer over a deployment with a triage card waiting (§10.6), since `BASE`'s empty Inbox is a claim too. */
export const PROPOSED_BASE = required("E2E_BASE_PROPOSED");

/** The write side: its own chain, so a write in one file is never a missing card in another. */
export const WRITE_BASE = required("E2E_BASE_WRITE");

/**
 * The headers a write from a page carries, as the app's own door sends them, as a JavaScript object literal; a spec
 * spells no write header of its own (`web-static.sh`), so a contract the box raises reaches every scene at once.
 */
http.speak(box.dialect);
export const WRITE_HEADERS = JSON.stringify(http.actRequest(null).headers);

const SHOTS = process.env["SUZATARY_E2E_SHOTS"] ?? join(tmpdir(), "suzatary-e2e-shots");

/** Phone, under the 62rem breakpoint, so `#/todo/<id>` is a pushed screen. */
export const PHONE: readonly [number, number] = [390, 844];

/** Desktop, above 62rem: the same hash is the list with the detail pane. */
export const DESKTOP: readonly [number, number] = [1280, 800];

/** The audit's wide window: a desk's browser with room for the list, the todo and the secretary at once. */
export const WIDE: readonly [number, number] = [1440, 900];

/** Lighthouse's Fast 4G (165 ms a request, about 1.0 MB/s down and 170 KB/s up): what a phone on a tailnet relay gets
 * on a good day, applied to a page and its workers (`Page.network`). */
export const FAST_4G: Conditions = { offline: false, latency: 60 * 2.75, downloadThroughput: (9_000_000 / 8) * 0.9, uploadThroughput: (1_500_000 / 8) * 0.9 };

/** A middle width: a small laptop, where the list, the todo and an open panel are tightest. */
export const MIDDLE: readonly [number, number] = [1100, 800];

export interface Suite {
  readonly page: Page;
  /** Another tab of this suite's browser, at the suite's phone size. */
  tab: () => Promise<Page>;
  /** Register one test. The name is also the screenshot's, on failure; `probe`, a page expression, is what the
   * failure also writes down of the state the scene was about. `stop` aborts when the scene runs past its time: a body
   * whose steps must be undone (a todo marked done, a card tapped) checks it between steps, never inside one. */
  scene: (name: string, body: (stop: AbortSignal) => Promise<void>, probe?: string) => void;
  /** One test over a world that holds real words: a failure keeps no picture, page or trace, and its error is what the
   * body threw, so the body's own words must name no page text. */
  bare: (name: string, body: () => Promise<void>) => void;
  /** The page's journal from the first call on, for this file; a failure writes it beside the picture. */
  journal: () => Promise<Journal>;
  /** Load the app at a hash and wait until it has drawn cards. */
  open: (base: string, hash?: string) => Promise<void>;
  /** This browser's key trusted on the writer's server, once per suite: what `open` does first there. */
  trust: () => Promise<string>;
  /** Resize, and wait for the tiles to be arranged again for the room it leaves. */
  resize: (size: readonly [number, number]) => Promise<void>;
}

/**
 * `$SUZATARY_E2E_SHUFFLE`, the seed `scripts/web-e2e.sh` already shuffles the files by: set, each file also runs its
 * scenes in the order the seed gives that file, to find a scene that reads what an earlier one left.
 */
const SHUFFLE = process.env["SUZATARY_E2E_SHUFFLE"] ?? "";

/** `items` in an order fixed by `seed` alone (a Fisher–Yates shuffle over mulberry32, seeded by the seed's FNV-1a hash). */
export function shuffled<T>(items: readonly T[], seed: string): T[] {
  let state = 2166136261;
  for (const ch of seed) state = Math.imul(state ^ ch.charCodeAt(0), 16777619) >>> 0;
  const next = (): number => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const out = [...items];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1));
    [out[i], out[j]] = [out[j] as T, out[i] as T];
  }
  return out;
}

export const FORGET_DESK = `try { localStorage.removeItem("suzatary.ui.desk/") } catch {}`;
/** The tab's session storage emptied and the desk the device keeps forgotten, so no draft and no open page of an earlier document is read; a blank page has none. */
export const NEW_DESK = `${FORGET_DESK}; try { sessionStorage.clear() } catch {}`;
/** The page left for a blank one and its desk forgotten: a page goes on running behind the one in view, and the next one opened stands alone. */
export const nothingOpen = async (page: Page): Promise<void> => {
  await page.evaluate(FORGET_DESK);
  await page.navigate("about:blank");
};

const slug = (name: string): string => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/**
 * ⚠️ The server is up before it is serving: on a shared runner a page can reach the app before axum has answered
 * anything, so each file asks the tip and then the fold from node first, once per base. A fold fetched here is evidence
 * the box can answer, never that the app drew it.
 */
const answering = new Map<string, Promise<void>>();

async function reachable(url: string, until: number): Promise<void> {
  let last = "never asked";
  while (Date.now() < until) {
    try {
      const response = await fetch(url);
      if (response.ok) {
        // An unread body holds the socket.
        await response.text();
        return;
      }
      last = `HTTP ${response.status}`;
    } catch (error: unknown) {
      last = error instanceof Error ? error.message : String(error);
    }
    await new Promise((done) => setTimeout(done, 100));
  }
  throw new Error(`${url} never answered within ${WAIT_MS}ms — last: ${last}`);
}

function serving(base: string): Promise<void> {
  const known = answering.get(base);
  if (known !== undefined) return known;
  const asked = (async (): Promise<void> => {
    const until = Date.now() + WAIT_MS;
    await reachable(`${base}/api/tip`, until);
    await reachable(`${base}/api/fold`, until);
  })();
  answering.set(base, asked);
  return asked;
}

/**
 * This browser's device key, trusted at the box's terminal (SPEC law 42): minted in the page as
 * `web/src/stores/signer.ts` mints it (non-extractable, the same database), its public half registered by
 * `suzatary device trust`.
 */
export async function trustThisDevice(page: Page, base: string, instance?: string): Promise<string> {
  // A file of the origin, not the app: the key is trusted before the app's first pull.
  await page.navigate(`${base}/manifest.webmanifest`);
  const key = await page.evaluate<string>(`(async () => {
    const request = (r) => new Promise((ok, no) => { r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
    const opening = indexedDB.open("suzatary-keys", 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore("keys");
    const db = await request(opening);
    const held = await request(db.transaction("keys", "readonly").objectStore("keys").get("device"));
    if (held !== undefined) { db.close(); return held.public; }
    const pair = await crypto.subtle.generateKey({ name: "Ed25519" }, false, ["sign", "verify"]);
    const raw = new Uint8Array(await crypto.subtle.exportKey("raw", pair.publicKey));
    const key = { public: Array.from(raw, (b) => b.toString(16).padStart(2, "0")).join(""), key: pair.privateKey };
    await request(db.transaction("keys", "readwrite").objectStore("keys").put(key, "device"));
    db.close();
    return key.public;
  })()`);
  atTheTerminal(["device", "trust", key], instance);
  return key;
}

/**
 * A write as the app sends it (`web/src/wire/http.ts`), stamped, named by its content and signed by this browser's
 * device key: an expression of a function of the path and the body's text, answering the `fetch`'s promise.
 */
/**
 * A value typed into a card is sealed in the tab: no request and no answer heard while it was tapped holds it, and the
 * letter that carried the tap is among them. `app/cli/tests/secretary.rs` pins that the stored tap holds it only sealed.
 */
export function notInTheClear(traffic: readonly { url: string; requestBody: string; responseBody: string }[], value: string): void {
  assert.ok(traffic.some(({ url, requestBody }) => url.endsWith("/api/stores/inbox/letters") && requestBody !== ""), "the tap was heard on its way");
  assert.deepEqual(
    traffic.filter((exchange) => exchange.requestBody.includes(value) || exchange.responseBody.includes(value)).map((exchange) => exchange.url),
    [],
    "a request or an answer carried the value in the clear",
  );
}

export const SIGNED_POST = `(async (path, body) => {
  const request = (r) => new Promise((ok, no) => { r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  const opening = indexedDB.open("suzatary-keys", 1);
  opening.onupgradeneeded = () => opening.result.createObjectStore("keys");
  const db = await request(opening);
  const held = await request(db.transaction("keys", "readonly").objectStore("keys").get("device"));
  db.close();
  const hex = (bytes) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
  const text = (t) => new TextEncoder().encode(t);
  const sha256 = async (t) => hex(await crypto.subtle.digest("SHA-256", text(t)));
  const at = new Date().toISOString();
  const nonce = hex(crypto.getRandomValues(new Uint8Array(16)).buffer);
  const signed = held === undefined ? {} : {
    "X-Suzatary-At": at,
    "X-Suzatary-Nonce": nonce,
    "X-Suzatary-Key": held.public,
    "X-Suzatary-Signature": hex(await crypto.subtle.sign({ name: "Ed25519" }, held.key, text("prodrome object " +
      await sha256("suzatary request\\nPOST " + path + "\\n" + at + "\\n" + nonce + "\\n" + await sha256(body) + "\\n" + held.public)))),
  };
  return fetch(path, { method: "POST", headers: { ...${WRITE_HEADERS}, ...signed }, body });
})`;

/**
 * A new conversation opened as a tab opens one, through the app's own core module and this device's key, since no
 * route opens a conversation; the expression answers the new conversation's id.
 */
export const opened = (title: string): string => `(async (title) => {
  // The build's files sit beside its app, which the page preloaded.
  const app = [...document.querySelectorAll("link[rel=modulepreload]")].map((l) => l.href).find((h) => h.endsWith("/app.js"));
  const core = await import(new URL("prodrome.js", app ?? document.baseURI).href);
  // The page starts the glue's one initialisation on its own; a second one would replace its instance and strand every
  // object made on it. The glue holds an instance once that initialisation ends, and Lines is constructible only then.
  const initialised = () => { try { new core.Lines().free(); return true; } catch { return false; } };
  while (!initialised()) await new Promise(requestAnimationFrame);
  const lines = new core.Lines();
  let since = "";
  for (;;) {
    const piece = await (await fetch("/api/stores/lines/skeleton?since=" + since)).json();
    lines.piece(JSON.stringify(piece), JSON.stringify(piece.keys), Date.now());
    if (piece.rest === 0) break;
    since = piece.frontier.digest;
  }
  lines.land().free();
  const me = await (await fetch("/api/me")).json();
  const at = new Date().toISOString().slice(0, 23);
  const sealed = lines.seal(JSON.stringify({ at, actor: me.actor, type: "Line", line: { type: "Open", title } }), crypto.getRandomValues(new Uint8Array(32)));
  if (sealed.type === "Unheld") throw new Error(sealed.why);
  lines.take_own(new TextDecoder().decode(lines.writing(sealed, "[]")));
  const conversation = lines.line_of(JSON.parse(sealed.names)[0]);
  sealed.free();
  const [[line]] = JSON.parse(lines.unsent());
  const request = (r) => new Promise((ok, no) => { r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  const db = await request(indexedDB.open("suzatary-keys", 1));
  const key = await request(db.transaction("keys", "readonly").objectStore("keys").get("device"));
  db.close();
  const hex = (bytes) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
  const signature = hex(await crypto.subtle.sign({ name: "Ed25519" }, key.key, new TextEncoder().encode("prodrome object " + line.hash)));
  const signed = JSON.parse(core.signed(line.hash, key.public, signature));
  const body = JSON.stringify({ objects: [line.literal, signed.text], since: "", keys: { [line.hash]: line.keys } });
  const answer = await (await ${SIGNED_POST}("/api/stores/lines/objects", body)).json();
  if (!answer.adopted.includes(line.hash)) throw new Error("the box did not take the opening: " + JSON.stringify(answer));
  return conversation;
})(${JSON.stringify(title)})`;

/**
 * A fold drawn open, since a shut fold draws none of its body. A press flips the fold and the page draws the flip a
 * moment later, so each drawn fold is pressed once: a second press while the first is still on its way shuts it again.
 */
export async function unfolded(page: Page, fold: string, timeout = 20000): Promise<void> {
  await page.waitFor(
    `(() => {
      const f = document.querySelector(${JSON.stringify(fold)});
      if (f === null) return false;
      if (f.getAttribute("aria-expanded") === "true") return true;
      const pressed = (window.__e2ePressed ??= new WeakSet());
      if (!pressed.has(f)) { pressed.add(f); f.click(); }
      return false;
    })()`,
    { timeout },
  );
}

/**
 * A conversation of this scene's own on `base`: opened from the page, the way a tab opens one, so a question a scene
 * asks in it is the newest turn of that conversation alone and never of `default`. The page lands on `default` first,
 * since the bare `#/secretary` forwards itself before `page.navigate` sees it and the core is loaded there.
 */
export async function freshConversation(page: Page, base: string, title = "Untitled"): Promise<string> {
  await page.navigate(`${base}/#/secretary/default`);
  await page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 });
  return page.evaluate<string>(opened(title));
}

/** What presses a control: `tapped` where the press is under test, a bare click where it only sets a scene up. */
export type Press = (page: Page, selector: string) => Promise<void>;

/** `said` asked in a fresh conversation of `base`; the page is on it with the question sent, and its id answers. */
export async function converse(page: Page, base: string, said: string, title = "Untitled", press: Press = tapped): Promise<string> {
  const id = await freshConversation(page, base, title);
  await page.navigate(`${base}/#/secretary/${id}`);
  await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  await page.type("#compose", said);
  await press(page, ".composesend");
  // The composer empties once the tab has kept the line: a person leaves the page after that, and a reload before it can lose the line.
  await page.waitFor(`document.querySelector("#compose")?.value === ""`, { timeout: 8000 });
  return id;
}

/** The titles of the two rows `longRow` leaves in the writer's list: one long in every word, and one to measure it by. */
export const LONG_ROW = "Where the boxes from the old flat went and who still has the spare keys";
export const SHORT_ROW = "Boxes";

/** The two conversations, answered, with the page left on the writer's list once it shows both answers. */
export async function longRow(page: Page, press: Press = tapped): Promise<void> {
  for (const title of [SHORT_ROW, LONG_ROW]) await converse(page, WRITE_BASE, "tell me where the boxes went", title, press);
  await page.navigate(`${WRITE_BASE}/#/conversations`);
  await page.waitFor(`[...document.querySelectorAll(".chatsections .prosopon-item")].filter((r) => r.textContent.includes("引っ越しの箱")).length >= 2`, { timeout: 20000 });
}

/** A card in the writer's Inbox whose why text, field and body hold a 64-character digest, the long token a phone's card must wrap. */
export async function longDigestCard(page: Page, press: Press = tapped): Promise<string> {
  const id = await converse(page, WRITE_BASE, "propose a changeset holding a long digest", "Untitled", press);
  await page.waitFor(`document.querySelector('.proposal[data-proposal="0"]') !== null`, { timeout: 20000 });
  return id;
}

/**
 * A press on `selector` where a thumb meets it on a phone: the page is scrolled so the control's lower edge stands just
 * above the composer or the line at the bottom, and it is pressed there, once the page takes the press (`Page.clickNode`). `Page.click`
 * centres the control first, which hides every question a tap leaves below the screen.
 */
export async function tapAtTheFoot(page: Page, selector: string): Promise<void> {
  // A page just opened is still moving its scroll to the end.
  await page.evaluate(`new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, ${stay.WINDOW_MS}))))`);
  await page.clickNode(`document.querySelector(${JSON.stringify(selector)})`, 5000, `(node) => {
    const floor = (document.querySelector(".compose") ?? document.querySelector("#bar"))?.getBoundingClientRect().top ?? innerHeight;
    let scroller = node.parentElement;
    while (scroller !== null && !(scroller.scrollHeight > scroller.clientHeight && /auto|scroll/.test(getComputedStyle(scroller).overflowY))) scroller = scroller.parentElement;
    (scroller ?? document.scrollingElement).scrollTop += node.getBoundingClientRect().bottom - (floor - 12);
  }`);
}

/** The rounds the topic scenes and shots read, each given its topics by the scripted model's `add_topics`. */
export const TOPIC_ROUNDS: readonly (readonly [string, readonly string[]])[] = [
  ["tag the garden invoices", ["garden", "invoices"]],
  ["tag the garden alone", ["garden"]],
  ["tag the trip alone", ["trip"]],
];

/**
 * The topic rounds on the writer's deployment, asked once, each answered and tagged before the next, so the bar reads
 * garden 2, invoices 1, trip 1.
 */
export async function topicRounds(page: Page): Promise<void> {
  await page.navigate(`${WRITE_BASE}/#/secretary/default`);
  await page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 });
  const held = await page.evaluate<boolean>(
    `fetch("/api/stores/topics/objects").then((r) => r.json()).then((b) => b.objects.some((o) => o.literal.includes("'invoices'")))`,
  );
  if (held) return;
  const id = await page.evaluate<string>(
    opened("Topics"),
  );
  await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  let memberships = 0
  for (const [said, topics] of TOPIC_ROUNDS) {
    memberships += topics.length
    await page.type("#compose", said);
    await tapped(page, ".composesend");
    await page.waitFor(
      `fetch("/api/stores/topics/objects").then((r) => r.json()).then((b) => b.objects.filter((o) => o.literal.startsWith("Change(")).length >= ${memberships})`,
      { timeout: 20000 },
    );
    await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
  }
}

/** Hold the writer's box between taking a tapped secret and storing it; the returned function lets it go. */
export function holdBoxSecrets(): () => void {
  const file = process.env["E2E_WRITE_SECRETS_HELD"];
  if (file === undefined) throw new Error("E2E_WRITE_SECRETS_HELD is unset — scripts/web-e2e.sh sets it");
  writeFileSync(file, "");
  return () => rmSync(file, { force: true });
}

/** How long node gives one scene (`scripts/web-e2e.sh` passes the same default to `--test-timeout`). */
export const SCENE_MS = Number(process.env["SUZATARY_E2E_SCENE_MS"] ?? "420000");

/** The longest one step of a scene may take, so a stuck step fails naming itself before the scene's timeout does. */
export const STEP_MS = SCENE_MS / 4;

/** A verb run at the box's terminal (the writer's deployment by default); it blocks the process, so no scene timer
 * fires and it is killed after `STEP_MS` instead. */
export function atTheTerminal(args: readonly string[], instance = process.env["E2E_TRIAGE_INSTANCE"], env: Readonly<Record<string, string>> = {}): string {
  const bin = process.env["E2E_TRIAGE_BIN"];
  if (bin === undefined || instance === undefined) {
    throw new Error("E2E_TRIAGE_BIN/E2E_TRIAGE_INSTANCE are unset — scripts/web-e2e.sh sets them");
  }
  const started = Date.now();
  try {
    return execFileSync(bin, ["--instance", instance, ...args], { encoding: "utf8", env: { ...process.env, ...env }, timeout: STEP_MS });
  } catch (error: unknown) {
    if (!(error instanceof Error && "code" in error && error.code === "ETIMEDOUT")) throw error;
    const printed = ["stdout", "stderr"].map((stream) => (stream in error ? String(Reflect.get(error, stream) ?? "") : "")).join("");
    throw new Error(`\`suzatary ${args.join(" ")}\` did not end in ${Date.now() - started} ms (bound ${STEP_MS}) and was killed\n  it printed: ${printed}`);
  }
}

/** `text` asked in conversation `id` at the box's terminal, as a writer other than this tab; it runs beside the scene
 * and settles once the round has ended. */
export function askAtTheTerminal(id: string, text: string, instance = process.env["E2E_TRIAGE_INSTANCE"]): Promise<string> {
  const bin = process.env["E2E_TRIAGE_BIN"];
  if (bin === undefined || instance === undefined) {
    return Promise.reject(new Error("E2E_TRIAGE_BIN/E2E_TRIAGE_INSTANCE are unset — scripts/web-e2e.sh sets them"));
  }
  return new Promise((asked, refused) =>
    execFile(bin, ["--instance", instance, "secretary", "ask", id, text], { encoding: "utf8", timeout: STEP_MS }, (error, stdout, stderr) =>
      error === null ? asked(stdout) : refused(new Error(`\`suzatary secretary ask ${id}\`: ${error.message}\n  it printed: ${stdout}${stderr}`)),
    ),
  );
}

/** A command at the writer's box, with that server's own state directory, where its box-local stores live. */
export function atTheBox(args: readonly string[]): string {
  const state = process.env["E2E_WRITE_STATE"];
  if (state === undefined) throw new Error("E2E_WRITE_STATE is unset — scripts/web-e2e.sh sets it");
  return atTheTerminal(args, undefined, { XDG_STATE_HOME: state });
}

/** `suzatary device pair` at the writer's box, where it reads the code. */
export function pairAtTheBox(): string {
  const printed = atTheBox(["device", "pair"]);
  const code = /Pairing code for \S+: ([A-Z]{4}-[A-Z]{4})/.exec(printed)?.[1];
  if (code === undefined) throw new Error(`device pair printed no code: ${printed}`);
  return code;
}

/** What a file's scenes do to the servers: `Writes` trusts this browser's key on the writer's server first, which `Reads`
 * skips for a file against a server whose writer is nobody (the live smoke), where trusting would fail. */
export type Reach = "Reads" | "Writes"

/** Where a scene's pictures go: the gallery the gate uploads, or a temp directory. */
export const PICTURES = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
mkdirSync(PICTURES, { recursive: true });

/** One state of a scene, light and dark, into the gallery the gate uploads. */
export async function statePicture(page: Page, what: string, state: string): Promise<void> {
  await new Promise((later) => setTimeout(later, 300));
  for (const theme of ["light", "dark"] as const) {
    await page.colorScheme(theme);
    await page.screenshot(join(PICTURES, `phone-${theme}-${what.replace(/[^a-z]+/gi, "-")}-${state}.png`));
  }
  await page.colorScheme(null);
}

/** One state of the updates line's scenes. */
export const updatesPicture = (page: Page, what: string, state: string): Promise<void> => statePicture(page, `updates-${what}`, state);

/** Two frames and a task: the tiles' host arranges a resized room in the frame after it hears it (`prosopon/tiles.ts`). */
export const SETTLED = `new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 0))))`;

/**
 * What a failed scene's page says of its own timeline, written into the trace beside the requests: whether a frame
 * comes, the Web Locks held and awaited, the last moves the page heard, and each window that reached it with its size.
 */
const TIMELINE = `(async () => {
  const frame = await Promise.race([
    new Promise((r) => { const t = performance.now(); requestAnimationFrame(() => r(Math.round(performance.now() - t))); }),
    new Promise((r) => setTimeout(() => r("none in 1.5 s"), 1500)),
  ]);
  const locks = await navigator.locks.query();
  const kept = (e) => e.name + "@" + Math.round(e.startTime + e.duration) + (e.detail?.bytes === undefined ? "" : "/" + e.detail.bytes + "B");
  return {
    now: Math.round(performance.now()),
    visibility: document.visibilityState,
    frame,
    locksHeld: locks.held.map((l) => l.name),
    locksPending: locks.pending.map((l) => l.name),
    heard: performance.getEntriesByType("measure").filter((m) => /^(page|moved|came):/.test(m.name)).slice(-40).map(kept),
    windows: performance.getEntriesByName("read:Window", "measure").slice(-20).map(kept),
  };
})()`;

export async function suite(prefix: string, size: readonly [number, number] = PHONE, reach: Reach = "Writes"): Promise<Suite> {
  mkdirSync(SHOTS, { recursive: true });
  // Every server before the browser: half the files navigate straight to a hash without `open`.
  await Promise.all([serving(BASE), serving(PROPOSED_BASE), serving(WRITE_BASE)]);
  const browser: Browser = await launch();
  let failed = 0;
  after(async () => {
    if (failed === 0) recordReads(browser.fetched());
    await browser.close();
  });
  const page = browser.page;
  await page.viewport(size[0], size[1]);
  let journal: Promise<Journal> | null = null;
  // Under a shuffle the scenes are held until the file has named them all, then registered in the seed's order.
  const named: { readonly name: string; readonly register: () => void }[] = [];
  // This run's scenes of the file: those the name pattern matches, divided as `SUZATARY_E2E_SLICE` says.
  const pattern = new RegExp(process.env["SUZATARY_E2E_SCENES"] ?? "");
  const mine = dealer(process.env["SUZATARY_E2E_SLICE"] ?? "");
  // A scene this run does not hold is registered as skipped: a file that registered no test would never end, because
  // `after`, which closes the browser, runs only once a test has.
  const passedOver = (name: string): boolean => {
    if (pattern.test(`${prefix}: ${name}`) && mine()) return false;
    test(`${prefix}: ${name}`, { skip: "another run holds it" }, () => {});
    return true;
  };
  // Once per browser: its profile, and so its key, lives as long as the suite.
  let trusted: Promise<string> | null = reach === "Writes" ? trustThisDevice(page, WRITE_BASE) : null;
  await trusted;
  // Every scene must leave the box's Content-Security-Policy unviolated; refusals are kept per tab and read after it.
  await page.beforeEveryDocument(
    `addEventListener("securitypolicyviolation", (e) => { try { const k = "e2e.csp"; sessionStorage.setItem(k, JSON.stringify([...JSON.parse(sessionStorage.getItem(k) ?? "[]"), e.effectiveDirective + " " + e.blockedURI + " " + (e.sample ?? "")])) } catch {} })`,
  );
  // A scene meets nothing an earlier scene set on the page: its document is dropped, its tab storage emptied, and the
  // viewport, network, throttle and colour scheme are the suite's again.
  const blank = async (): Promise<void> => {
    await page.evaluate(NEW_DESK);
    await page.navigate("about:blank");
    await page.viewport(size[0], size[1]);
    await page.resumeRequests();
    await page.network(null);
    await page.cold(false);
    await page.throttle(1);
    await page.colorScheme(null);
  };
  const violations = (): Promise<string[]> =>
    page.evaluate<string[]>(
      `(() => { try { const k = "e2e.csp"; const v = JSON.parse(sessionStorage.getItem(k) ?? "[]"); sessionStorage.removeItem(k); return v } catch { return [] } })()`,
    );

  // The runner moves on at a scene's timeout while its body goes on, so two bodies would drive one page and leave the
  // store as neither expected. A scene past its time is told to stop, and the next one starts only once it has.
  let earlier: Promise<void> = Promise.resolve();
  const alone = (title: string, run: (stop: AbortSignal) => Promise<void>): void =>
    void test(title, async (t: TestContext) => {
      await earlier;
      const running = run(t.signal);
      earlier = running.then(
        () => {},
        () => {},
      );
      await running;
    });

  return {
    page,
    tab: async () => {
      const other = await browser.tab();
      await other.viewport(size[0], size[1]);
      return other;
    },
    journal: () => (journal ??= page.journal()),
    bare(name: string, body: () => Promise<void>): void {
      if (passedOver(name)) return;
      alone(`${prefix}: ${name}`, async () => {
        try {
          await blank();
          await body();
          assert.equal((await violations()).length, 0, "the page's policy refused something it loads or runs");
        } catch (error: unknown) {
          failed += 1;
          throw error;
        }
      });
    },
    scene(name: string, body: (stop: AbortSignal) => Promise<void>, probe?: string): void {
      if (passedOver(name)) return;
      const register = (): void => alone(`${prefix}: ${name}`, async (stop) => {
        try {
          await blank();
          await body(stop);
          const refused = await violations();
          assert.deepEqual(refused, [], "the page's policy refused something it loads or runs");
        } catch (error: unknown) {
          failed += 1;
          const path = join(SHOTS, `${prefix}-${slug(name)}.png`);
          try {
            const html = await page.evaluate<string>(`new XMLSerializer().serializeToString(document)`);
            writeFileSync(path.replace(/\.png$/, ".html"), html);
            await page.screenshot(path);
          } catch {
            // A browser that has died cannot photograph itself; the original failure is the one to report.
          }
          try {
            const asked = probe === undefined ? null : await page.evaluate<unknown>(probe);
            const timeline = await page.evaluate<unknown>(TIMELINE);
            const fetched = await page.evaluate<unknown>(
              `performance.getEntriesByType("resource").map((e) => [Math.round(e.startTime), Math.round(e.duration), e.name.replace(location.origin, "")])`,
            );
            const kept = journal === null ? null : await journal;
            const lines = kept === null ? ["(no journal)"] : [`in flight ${JSON.stringify(kept.inFlight())}`, ...kept.lines()];
            writeFileSync(
              path.replace(/\.png$/, ".trace.txt"),
              [`probe ${JSON.stringify(asked, null, 2)}`, `timeline ${JSON.stringify(timeline)}`, `fetches [start ms, took ms, path] ${JSON.stringify(fetched)}`, `reads [start, end, how, status, held, path]`, ...(kept === null ? [] : kept.reads()), ...lines].join("\n"),
            );
          } catch {
            // A browser that has died cannot photograph itself; the original failure is the one to report.
          }
          const said = error instanceof Error ? error.message : String(error);
          const failedLoads = journal === null ? [] : (await journal).refusals();
          const refusals = failedLoads.length === 0 ? "" : `\n  loads the browser failed:\n${failedLoads.join("\n")}`;
          throw new Error(`${said}${refusals}\n  screenshot: ${path}`);
        }
      });
      if (SHUFFLE === "") return register();
      named.push({ name, register });
      // The file's top level has run to its end before a timer fires.
      if (named.length === 1) {
        setTimeout(() => {
          const order = shuffled(named, `${SHUFFLE}:${prefix}`);
          console.log(`==> scene order of ${prefix}, seed ${SHUFFLE}: ${order.map((scene) => scene.name).join(" | ")}`);
          for (const scene of order) scene.register();
        }, 0);
      }
    },
    async open(base: string, hash = "#/"): Promise<void> {
      await serving(base);
      if (base === WRITE_BASE) await (trusted ??= trustThisDevice(page, base));
      await page.navigate(`${base}/${hash}`);
      // `SUZATARY_E2E_TRACE_REQUESTS=1` logs each signed request's stages to the console, which a failure's trace keeps.
      if (process.env["SUZATARY_E2E_TRACE_REQUESTS"] === "1") await page.evaluate(`localStorage.setItem("suzatary.debug.requests", "1")`);
      await page.waitFor(`document.querySelector("${ROWS}, .nothingnow, .todo-next .listline") !== null`);
    },
    trust: () => (trusted ??= trustThisDevice(page, WRITE_BASE)),
    async resize(next: readonly [number, number]): Promise<void> {
      await page.viewport(next[0], next[1]);
      await page.waitFor(`window.innerWidth === ${next[0]}`);
      await page.evaluate(SETTLED);
    },
  };
}

/** How long a press may take to show its answer: a second, stretched as every wait is on a loaded machine. */
export const TAP_MS = Math.round((1000 * WAIT_MS) / BASELINE_MS);

/** What a reader sees of the page: where it is, its words, and what stands open, pressed or disabled. Focus is left out:
 * a tap focuses the button it lands on whatever the act does. `aria-busy` is left out too: the host sets it on the pressed
 * control and takes it off when the tab keeps the write, so it is a wait and never the press's answer. */
const SEEN = `[
  location.hash,
  document.body.innerText,
  [...document.querySelectorAll('[aria-expanded="true"], [aria-pressed="true"], [aria-checked="true"], [aria-selected="true"], .open, :disabled')].length,
].join("\\u0001")`;

/** The lines the reading `shown` holds that `other` does not, quoted. */
const only = (shown: string | null, other: string | null): string => {
  const lines = (reading: string | null): string[] => (reading ?? "").split(/[\n\u0001]/);
  const held = new Set(lines(other));
  return JSON.stringify(lines(shown).filter((line) => !held.has(line)));
};

/** How long the page reads the same, with nothing of it busy, before a press's answer counts as settled: a fifth of `TAP_MS`. */
const QUIET_MS = Math.round(TAP_MS / 5);

/**
 * A press the page answers. Within `TAP_MS` of `press` the page shows something it did not show before it, a change or
 * a refusal in words, and for `TAP_MS` more it does not fall back to what it showed before: a page that flashes a mark
 * and returns to its buttons did nothing a reader can see. `what` names the press in the failure. Waiting only for an
 * act's end state misses both, because the end state can come long after the press.
 *
 * `stays` is how long the answer is watched for a fall back: `"timed"` for the whole `TAP_MS`, `"settled"` until the page
 * has read the same for `QUIET_MS` with no control busy (a press in a run of presses that each answer the same way, whose
 * first press is `"timed"`).
 */
export async function answered(page: Page, what: string, press: () => Promise<void>, stays: "timed" | "settled" = "timed"): Promise<void> {
  const seen = (): Promise<string | null> => page.evaluate<string>(SEEN).catch(() => null);
  const before = await seen();
  await press();
  const pressed = Date.now();
  let now = await seen();
  while (now === before) {
    if (Date.now() - pressed > TAP_MS) {
      assert.fail(`the tap on ${what} showed nothing new within ${TAP_MS} ms: the page read as it did before the tap`);
    }
    await new Promise((done) => setTimeout(done, 25));
    now = await seen();
  }
  const changed = Date.now();
  let reading = now;
  let since = changed;
  const busy = (): Promise<boolean> => page.evaluate<boolean>(`document.querySelector('[aria-busy="true"]') !== null`).catch(() => false);
  while (stays === "timed" ? Date.now() - changed < TAP_MS : Date.now() - since < QUIET_MS || (await busy())) {
    await new Promise((done) => setTimeout(done, 25));
    const next = await seen();
    if (next === before) {
      assert.fail(`the tap on ${what} showed a change and fell back to what the page showed before the tap, within ${Date.now() - changed} ms; the change showed ${only(reading, before)} and took away ${only(before, reading)}`);
    }
    if (next !== reading) {
      reading = next;
      since = Date.now();
    }
  }
}

/** The strip over every page: its middle, its two ends, and the rows of the panel its middle opens. */
export const STRIP = "#strip .prosopon-topline-line";
export const NEWS = "#strip .prosopon-news";
/** The line at the bottom: the way up from the page in focus, the secretary asked about it, and Home. */
export const UP = '#bar button[aria-label^="Up to "]';
export const ASK = '#bar button[aria-label="Ask the secretary"]';
export const TAKE_OUT = '#bar button[aria-label="Take out"]';
export const HOME = '#bar button[aria-label="Home"]';
export const FIND = '#bar button[aria-label="Search"]';
export { HERE, SCROLLER };
/** How many items of the inbox wait, as Home says. */
export const WAITING = '#bar .prosopon-home-head[href="#/inbox"] .prosopon-count';
/** What closes the window that ends in the page named `name`. */
export const closes = (name: string): string => `.prosopon-names button[aria-label="Close ${name}"]`;
/** What a mention of a page is drawn as: a letter a todo came from, or what a talk is about. */
export const MENTION = "a.prosopon-mention";

/** The application at `href` opened from Home, which stands over the windows on a phone and beside them on a wide screen. */
export async function fromHome(page: Page, href: string): Promise<void> {
  const shown = `document.querySelector("#bar .prosopon-home-panels")?.getClientRects().length > 0`;
  await page.waitFor(`document.querySelector("#bar .prosopon-home-panels a") !== null`);
  if (!(await page.evaluate<boolean>(shown))) await page.click(HOME);
  await page.waitFor(shown);
  await page.click(`#bar .prosopon-home-panels a[href="${href}"]`);
}

/** What the strip says in full of the newest failure nobody has read. */
export const SENTENCE = "#strip .prosopon-topline-says";
export const ELSEWHERE = "#strip .elsewhere:not(.settled)";

/** True once the strip's middle says `words`, in whichever of its forms fits. */
export const newsSays = (words: string): string => `(document.querySelector(${JSON.stringify(NEWS)})?.textContent ?? "").includes(${JSON.stringify(words)})`;

/** True once nothing is elsewhere: the middle's name says so, and it shows no words. */
export const NEWS_QUIET = `document.querySelector(${JSON.stringify(NEWS)})?.getAttribute("aria-label") === "Up to date"`;

const PANEL_OPEN = `document.querySelector(${JSON.stringify(NEWS)})?.getAttribute("aria-expanded") === "true"`;

/** The strip's panel, opened by its middle, or left open. */
export async function openPanel(page: Page): Promise<void> {
  if (!(await page.evaluate<boolean>(PANEL_OPEN))) await page.click(NEWS);
  await page.waitFor(`${PANEL_OPEN} && document.querySelector("#strip .elsewheres > *") !== null`, { timeout: 4000 });
}

export async function shutPanel(page: Page): Promise<void> {
  if (await page.evaluate<boolean>(PANEL_OPEN)) await page.click(NEWS);
  await page.waitFor(`!(${PANEL_OPEN})`, { timeout: 4000 });
}

/** The panel's first standing row that says `words`, as an expression. */
export const panelRow = (words: string): string => `[...document.querySelectorAll(${JSON.stringify(ELSEWHERE)})].find((r) => r.textContent.includes(${JSON.stringify(words)}))`;

/** The panel's rows open, the act of `label` on the row that says `words` pressed. */
export async function rowAct(page: Page, words: string, label: string): Promise<void> {
  await openPanel(page);
  await page.clickNode(`[...(${panelRow(words)}?.querySelectorAll("a, button") ?? [])].find((b) => b.textContent.trim().startsWith(${JSON.stringify(label)}))`);
}

/** A press of one control that the page must answer: `answered` over a click of `selector`. */
export const tapped = (page: Page, selector: string, stays: "timed" | "settled" = "timed"): Promise<void> =>
  answered(page, selector, () => page.click(selector), stays);

/** Every line of the Todos page, wherever it stands: among the actions, or in what a search found. */
export const ROWS = ":is(.todo-next, .found) .prosopon-unfolds";
/** True once the actions stand in the order of the box's prices, those it gives no price last. The rows
 * can be drawn before the prices, in the order of the todos' own numbers. */
export const IN_PRICE_ORDER =
  `fetch("/api/life/prices").then((r) => r.json()).then((b) => {
    const price = new Map(b.prices.flatMap((p) => p.price.type === "Open" ? [[p.todo, p.price.price]] : []));
    const drawn = [...document.querySelectorAll('.prosopon-unfolds-title[data-field^="next|"]')].map((r) => price.get(r.dataset.todo) ?? Infinity);
    return drawn.every((p, i) => i === 0 || drawn[i - 1] <= p);
  })`;

/** The sheet that adds a todo, once it stands open. */
export const ADD_SHEET = "[data-layer=add]";

/** The Edit sheet, up. */
export const EDIT_SHEET = "[data-layer=edit]";

/** The Save of the Edit sheet. */
export const EDIT_SAVE = `${EDIT_SHEET} .addfoot .prosopon-button`;

/** The plus beside the magnifier, which opens that sheet. */
export const ADD_HANDLE = "[data-field=addhandle]";

/** Opens the sheet that adds a todo, with its text field under the cursor. */
export async function openAddSheet(page: Page): Promise<void> {
  await tapped(page, ADD_HANDLE);
  await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
  await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
}

/** Types a todo into the adding form and saves it; the form is shut when this answers. */
export async function saveTodo(page: Page, body: string, days?: number): Promise<void> {
  await openAddSheet(page);
  await page.type(".prosopon-sourcefield-text", body);
  if (days !== undefined) await page.type("#sheet-days", String(days));
  await tapped(page, ".addbtn");
  await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`, { timeout: 8000 });
}

/** Adds a todo through the sheet. A todo has no term of its own unless it repeats, and only a term can be deferred, so a todo to defer is added with a number of days. */
export async function addTodo(page: Page, body: string, days?: number): Promise<string> {
  await saveTodo(page, body, days);
  const id = body.toLowerCase().replace(/[^a-z0-9]+/g, "");
  await reveal(page, id);
  await page.waitFor(
    `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}" && e.state === "open"))`,
    { timeout: 15000 },
  );
  return id;
}

/** The todo ids the page is showing, in the order it is showing them. */
export async function shownTodos(page: Page): Promise<string[]> {
  return page.evaluate<string[]>(`[...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].map((row) => row.getAttribute("data-todo"))`);
}

/** A todo's line among the actions, as a selector: its checkbox, its words and what it opens. */
export const row = (todo: string): string => `${ROWS}:has(> .prosopon-unfolds-head > [data-todo="${todo}"])`;

/** The title of a todo's line, which opens and shuts it. */
export const rowTitle = (todo: string): string => `${row(todo)} .prosopon-unfolds-title`;

/** The checkbox before a todo's line, which completes it. */
export const rowDone = (todo: string): string => `${row(todo)} .prosopon-checkbox`;

/** The controls of a todo's line that stands open. */
export const rowActs = (todo: string): string => `${row(todo)} .rowacts`;

/** The lines that hold more actions and stand shut: what is past its deadline, the actions after the first five, and what waits. */
const SHUT_LISTS = `[...document.querySelectorAll('.todo-next > .listline > .prosopon-fold[aria-expanded="false"]')]`;

/** Every todo the page holds, in its order, with every list opened. */
export async function everyTodo(page: Page): Promise<string[]> {
  await page.waitFor(`(() => { const shut = ${SHUT_LISTS}; shut.forEach((b) => b.click()); return shut.length === 0 })()`);
  return shownTodos(page);
}

/** Waits until a todo's line stands below the place `above` in what `everyTodo` reads. */
export async function sunk(page: Page, todo: string, above: number): Promise<void> {
  await page
    .waitFor(
      `(() => {
        const shut = ${SHUT_LISTS};
        shut.forEach((b) => b.click());
        return shut.length === 0 && [...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].findIndex((r) => r.dataset.todo === "${todo}") > ${above};
      })()`,
      { timeout: 8000 },
    )
    .catch(async (error: unknown) => {
      throw new Error(`${todo} stands no lower on the page (was ${above}, now ${(await shownTodos(page)).indexOf(todo)})`, { cause: error });
    });
}

/** Opens the list that hides a todo's line, until `part` of the line stands on the page. */
export async function reveal(page: Page, todo: string, part = row(todo)): Promise<void> {
  await page.waitFor(
    `(() => { if (document.querySelector('${part}') !== null) return true; ${SHUT_LISTS}.forEach((b) => b.click()); return false; })()`,
    { timeout: 8000 },
  );
}

/** Lets the scripted model's running "take your time" round answer: it waits for this file or a Stop, never for a
 * time (`fixture.rs`, `Line.release`). */
export function releaseModel(): void {
  const file = process.env["E2E_MODEL_RELEASE"];
  if (file === undefined || file === "") throw new Error("E2E_MODEL_RELEASE is unset — scripts/web-e2e.sh sets it");
  writeFileSync(file, "");
}

/** Opens the search over every todo, under the page's title. */
export async function openSearch(page: Page): Promise<void> {
  if (!(await page.evaluate<boolean>(`document.querySelector("[data-field=search]") !== null`))) await page.click(".headtap[aria-label=Search]");
  await page.waitFor(`document.querySelector("[data-field=search]") !== null`);
}

/** Raise the Edit sheet from a todo's own page. */
export async function openEditSheet(page: Page): Promise<void> {
  await page.waitFor(`document.querySelector(".editpanels > .prosopon-button") !== null`);
  await page.clickText(".editpanels > .prosopon-button", "Edit");
  await page.waitFor(`document.querySelector("${EDIT_SHEET} .prosopon-sourcefield-text") !== null && document.getAnimations().length === 0`);
}

/** Tap a todo's line and wait for it to open in place, its controls below it. */
export async function openInPlace(page: Page, todo: string): Promise<void> {
  const open = `document.querySelector('${rowActs(todo)}') !== null`;
  // A reading that lands between the reveal and the tap can move the line past the first five.
  for (let tries = 0; tries < 4 && !(await page.evaluate<boolean>(open)); tries += 1) {
    await reveal(page, todo);
    await page.click(rowTitle(todo)).catch(() => undefined);
  }
  await page.waitFor(open, { timeout: 8000 });
}

/** Mark a todo done from the list; its checkbox arrives with `GET /api/me`'s answer, not with the line. */
export async function doneFromList(page: Page, todo: string, press: Press = tapped): Promise<void> {
  await reveal(page, todo, rowDone(todo));
  await press(page, rowDone(todo));
}

/** Go to a todo from the list the way a phone does: open it in place, then Open. */
export async function openTodo(page: Page, todo: string): Promise<void> {
  await openInPlace(page, todo);
  await page.click(`${rowActs(todo)} a[href="#/todo/${todo}"]`);
  await page.waitFor(`${HERE} === "#/todo/${todo}"`);
}

/** The Inbox of `base`, reloaded, once it draws its cards or says it holds none. */
export async function openInbox(page: Page, base: string): Promise<void> {
  await page.navigate(`${base}/#/inbox`);
  await page.reload();
  await page.waitFor(
    `document.querySelector(".inboxpage .proposal, .inboxpage .empty") !== null && document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    { timeout: 15000 },
  );
}

/** The agent's writer run again: `scripts/web-e2e.sh` names the binary and the fixture's instance file. */
export function rerunTriage(...flags: string[]): { ran: boolean; refused: string } {
  const instance = process.env["E2E_TRIAGE_INSTANCE"];
  if (instance === undefined) throw new Error("E2E_TRIAGE_INSTANCE is unset — scripts/web-e2e.sh sets it");
  return rerunTriageAt(instance, ...flags);
}

/** The agent's writer run against the deployment of `instance`: the card it files is that deployment's own. */
export function rerunTriageAt(instance: string, ...flags: string[]): { ran: boolean; refused: string } {
  const bin = process.env["E2E_TRIAGE_BIN"];
  if (bin === undefined) throw new Error("E2E_TRIAGE_BIN is unset — scripts/web-e2e.sh sets it");
  const said = execFileSync(bin, ["fixture-triage", "--instance", instance, ...flags], { encoding: "utf8" });
  return JSON.parse(said.trim()) as { ran: boolean; refused: string };
}

/** `/api/fold`, fetched by the page, so through the same gate and peer as the app's own reads. */
export async function fold(page: Page): Promise<{ todo: string; state: string; value: Fulfillment | null }[]> {
  return page.evaluate(
    `fetch("/api/fold").then((response) => response.json()).then((body) => body.entries.map((entry) => ({ todo: entry.todo, state: entry.state, value: entry.value })))`,
  );
}

/** Wait until the core's log of `chain` holds a frame, which only a pull or an act writes; the app's open creates the
 * database whether or not anything was pulled. */
export async function untilReplica(page: Page, chain = "life", timeout = 20000): Promise<void> {
  await page.waitFor(`${chainKept(chain)}.then((n) => n > 0)`, { timeout });
}

/**
 * How many entries of the core's log the device keeps of `chain` (its snapshot and frames, under `chain/<name>/` in the
 * `replica` store): an expression a page evaluates. It never opens a database that is not there, which would create it.
 */
export const chainKept = (chain: string): string => `indexedDB.databases().then((known) => !known.some((db) => db.name === "suzatary") ? 0 : new Promise((resolve) => {
  const request = indexedDB.open("suzatary");
  request.onerror = () => resolve(-1);
  request.onsuccess = () => {
    const db = request.result;
    if (!db.objectStoreNames.contains("replica")) { db.close(); resolve(0); return; }
    const query = db.transaction("replica", "readonly").objectStore("replica").getAllKeys(IDBKeyRange.bound("chain/${chain}/", "chain/${chain}/\uffff"));
    query.onerror = () => { db.close(); resolve(-1); };
    query.onsuccess = () => { const n = query.result.length; db.close(); resolve(n); };
  };
}))`

/** Switch the list in Settings, never `localStorage`, since the switch re-asking everything is what is tested; the
 * picker names a chain as `said` in `web/src/app/chain.ts` does. The scene is left on the list. */
export async function switchChain(page: Page, name: string): Promise<void> {
  const said = name === "life" ? "My todos" : name;
  await page.evaluate(`location.hash = "#/settings"`);
  await page.waitFor(`document.querySelector('[aria-label="Which list"] [role=option]') !== null`);
  await page.clickText('[aria-label="Which list"] [role=option]', said);
  await page.waitFor(`document.querySelector('[aria-label="Which list"] [aria-selected=true]')?.textContent === ${JSON.stringify(said)}`);
  await page.evaluate(`location.hash = "#/"`);
  await page.waitFor(`document.querySelector("#view .todospane") !== null`);
}

/**
 * In the core's worker, before its own script: each question as it arrives (its number, lane and kind) and each answer
 * as it is sent, in the order the worker saw them, each at the worker's clock; read back as `self.__questions`.
 */
export const WORKER_QUESTIONS = `(() => {
  const seen = (self.__questions = [])
  self.addEventListener("message", (e) => {
    const d = e.data
    if (d !== null && typeof d === "object" && typeof d.id === "number" && "question" in d) seen.push(["asked", d.id, Math.round(performance.now()), d.lane, d.question.type])
  })
  const post = self.postMessage.bind(self)
  self.postMessage = (m, ...rest) => {
    if (m !== null && typeof m === "object" && typeof m.id === "number" && "answer" in m) seen.push(["answered", m.id, Math.round(performance.now())])
    return post(m, ...rest)
  }
})()`;

/** What `WORKER_QUESTIONS` records: a question asked, or answered. */
export type Recorded = readonly ["asked", number, number, string, string] | readonly ["answered", number, number];

/** In the core's worker: each of its phases' marks (`prodrome/phases.ts`), the first of each name, at the worker's clock. */
export const WORKER_MARKS = `(() => {
  const first = {}
  for (const m of performance.getEntriesByType("mark")) if (!(m.name in first)) first[m.name] = m.startTime
  return first
})()`;

/** When the worker answered its first `Stream`, at its clock, from what `WORKER_QUESTIONS` recorded. */
export const streamAnswered = (seen: readonly Recorded[]): number => {
  const asked = seen.find((s) => s[0] === "asked" && s[4] === "Stream");
  const answered = asked === undefined ? undefined : seen.find((s) => s[0] === "answered" && s[1] === asked[1]);
  if (answered === undefined) throw new Error(`the worker answered no stream: ${JSON.stringify(seen)}`);
  return answered[2];
};

/** Whether the device keeps a snapshot of the store `store`, which its log is compacted into once the store is quiet. */
export const snapshotKept = (store: string): string => `new Promise((ok, no) => {
  const r = indexedDB.open("suzatary")
  r.onerror = () => no(String(r.error))
  r.onsuccess = () => {
    const q = r.result.transaction("replica").objectStore("replica").getAllKeys()
    q.onsuccess = () => (r.result.close(), ok(q.result.includes(${JSON.stringify(store)} + "/snapshot")))
  }
})`;

/**
 * `body` run in the page with the core the box serves, `core` its module: the build the box names, its glue and its
 * module, as the core's worker loads them, so the device is written and read in the core's own form.
 */
export const withCore = (body: string): string => `(async () => {
  const build = (await (await fetch("/b/current", { cache: "no-store" })).text()).trim()
  const glue = await import("/b/" + build + "/prodrome.js")
  await glue.default({ module_or_path: fetch("/b/" + build + "/prodrome_bg.wasm") })
  const core = glue
  ${body}
})()`

/** The lines as the device keeps them, read back through the core: the landed row's generation, epoch, nodes and key names. */
export const LANDED_ROW = withCore(`
  const rows = await new Promise((ok, no) => {
    const r = indexedDB.open("suzatary")
    r.onerror = () => no(String(r.error))
    r.onsuccess = () => {
      const tx = r.result.transaction("replica", "readonly")
      const keys = tx.objectStore("replica").getAllKeys()
      const values = tx.objectStore("replica").getAll()
      values.onsuccess = () => (r.result.close(), ok(keys.result.map((k, i) => [k, values.result[i]])))
    }
  })
  const snapshot = rows.find(([k]) => k === "lines/snapshot")?.[1]?.bytes
  const frames = rows.filter(([k]) => k.startsWith("lines/log/")).map(([, v]) => v)
  const framed = new Uint8Array(frames.reduce((n, f) => n + 4 + f.length, 0))
  let at = 0
  for (const f of frames) (new DataView(framed.buffer).setUint32(at, f.length, true), framed.set(f, at + 4), (at += 4 + f.length))
  const lines = new core.Lines()
  lines.load(snapshot, framed)
  const landed = JSON.parse(lines.rows()).landed
  lines.free()
  return landed
`)
/** Whether the device holds `chain` whole, read back through the core: heard from the box, every object its landing says
 * it holds, and the content of each kept, since offline the core reads nothing it lacks the text of. */
export const chainLanded = (chain: string): string => withCore(`
  const rows = await new Promise((ok, no) => {
    const r = indexedDB.open("suzatary")
    r.onerror = () => no(String(r.error))
    r.onsuccess = () => {
      const range = IDBKeyRange.bound("chain/${chain}/", "chain/${chain}/\\uffff")
      const tx = r.result.transaction("replica", "readonly")
      const keys = tx.objectStore("replica").getAllKeys(range)
      const values = tx.objectStore("replica").getAll(range)
      values.onsuccess = () => (r.result.close(), ok(keys.result.map((k, i) => [k, values.result[i]])))
    }
  })
  const snapshot = rows.find(([k]) => k === "chain/${chain}/snapshot")?.[1]?.bytes
  const frames = rows.filter(([k]) => k.startsWith("chain/${chain}/log/")).map(([, v]) => v)
  const framed = new Uint8Array(frames.reduce((n, f) => n + 4 + f.length, 0))
  let at = 0
  for (const f of frames) (new DataView(framed.buffer).setUint32(at, f.length, true), framed.set(f, at + 4), (at += 4 + f.length))
  const held = new core.Chain()
  held.load(snapshot, framed)
  const names = JSON.parse(held.named())
  const whole = held.heard() && held.closed()
  held.free()
  if (!whole) return false
  const kept = await new Promise((ok, no) => {
    const r = indexedDB.open("suzatary")
    r.onerror = () => no(String(r.error))
    r.onsuccess = () => {
      const q = r.result.transaction("content", "readonly").objectStore("content").getAllKeys()
      q.onsuccess = () => (r.result.close(), ok(new Set(q.result)))
    }
  })
  return names.every((name) => kept.has(name))
`)

export type Landed = { readonly generation: number; readonly epoch: number; readonly frontier: { readonly digest: string } | null; readonly nodes: readonly string[]; readonly keys: readonly string[] }

/**
 * The lines as the device keeps them, the core's snapshot and frames (`replicalog`), each value's bytes in hex, by key:
 * the lines' rows alone, since the inbox and the topic stores are kept in the same store under their own names.
 */
export const REPLICA_ROWS = `new Promise((ok, no) => {
  const r = indexedDB.open("suzatary")
  r.onerror = () => no(String(r.error))
  r.onsuccess = () => {
    const tx = r.result.transaction("replica", "readonly")
    const lines = IDBKeyRange.bound("lines/", "lines/\\uffff")
    const keys = tx.objectStore("replica").getAllKeys(lines)
    const values = tx.objectStore("replica").getAll(lines)
    const hex = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("")
    values.onsuccess = () => {
      r.result.close()
      ok(keys.result.map((k, i) => [k, hex(values.result[i] instanceof Uint8Array ? values.result[i] : values.result[i].bytes)]))
    }
  }
})`


/**
 * What this file's scenes read beyond their imports, for the merge gate's key (`SUZATARY_E2E_READS`), written only when
 * every scene passed; a script `web/dist` does not hold is another build's, so it reads every module.
 */
function recordReads(fetched: ReadonlySet<string>): void {
  const dir = process.env["SUZATARY_E2E_READS"];
  if (dir === undefined || dir === "") return;
  const dist = "web/dist";
  const reads = new Set<string>();
  for (const path of fetched) {
    // A build's files are served under `/b/<build>/` as well as at the root.
    const file = path.replace(/^\/+/, "").replace(/^b\/[^/]+\//, "");
    // The module's content is an output of web-inputs, which the gate keys by (the tooling's `WEB_OUTPUTS`).
    if (/^views(_bg\.wasm|\.js)$/.test(file)) {
      reads.add("web/modules/views");
    } else if (file.endsWith(".js") && !existsSync(join(dist, file))) {
      reads.add("web/src");
    } else if (file.endsWith(".js") && existsSync(join(dist, `${file}.map`))) {
      const map = JSON.parse(readFileSync(join(dist, `${file}.map`), "utf8")) as { sources: string[] };
      for (const source of map.sources) reads.add(normalize(join(dist, source)));
    }
  }
  mkdirSync(dir, { recursive: true });
  // Appended: shards that each hold a slice of one file add to the same record.
  appendFileSync(join(dir, basename(process.argv[1] ?? "", ".mjs").replace(/\.test$/, "")), [...reads].sort().join("\n") + "\n");
}

/** Script run in the page: `literals` is every object of the box's chain, asked by the names its skeleton gives. */
export const CHAIN_LITERALS = `
      const skeleton = await (await fetch("/api/skeleton")).json();
      const names = skeleton.nodes.map((n) => n.hash).sort();
      const literals = [];
      for (let at = 0; at < names.length; at += 64) {
        const answer = await (await fetch("/api/content?hashes=" + names.slice(at, at + 64).join(","))).json();
        literals.push(...answer.objects);
      }`

/** Script run in the page: `inbox` is the core's inbox as a new device that only reads opens it. */
export const INBOX_HELD = `
      const { root } = await (await fetch("/api/me")).json();
      const store = await (await fetch("/api/stores/inbox/letters")).json();
      const run = "0".repeat(64);
      const inbox = new core.InboxThread(JSON.stringify({ run, who: { type: "Reads" }, root, store, device: { type: "Clearable", things: [] } }));`

/** Opens the pile of what was settled, if it is shut. */
export const OPEN_PILE = `(() => { const f = document.querySelector(".settledtoday .prosopon-fold"); if (f !== null && f.getAttribute("aria-expanded") !== "true") f.click(); })()`;

/** A pile item's state, the last of its facts. */
export const PILE_STATE = ".prosopon-fact:last-child";

/** What the pile says of a todo this tab settled: "on its way", or what was done and when; "" where it holds none. */
export const piledSays = (todo: string): string =>
  `(${OPEN_PILE}, document.querySelector('[data-pile="${todo}"] ${PILE_STATE}')?.textContent ?? "")`;

/** How many items of the pile are on their way to the box. */
export const ON_ITS_WAY = `(${OPEN_PILE}, [...document.querySelectorAll("[data-pile] ${PILE_STATE}")].filter((w) => w.textContent === "on its way").length)`;

/** What the reader can see, by what names it, and where it is in the viewport. */
const IN_THE_WINDOW = `(() => {
  const named = (e) => e.dataset.todo ? "todo:" + e.dataset.todo : e.dataset.pile ? "pile:" + e.dataset.pile : e.dataset.key ? "goal:" + e.dataset.key : "pile";
  const seen = [...document.querySelectorAll("${ROWS} .prosopon-unfolds-title, .stand .goal .prosopon-unfolds-title, .settledtoday, [data-pile]")]
    .map((e) => [named(e), e.getBoundingClientRect()])
    .filter(([, r]) => r.bottom > 0 && r.top < innerHeight)
    .map(([k, r]) => [k, Math.round(r.top)]);
  const buttons = [...document.querySelectorAll("[data-pile] button")].flatMap((e) => {
    const [of, r] = [e.closest("[data-pile]").dataset.pile, e.getBoundingClientRect()];
    return [["button left:" + of, Math.round(r.left)], ["button width:" + of, Math.round(r.width)]];
  });
  const strip = [...document.querySelectorAll(${JSON.stringify([NEWS, UP, ASK].join(", "))})].flatMap((e, i) => {
    const r = e.getBoundingClientRect();
    return [["strip left:" + i, Math.round(r.left)], ["strip top:" + i, Math.round(r.top)], ["strip width:" + i, Math.round(r.width)]];
  });
  return Object.fromEntries([...seen, ...buttons, ...strip]);
})()`;

/**
 * Runs `act` and fails if anything the reader could see moved because of it: each named element in the window keeps its
 * top to the pixel (a pile button also its left and width, a control of the strip or the line at the bottom all three), except those in `gone`, which the
 * scene's own tap removed, and no layout shift lacks an input. The strip's middle may change its own words inside its box,
 * and the names over the windows stand below a sentence that hangs from it, so × is never covered.
 */
export async function stillAround(page: Page, act: () => Promise<void>, gone: readonly string[] = []): Promise<void> {
  await page.evaluate(`(() => {
    window.__shifter?.disconnect();
    window.__shifts = [];
    const where = (r) => [r.left, r.top, r.width, r.height].map(Math.round).join(",");
    const named = (n) => n instanceof Element ? n.tagName.toLowerCase() + [...n.classList].map((c) => "." + c).join("") : String(n);
    const says = (n) => n instanceof Element && n.matches("${NEWS} *, .prosopon-tilelines, .prosopon-names");
    window.__shifter = new PerformanceObserver((l) => window.__shifts.push(...l.getEntries().filter((e) => !e.hadRecentInput && e.value > 0 && !(e.sources.length > 0 && e.sources.every((s) => says(s.node)))).map((e) => e.value + " " + e.sources.map((s) => named(s.node) + " from " + where(s.previousRect) + " to " + where(s.currentRect)).join("; "))));
    window.__shifter.observe({ type: "layout-shift" });
    return true;
  })()`);
  const before = await page.evaluate<Record<string, number>>(IN_THE_WINDOW);
  await act();
  await page.evaluate(SETTLED);
  const later = await page.evaluate<Record<string, number>>(IN_THE_WINDOW);
  for (const [name, top] of Object.entries(before)) if (!gone.includes(name)) assert.equal(later[name], top, `${name} was at ${top} and is now at ${later[name]}`);
  assert.deepEqual(await page.evaluate<string[]>(`window.__shifts`), [], "a layout shift with no input of the reader's");
}

// Presses Show while the condition is not yet true. For a wait on another writer's reading alone: the person's own act is
// drawn at once, so a plain wait is what finds it held.
export const letIn = (condition: string): string =>
  `(() => { const ok = (${condition}); if (!ok) { const show = document.querySelector("#toast:not([hidden]) .prosopon-toastact"); if (show?.textContent === "Show") show.click() } return ok })()`

const deleted = (...databases: readonly string[]): string =>
  `Promise.all(${JSON.stringify(databases)}.map((name) => new Promise((ok) => { const r = indexedDB.deleteDatabase(name); r.onsuccess = () => ok(true); r.onerror = r.onblocked = () => ok(false); }))).then((gone) => gone.every(Boolean))`;

/** The browser lets go of every object of the replica: true once they are gone, false where another page still holds the database. */
export const FORGET_COPY = deleted("suzatary");

/** Whether a wait under `scope` is past its 300 ms and shows the library's wheel. */
export const wheelShown = (scope: string): string => `(() => {
  const wait = document.querySelector(${JSON.stringify(`${scope} .prosopon-awaiting`)});
  return wait !== null && getComputedStyle(wait, "::after").opacity === "1";
})()`;

/** A row of the conversations whose words this device does not hold yet, or null. */
export const UNHELD_ROW = `([...document.querySelectorAll(".chatsections .prosopon-item-title")].find((t) => t.textContent === "Not on this device yet")?.closest(".prosopon-item") ?? null)`;

/** The browser lets go of all it holds. A page of the app loads itself again when its part of the Inbox goes, so this is for a page that is none of the app's. */
export const FORGET_DEVICE = deleted("suzatary", "kept inbox");

/** What the page's own fold says of a todo. */
export const stateOf = async (page: Page, todo: string): Promise<string | undefined> => (await fold(page)).find((entry) => entry.todo === todo)?.state;
