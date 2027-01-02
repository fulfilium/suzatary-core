/**
 * The gallery: every destination at each width and theme, photographed for the eye, never a substitute for a scene's
 * assertion; it asserts only that each page drew its own landmark rather than "No such page". A hash this build does not
 * route is skipped by name rather than shot as a 404, so the same file takes the before picture. The pictures go to
 * `$SUZATARY_SHOTS`, or else a temp directory. `$SUZATARY_SHOTS_ONLY` names the shots to take, by commas (`scripts/look.sh`).
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { HERE, HOME, FIND, OPEN_PILE, PILE_STATE, BASE, addTodo, atTheTerminal, longDigestCard, doneFromList, MIDDLE, ON_ITS_WAY, openSearch, openInbox, openInPlace, PHONE, piledSays, PROPOSED_BASE, releaseModel, required, row, SIGNED_POST, suite, switchChain, topicRounds, TYPST_MODULE, WIDE, WRITE_BASE, converse, freshConversation, opened, rerunTriage, tapAtTheFoot, tapped, trustThisDevice, ROWS, rowDone, rowTitle, ADD_HANDLE, ADD_SHEET, openEditSheet, EDIT_SAVE, EDIT_SHEET, rowActs, WORKER_QUESTIONS, PICTURES, NEWS_QUIET, newsSays, FORGET_DESK, nothingOpen, openPanel, panelRow, rowAct, shutPanel, longRow, wheelShown } from "./harness";
import type { Press, Recorded } from "./harness";
import type { Page } from "./cdp";
import cast from "../test/cast";
import type { MailSearchPayload } from "../src/wire/generated/wire";
import { GALLERY, type GalleryScene } from "./shots.scenes";

const { todos } = cast.world;


const ONLY = process.env["SUZATARY_SHOTS_ONLY"]?.split(",");

/** The gallery sets a scene up with bare clicks: it shows pages and asserts none of their taps, which `tapped` holds for a second each. */
const click: Press = (page, selector) => page.click(selector);

/** Waits until the core's worker, under `WORKER_QUESTIONS`, has answered every ask for the thirty days, and one at least. */
const thirtyAnswered = async (page: Page): Promise<void> => {
  for (const until = Date.now() + 30000; ; await new Promise((done) => setTimeout(done, 50))) {
    const seen = await page.inWorker<Recorded[]>("prodromework", "self.__questions");
    const asked = seen.filter((s) => s[0] === "asked" && s[4] === "Thirty");
    if (asked.length > 0 && asked.every(([, id]) => seen.some((s) => s[0] === "answered" && s[1] === id))) return;
    assert.ok(Date.now() < until, `the thirty days were not answered: ${JSON.stringify(seen)}`);
  }
};

/** A round that holds an answer or the box's closing line, with nothing still running. */
const ROUND_ENDED = `document.querySelector("#view .prosopon-message .turnheld[data-who=model], #view .prosopon-message .turnheld[data-who=box]") !== null && document.querySelector(".prosopon-talk .answerstate") === null`;
const STREAM_READY = `document.querySelector(".column.secretarystream:not(.pagewaiting) .streamrounds") !== null`;

/** The post a row's Done makes, held while its picture is taken. */
let releaseSending: () => Promise<void> = async () => {};
let releaseOffline: () => Promise<void> = async () => {};

/**
 * The device's copy of a store dropped, from a page that runs no app so no tab's core writes its snapshot back as it is
 * hidden; the next page reads the store from the box again. `content` also empties the fetched literals. The box never
 * held what a shot left unsent or refused, so the next shot starts from the box's own state.
 */
async function dropReplica(page: Page, store: "lines" | "chain/life", content: boolean): Promise<void> {
  await page.resumeRequests();
  await page.navigate(`${WRITE_BASE}/api/about`);
  await page.evaluate(`new Promise((done, fail) => {
    const open = indexedDB.open("suzatary");
    open.onerror = () => fail(String(open.error));
    open.onsuccess = () => {
      try {
        const tx = open.result.transaction(["replica", "content"], "readwrite");
        tx.objectStore("replica").delete(IDBKeyRange.bound("${store}/", "${store}/\\uffff"));
        if (${content}) tx.objectStore("content").clear();
        tx.oncomplete = () => (open.result.close(), done(true));
        tx.onerror = () => fail(String(tx.error));
      } catch (e) {
        fail(String(e));
      }
    };
  })`);
  // A decision the device kept is spelled again over a replica that lost its object, so a shot's cleanup lets it go too.
  await page.evaluate(`new Promise((done, fail) => {
    const open = indexedDB.open("suzatary-decisions");
    open.onerror = () => fail(String(open.error));
    open.onsuccess = () => {
      const tx = open.result.transaction("decisions", "readwrite");
      tx.objectStore("decisions").clear();
      tx.oncomplete = () => (open.result.close(), done(true));
      tx.onerror = () => fail(String(tx.error));
    };
  })`);
}

/** Forgets this device's taps, from a document that runs no app: the next opening takes the Inbox from the box. */
async function dropTaps(page: Page): Promise<void> {
  await page.resumeRequests();
  await page.navigate(`${WRITE_BASE}/api/about`);
  await page.evaluate(`new Promise((done) => { const r = indexedDB.deleteDatabase("kept inbox"); r.onsuccess = r.onerror = r.onblocked = () => done(true); })`);
}

/** One word per scene (two themes at each of three widths), so no run adds a todo another already added. */
const runs = new Map<string, number>();

/** A todo of the `demo` kind added through the sheet and reached by the box, so a Done on it is the next write. */
async function addedForDemo(page: Page, demo: string): Promise<string> {
  const run = runs.get(demo) ?? 0;
  runs.set(demo, run + 1);
  const word = ["one", "two", "three", "four", "five", "six"][run] ?? `more${run}`;
  const id = await addTodo(page, `${demo[0]?.toUpperCase()}${demo.slice(1)} demo ${word}`);
  await page.waitFor(`${ON_ITS_WAY} === 0`, { timeout: 15000 });
  return id;
}

/** A todo added and marked done while the box refuses every object for good; resolves once the strip names the refusal. */
async function doneThenRefused(page: Page): Promise<string> {
  const id = await addedForDemo(page, "refused");
  await page.refuseObjects(["/objects"], "this device may not complete todos here");
  await doneFromList(page, id, click);
  await page.waitFor(newsSays("1 change refused"), { timeout: 15000 });
  await page.waitFor(`document.querySelector('${row(id)} .rowrefused') !== null`, { timeout: 15000 });
  return id;
}

/** A row past its deadline, opened, with Done tapped so it asks for the day. */
async function lateAsked(page: Page): Promise<string> {
  const id = "jars";
  // Only a device the box trusts is asked for the answer.
  await trustThisDevice(page, STALL, required("E2E_STALL_INSTANCE"));
  await page.navigate(`${STALL}/#/`);
  await page.waitFor(PRICED);
  await openInPlace(page, id);
  await page.clickText(`${row(id)} .lateanswers .prosopon-button`, "Done");
  await page.waitFor(`document.querySelector('${row(id)} .latequestion') !== null`, { timeout: 4000 });
  await toastAway(page);
  await page.evaluate(`(() => { document.querySelector('${row(id)}').scrollIntoView({ block: "center" }); return true; })()`);
  return id;
}

interface Shot {
  readonly name: string;
  /** Asked of the box where only the box can say it. */
  readonly hash: string | (() => Promise<string>);
  /** True once the page is drawn — not merely mounted. */
  readonly ready: string;
  /** `BASE` unless the picture is about a state `BASE` deliberately does not hold, as the Inbox's queue. */
  readonly base?: string;
  /** Phone only: the sheet is photographed where a thumb opens it. */
  readonly phoneOnly?: boolean;
  /** Phone only, taken in a scene of their own: each files a card and waits on the box, so the gallery stays inside its time. */
  readonly cards?: true;
  /** Phone only, drawn at this width in place of the phone's own. */
  readonly width?: number;
  /** Phone only, drawn in a window this tall in place of the phone's own: a short window stands in for the keyboard. */
  readonly height?: number;
  /** Something to press before the shutter: no hash opens a sheet. */
  readonly act?: (page: Page, snap: (name: string) => Promise<void>) => Promise<void>;
  /** Whatever `act` opened is still open when the next shot arrives on the same hash, which is no route change. */
  readonly undo?: (page: Page) => Promise<void>;
  /** Drawn in the scene of the small fixes, not the width's own. */
  readonly split?: true;
}

/** The fixture by the DNS name `gate::fixture_name` answers to, which `web/e2e/cdp.ts` maps to the writer's server. */
const NAMED_BASE = "https://box.example.test";

/** The panel of the line opened in place, with its buttons in the window and the add bar below them. */
const panelShown = async (page: Page): Promise<void> => {
  await page.evaluate(`document.querySelector(".rowacts").scrollIntoView({ block: "center" })`);
  await page.scrollSettled();
};

/**
 * The toast an act raised, put away so it stands over no picture. Waiting for its dwell to run out costs the undo
 * window (8 s); the next toast shows itself again.
 */
const toastAway = (page: Page): Promise<boolean> => page.evaluate(`(() => { document.getElementById("toast").hidden = true; return true; })()`);

/** True once the toast says `words`. */
const toastSays = (words: string): string => `(document.querySelector("#toast:not([hidden])")?.textContent ?? "").includes("${words}")`;

const SHOW = `[...document.querySelectorAll("#toast:not([hidden]) button")].find((b) => b.textContent.trim() === "Show")`;

/**
 * The page once `said` is true of it. A reading is shown by itself where it moves no row in view, and else waits behind
 * the line's Show, which may go while a press is aimed: so each look at the page presses it where it stands.
 */
const letIn = (page: Page, said: string): Promise<void> => page.waitFor(`${said} || (${SHOW}?.click(), false)`, { timeout: 15000 });

/** Undo from the toast of the act just done; the toast then says what it reversed. */
const undoFromToast = async (page: Page): Promise<void> => {
  await page.click("#toast:not([hidden]) .prosopon-toastact");
  await page.waitFor(toastSays("Undid: "), { timeout: 8000 });
};

const UNSENT = newsSays("not sent");

/** What the strip's row says of a copy that does not read, its act, and the question the act asks. */
const UNREAD = "A reset takes it";
const RESET = "Reset this copy from the box";
const ASKED = `${RESET}?`;

/** The refused change let go in the strip's panel, which is then quiet and shut. */
const letGoOfRefused = async (page: Page): Promise<void> => {
  await rowAct(page, "refused", "Let it go");
  await page.waitFor(NEWS_QUIET, { timeout: 15000 });
  await shutPanel(page);
};

/** How far `keptEdit` takes a todo's edit: the editor open, one character typed, saved with the box out of reach, then the box back. */
type Stage = "open" | "typed" | "kept" | "done";

let keptRun = 0;
let releaseKept: () => Promise<void> = async () => {};
let releaseGoing: () => Promise<void> = async () => {};

/** A todo added from the list, opened on its own page, and its body edited as far as `stage`. */
async function keptEdit(page: Page, stage: Stage): Promise<void> {
  await keptSteps(page, stage);
  await toastAway(page);
  await page.evaluate(`(() => { window.scrollTo(0, 0); return true; })()`);
}

async function keptSteps(page: Page, stage: Stage): Promise<void> {
  const word = ["one", "two", "three", "four", "five", "six"][keptRun] ?? `more${keptRun}`;
  keptRun += 1;
  const id = `keptdemo${word}`;
  await page.click(ADD_HANDLE);
  await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
  await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
  await page.type(".prosopon-sourcefield-text", `Kept demo ${word}`);
  await page.click(".addbtn");
  await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent === "added ${id}"`, { timeout: 8000 });
  await page.waitFor(`fetch("/api/todo/${id}").then((r) => r.ok)`, { timeout: 15000 });
  await page.evaluate(`(() => { location.hash = "#/todo/${id}"; return true; })()`);
  await page.waitFor(`document.querySelector(".todoview .todobody") !== null`, { timeout: 8000 });
  await openEditSheet(page);
  if (stage === "open") return;
  await page.type(`${EDIT_SHEET} .prosopon-sourcefield-text`, "!");
  await page.waitFor(`document.querySelector("${EDIT_SHEET} .markupfield.changed") !== null`, { timeout: 4000 });
  if (stage === "typed") return;
  // The toast of the add stands over the foot of the page, where Save is, until it is put away.
  await toastAway(page);
  releaseKept = await page.holdRequests(["/objects"]);
  await page.click(EDIT_SAVE);
  await page
    .waitFor(`document.querySelector(".todolead")?.textContent?.includes("!") === true`, { timeout: 15000 })
    .catch(async (e: unknown) => {
      const state = await page.evaluate<string>(
        `JSON.stringify({ lead: document.querySelector(".todolead")?.textContent, refusal: document.querySelector(".formrefusal")?.textContent, toast: document.querySelector("#toast:not([hidden])")?.textContent, field: document.querySelector("${EDIT_SHEET} .markupfield")?.className, save: document.querySelector("${EDIT_SHEET} .addbtn")?.getBoundingClientRect().toJSON(), height: innerHeight })`,
      );
      throw new Error(`${String(e)}; the page was ${state}`);
    });
  await page.waitFor(UNSENT, { timeout: 15000 });
  await toastAway(page);
  if (stage === "kept") return;
  await keptLetGo();
  await page.waitFor(`!(${UNSENT})`, { timeout: 15000 });
}

/** The box let through again, so the next scene starts from a page that can load. */
const keptLetGo = async (): Promise<void> => {
  const release = releaseKept;
  releaseKept = async () => {};
  await release();
};

/** The first fixture message, whose card is the triage agent's todo, by the hash the app's links name it by. */
const messageWithCard = async (): Promise<string> => {
  const found = await fetch(`${WRITE_BASE}/api/mail/search?q=${encodeURIComponent(`id:${cast.world.mail[0].msgid}`)}`);
  const { messages: [letter] }: MailSearchPayload = await found.json();
  assert.ok(letter, "the box holds the first fixture message");
  return `#/mail/${letter.hash}`;
};
const CARD = `.mailmessage .card[data-todo="${todos.agents.id}"]`;
const CARD_DRAWN = `document.querySelector('${CARD}') !== null`;
const TYPST_PANE = `document.querySelector(".typstframe .tinplace .tpanetitle") !== null`;
const PANE_DONE = `.typstframe .tinplace [data-intent^="done "]`;

/** The checklist of a todo page in the middle of the window, with no toast of an earlier shot standing over it. */
const checklistShown = async (page: Page): Promise<void> => {
  await toastAway(page);
  await page.evaluate(`document.querySelector(".checklist").scrollIntoView({ block: "center" })`);
  await page.scrollSettled();
};

/** The checklist line that `todo-checklist-ticked` ticked, which its undo ticks back. */
let ticked = 0;

/** True once the box holds checklist line `line` as `done`. */
const boxHolds = (line: number, done: boolean): string =>
  `fetch("/api/todo/${todos.checklist.id}").then((r) => r.json()).then((b) => b.entry.authored.subtodos[${line}].done === ${done})`;

/** Taps the checklist's line `line` and waits for the box to hold it as `done`. */
const tickedTo = async (page: Page, line: number, done: boolean): Promise<void> => {
  await page.click(`.checklist li:nth-child(${line + 1}) .prosopon-checkbox`);
  await page.waitFor(boxHolds(line, done), { timeout: 15000 });
};

/** The device reading is asked again as the page settles, so the last line is scrolled to once it has. */
const lastLine = async (page: Page): Promise<void> => {
  await page.evaluate(`new Promise((done) => setTimeout(done, 1500)).then(() => document.querySelector(".settingskey").scrollIntoView({ block: "end" }))`);
  await page.scrollSettled();
};

/** The store of situations, whose todos are priced by what they move. */
const PLANNED = required("E2E_BASE_PLANNED");

/** True once the list shows a priced row's gain, which comes with the box's prices after the rows. */
const PRICED = `document.querySelector("${ROWS} .rowlevels") !== null`;

/** The store whose situations stand under no group: no root, so the box sends no price. */
const UNROOTED = required("E2E_BASE_UNROOTED");
const SPLIT = required("E2E_BASE_SPLIT");
const WEIGHTED = required("E2E_BASE_WEIGHTED");
/** The store of one todo that two writers changed apart, in its words and in its number. */
const APART = required("E2E_BASE_APART");
/** The store with actions past their deadline. */
const STALL = required("E2E_BASE_STALL");

/**
 * ⚠️ The order matters: `otherchain` picks the second chain, whose fixture holds no open work, so it goes last and its
 * `undo` picks the first chain back.
 */
/**
 * The one proposed email every send shot taps: the box shows no repeat of an email it holds, so a second proposal of
 * it would never reach the Inbox. Each shot's `undo` leaves it closed again.
 */
let sendConversation: string | null = null;

async function proposedSend(page: Page): Promise<string> {
  if (sendConversation === null) sendConversation = await converse(page, WRITE_BASE, "propose the reply seen on a phone", "Untitled", click);
  else await page.navigate(`${WRITE_BASE}/#/secretary/${sendConversation}`);
  await page.waitFor(`document.querySelector(".proposal .act-send") !== null`, { timeout: 20000 });
  return sendConversation;
}

/** A conversation's card in the Inbox. */
const inboxCard = (conversation: string): string => `.inboxpage .proposal[data-conversation="${conversation}"]`;

/** No, then the details shut: the card as the next shot finds it. */
async function closeSend(page: Page, card: string): Promise<void> {
  await page.click(`${card} .act-cancelsend`);
  await page.click(`${card} .proposaldetails .prosopon-fold`);
  await page.waitFor(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "false"`, { timeout: 4000 });
}

/** The card of a proposed email tapped once at `width`, in its conversation. */
function sendInConversation(width: number): Shot {
  return {
    name: `conversation-send-${width}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    width,
    act: async (page: Page): Promise<void> => {
      await proposedSend(page);
      await tapAtTheFoot(page, ".proposal .act-send");
      await page.waitFor(`document.querySelector(".proposalconfirm") !== null`, { timeout: 4000 });
    },
    undo: (page: Page): Promise<void> => closeSend(page, ".proposal"),
  };
}


/** The email sent from its conversation: the words that follow "Yes, send it". Each run sends an email of its own. */
let sentRun = 0;

function sendingToast(width: number): Shot {
  return {
    name: `conversation-sending-${width}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    width,
    act: async (page: Page): Promise<void> => {
      const word = ["first", "second"][sentRun] ?? `more${sentRun}`;
      sentRun += 1;
      await converse(page, WRITE_BASE, `propose the ${word} reply sent from a phone`, "Untitled", click);
      await page.waitFor(`document.querySelector(".proposal .act-send") !== null`, { timeout: 20000 });
      await tapAtTheFoot(page, ".proposal .act-send");
      await page.waitFor(`document.querySelector(".proposal .act-send.confirming") !== null`, { timeout: 4000 });
      await page.click(".proposal .act-send.confirming");
      await page.waitFor(`(document.querySelector("#toast:not([hidden])")?.textContent ?? "") !== ""`, { timeout: 20000 });
    },
  };
}

/** Each card-state shot taps a card of changes of its own, filed for it. */
let cardRun = 0;

/** The todo that the newest of those cards adds, by which its title is found once it is settled. */
const cardName = (): string => `e2ecardstate${cardRun}`;

/** The selector of a fresh card of changes in the Inbox, opened at it. */
async function cardOfChanges(page: Page): Promise<string> {
  cardRun += 1;
  const name = cardName();
  rerunTriage("--hold", name);
  await openInbox(page, WRITE_BASE);
  const key = await page.evaluate<string>(
    `new Promise((found) => { const look = () => { const key = [...document.querySelectorAll('.inboxpage .proposal[data-conversation="triage"]')].find((c) => c.textContent.includes("${name}"))?.dataset.key; key ? found(key) : setTimeout(look, 100); }; look(); })`,
  );
  return `.inboxpage .proposal[data-key="${key}"]`;
}

/** The same card in the Inbox. */
function sendInInbox(width: number): Shot {
  let card: string;
  return {
    name: `inbox-send-${width}`,
    hash: "#/inbox",
    ready: `document.querySelector("#view h1") !== null`,
    base: WRITE_BASE,
    width,
    act: async (page: Page): Promise<void> => {
      const id = await proposedSend(page);
      await page.navigate(`${WRITE_BASE}/#/inbox`);
      card = inboxCard(id);
      await page.waitFor(`document.querySelector('${card} .act-send') !== null`, { timeout: 20000 });
      await tapAtTheFoot(page, `${card} .act-send`);
      await page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
    },
    undo: (page: Page): Promise<void> => closeSend(page, card),
  };
}

/**
 * A script that answers the worker's questions of the kinds `kinds` itself: held until `window.__release()` (then asked
 * of the real worker when `replay`), or answered with one failure in words. With `strand`, the unsent reading says two
 * unsent acts were made on what the box no longer holds, as the box's skeleton cannot be made to say it here.
 */
const workerAnswers = (mode: "hold" | "refuse", kinds: readonly string[], replay: boolean, strand = false): string => `(() => {
  const orig = Worker.prototype.postMessage;
  const held = [];
  const say = (w, id, v) => setTimeout(() => w.dispatchEvent(new MessageEvent("message", { data: { id, answer: { type: "Val", v }, outstanding: { waiting: [], refused: [] } } })), 30);
  window.__release = () => {
    Worker.prototype.postMessage = orig;
    if (${replay}) for (const [w, m] of held) orig.call(w, m);
    held.length = 0;
    return true;
  };
  Worker.prototype.postMessage = function (m, ...rest) {
    const t = m && m.question && m.question.type;
    if (${JSON.stringify(kinds)}.includes(t)) {
      if ("${mode}" === "hold") held.push([this, m]);
      else say(this, m.id, ["this browser kept 1 more unsent act since the reset was offered, so nothing was reset: look again at what it loses"]);
      return;
    }
    if (${strand} && t === "Unsent") {
      say(this, m.id, { todos: {}, acts: [], refused: [], stranded: 2, losses: ["a1", "a2"], waiting: 0, held: {} });
      return;
    }
    return orig.call(this, m, ...rest);
  };
  return true;
})()`;

/** Answers a todo's page with a title typst refused: no writer's door takes such a text, so no fixture can hold one. */
const TITLE_REFUSED = `(() => {
  const asked = window.fetch;
  window.fetch = async (path, init) => {
    const response = await asked(path, init);
    if (!response.ok || !/^\\/api\\/[^/]+\\/todo\\/[^/]+$/.test(String(path))) return response;
    const page = await response.json();
    const rich = page.entry.authored.rich;
    rich.body = { kind: "failed", name: rich.body.name };
    return new Response(JSON.stringify(page), { status: response.status, headers: response.headers });
  };
})()`;

/** The undo of the script a shot of the todo page put before every document, while that shot is up. */
let forget: (() => Promise<void>) | null = null;

const SHOTS: readonly Shot[] = [
  { name: "list", hash: "#/", ready: `document.querySelector("${ROWS}") !== null` },
  // A store that prices: each row's gain, and under its title each situation it moves, a line each.
  { name: "list-planned", hash: "#/", base: PLANNED, ready: PRICED },
  // A store that sends no price: a situation no group holds is a section of its own, the todos that move it stand under it, and the page waits until no chain is reported unread.
  { name: "list-unrooted", hash: "#/", base: UNROOTED, ready: `document.querySelector("${ROWS}") !== null && !document.body.innerText.includes("could not be read")` },
  // Two goals at the top.
  { name: "list-split", hash: "#/", base: SPLIT, ready: `document.querySelector("${ROWS}") !== null && !document.body.innerText.includes("could not be read")` },
  { name: "list-weighted", hash: "#/", base: WEIGHTED, ready: `document.querySelector("${ROWS}") !== null` },
  // A weighted group's own page: its parts by title, and how much each counts beside the others.
  { name: "todo-weighted-group", hash: "#/todo/home", base: WEIGHTED, ready: `document.querySelector(".todoview .groupparts .rationale") !== null` },
  // Two writers changed the todo apart: both versions of its words, and the notice of what settles them.
  {
    name: "todo-changed-apart",
    hash: `#/todo/${todos.flat.id}`,
    base: APART,
    ready: `document.querySelector(".conflictbox .candidates") !== null`,
    act: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector(".conflictbox").scrollIntoView({ block: "center" })`);
    },
  },
  // The fixture's two calendars of one Google account, on the day it learned them.
  { name: "calendar", hash: "#/calendar/2026-10-08", ready: `document.querySelector(".calendarpage .calendarweek")?.textContent?.includes("Family") === true`, phoneOnly: true },
  // A priced action's own page: what it does for the two goals it serves.
  { name: "todo-planned-roof", hash: "#/todo/roof", base: PLANNED, ready: `document.querySelector(".todoview .todomoves") !== null` },
  // An action that serves no goal.
  { name: "todo-planned-novel", hash: "#/todo/novel", base: PLANNED, ready: `document.querySelector(".todoview .todobody") !== null` },
  {
    name: "todo",
    hash: `#/todo/${todos.urgent.id}`,
    ready: `document.querySelector(".todoview .todobody") !== null`,
  },
  // A write the tab keeps at once: the host's busy mark lasts milliseconds, so there is no spinner to photograph.
  // Done on a todo's own page, before and once done; Reopen puts the todo back for the next scene.
  {
    name: "todo-done-before",
    hash: `#/todo/${todos.flat.id}`,
    ready: `document.querySelector(".actrow .act-done") !== null`,
    base: WRITE_BASE,
  },
  {
    name: "todo-done-after",
    hash: `#/todo/${todos.flat.id}`,
    ready: `document.querySelector(".actrow .act-done") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(".actrow .act-done");
      await page.waitFor(`document.querySelector(".actrow .act-reopen") !== null`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      await page.clickText(".actrow button", "Reopen");
      await page.waitFor(`document.querySelector(".actrow .act-done") !== null`, { timeout: 8000 });
    },
  },
  // A checklist line, before and after its tick: both pictures show the same lines, with no toast of an earlier shot
  // over them, and the line ticked is one that stood unticked. A second tick puts it back.
  {
    name: "todo-checklist-before",
    hash: `#/todo/${todos.checklist.id}`,
    ready: `document.querySelector(".checklist .prosopon-checkbox") !== null`,
    base: WRITE_BASE,
    act: checklistShown,
  },
  {
    name: "todo-checklist-ticked",
    hash: `#/todo/${todos.checklist.id}`,
    ready: `document.querySelector(".checklist .prosopon-checkbox") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await checklistShown(page);
      ticked = await page.evaluate<number>(`[...document.querySelectorAll(".checklist .prosopon-checkbox")].findIndex((c) => c.getAttribute("aria-checked") === "false")`);
      await page.click(`.checklist li:nth-child(${ticked + 1}) .prosopon-checkbox`);
      await page.waitFor(boxHolds(ticked, true), { timeout: 15000 });
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(`.checklist li:nth-child(${ticked + 1}) .prosopon-checkbox`);
      await page.waitFor(boxHolds(ticked, false), { timeout: 15000 });
    },
  },
  // The checklist starts with its first line ticked. Each tap waits for the box, so the world is left as it was found; the
  // quick pair is the page law `two_quick_ticks_keep_both`. The picture is of both lines ticked.
  {
    name: "todo-checklist-two-ticked",
    split: true,
    hash: `#/todo/${todos.checklist.id}`,
    ready: `document.querySelector(".checklist .prosopon-checkbox") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await checklistShown(page);
      for (const [line, done] of [[0, false], [0, true], [1, true]] as const) await tickedTo(page, line, done);
      for (const line of [0, 1]) await page.waitFor(boxHolds(line, true), { timeout: 15000 });
      await page.waitFor(`document.getElementById("toast")?.hidden !== false`, { timeout: 15000 });
    },
    undo: async (page: Page): Promise<void> => tickedTo(page, 1, false),
  },
  // A todo's body edited on its page: the field before and after its first keystroke, the edit kept on the device
  // with the box out of reach (the head shows the new words, and the bar at the top counts the write), and the box back
  // (the bar goes).
  ...(["open", "typed", "kept", "done"] as const).map(
    (stage): Shot => ({
      name: `todo-edit-${stage}`,
      hash: "#/",
      ready: `document.querySelector("${ROWS}") !== null`,
      base: WRITE_BASE,
      act: (page: Page): Promise<void> => keptEdit(page, stage),
      undo: keptLetGo,
    }),
  ),
  // What doing a todo gives its goals, with a deadline and without one.
  {
    name: "moves-linked",
    split: true,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const [situation, todo, long, calm, three] = ["tidiness", "sweepyard", "gardenready", "quietweek", "clearshed"];
      atTheTerminal(["situation", "add", situation, "--body", "Tidiness", "--level", "0.6", "--why", "Declared by the gallery."]);
      atTheTerminal(["todo", "add", todo, "--body", "Sweep the yard"]);
      atTheTerminal(["todo", "update", todo, "--moves", `+${situation}=0.7`]);
      // The lines are counted once the device holds what the terminal wrote and every ask for the thirty days is answered.
      const shown = async (id: string, curves: number, ...words: readonly string[]): Promise<void> => {
        await page.navigate(`${WRITE_BASE}/api/about`);
        const unrecord = await page.beforeEveryWorker(WORKER_QUESTIONS);
        try {
          await page.navigate(`${WRITE_BASE}/#/todo/${id}`);
          for (const said of ["Tidiness", ...words]) await page.waitFor(`document.querySelector(".todomoves")?.textContent.includes("${said}") === true`, { timeout: 15000 });
          await page.waitFor(`document.querySelector(".todomoves .stale") === null`, { timeout: 30000 });
          await thirtyAnswered(page);
          // The page draws an answer after the worker sends it.
          await page.evaluate(`new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(() => drawn(null))))`);
          await page.waitFor(`document.querySelectorAll(".todomoves .curve").length === ${curves}`, { timeout: 30000 });
        } finally {
          await unrecord();
        }
        await page.evaluate(`document.querySelector(".todomoves").scrollIntoView({ block: "center" })`);
      };
      await shown(todo, 0, "Now60%", "With this done70%");
      await snap("moves-linked-goal");
      const due = new Date(Date.now() + 7 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
      atTheTerminal(["todo", "update", todo, "--moves", `+${situation}=0.7/0.4`, "--due", due]);
      await shown(todo, 1, "With this done70%", "40%");
      await snap("moves-linked-due");
      const far = new Date(Date.now() + 40 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
      atTheTerminal(["todo", "update", todo, "--due", far]);
      await shown(todo, 0, "With this done70%", "If not done by ", "40%");
      await snap("moves-linked-far");
      atTheTerminal(["todo", "update", todo, "--due", due]);
      // Three goals that one missed day lowers, each by its own measure.
      atTheTerminal(["situation", "add", long, "--body", "The garden is ready before the first warm week of the spring", "--level", "0.45", "--why", "Declared by the gallery."]);
      atTheTerminal(["situation", "add", calm, "--body", "A quiet week", "--level", "0.5", "--why", "Declared by the gallery."]);
      atTheTerminal(["todo", "add", three, "--body", "Clear the shed"]);
      atTheTerminal(["todo", "update", three, "--moves", `+${situation}=0.8/0.48,+${long}=0.9/0.18,+${calm}=0.6/0.44`, "--due", due]);
      await shown(three, 3, "A quiet week", "18%");
      await page.evaluate(`{ const goals = document.querySelector(".todomoves"); goals.style.scrollMarginTop = "160px"; goals.scrollIntoView({ block: "start" }) }`);
      await snap("moves-linked-three");
    },
  },
  // The thirty days of a goal whose finished linked work moved its level, and of one that nothing moves; one with only effects has none.
  {
    name: "thirty",
    split: true,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const [goal, work, still, open] = ["tidyrooms", "scrubfloor", "waterplant", "airrooms"];
      atTheTerminal(["situation", "add", goal, "--body", "Tidy rooms", "--level", "0.3", "--why", "Declared by the gallery."]);
      atTheTerminal(["todo", "add", work, "--body", "Scrub the floor"]);
      atTheTerminal(["todo", "update", work, "--moves", `+${goal}=0.7`]);
      atTheTerminal(["todo", "done", work]);
      atTheTerminal(["todo", "add", still, "--body", "Water the plant", "--periodic-days", "20", "--from", "90", "--to", "30", "--rationale", "It dries out."]);
      // Before the group below: it is a second goal at the top, and a store with two ranks no todo.
      atTheTerminal(["todo", "add", open, "--body", "Air the rooms"]);
      atTheTerminal(["todo", "update", open, "--moves", `+${goal}=0.9`]);
      await page.navigate(`${WRITE_BASE}/api/about`);
      await page.navigate(`${WRITE_BASE}/#/todo/${open}`);
      const ranked = `document.querySelector(".todomoves")?.textContent.includes("Tidy rooms") === true`;
      await page.waitFor(ranked, { timeout: 30000 });
      // The words stand once shown: the device's older copy of the store must not take them off the page.
      const stands = async (name: string): Promise<void> => {
        await snap(name);
        assert.ok(await page.evaluate<boolean>(ranked), `${name}: the page no longer says which goal the todo helps`);
      };
      await stands("thirty-effects-top");
      await page.evaluate(`document.querySelector(".todomoves").scrollIntoView({ block: "start" })`);
      await stands("thirty-effects");
      // A group that holds the goal, and a goal that falls toward its date and the same work moved.
      const [group, other, falls] = ["keephouse", "mendshelf", "plantbeds"];
      atTheTerminal(["situation", "add", other, "--body", "Mend the shelf", "--level", "0.9", "--why", "Declared by the gallery."]);
      atTheTerminal(["todo", "add", group, "--body", "Keep the house"]);
      atTheTerminal(["todo", "update", group, "--members", `+${goal},+${other}`, "--mean", "-4"]);
      atTheTerminal(["todo", "add", falls, "--body", "Plant the beds", "--periodic-days", "20", "--from", "90", "--to", "30", "--rationale", "The season closes."]);
      const dig = "digbeds";
      atTheTerminal(["todo", "add", dig, "--body", "Dig the beds"]);
      atTheTerminal(["todo", "update", dig, "--moves", `+${falls}=0.7..`]);
      atTheTerminal(["todo", "done", dig]);
      for (const [id, name] of [[goal, "thirty-goal"], [still, "thirty-still"], [group, "thirty-group"], [falls, "thirty-falls"]] as const) {
        await page.navigate(`${WRITE_BASE}/api/about`);
        await page.navigate(`${WRITE_BASE}/#/todo/${id}`);
        await page.waitFor(`document.querySelector(".curvebox svg") !== null`, { timeout: 30000 });
        await snap(`${name}-top`);
        await page.evaluate(`document.querySelector(".pricebox").scrollIntoView({ block: "center" })`);
        await snap(name);
        await page.evaluate(`document.querySelector(".whytree").scrollIntoView({ block: "center" })`);
        await snap(`${name}-why`);
      }
    },
  },
  // The form that states what a todo does for its goals, on the Edit sheet: nothing linked, a refusal, two goals with a date, just tapped, on its way, saved, a goal taken off, kept with the box out of reach, and undone.
  {
    name: "moves-form",
    split: true,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const [near, long, todo] = ["evenings", "paperwork", "sortletters"];
      const declare = (id: string, body: string, level: string): void => {
        atTheTerminal(["situation", "add", id, "--body", body, "--level", level, "--why", "Declared by the gallery."]);
      };
      declare(near, "Free evenings", "0.6");
      declare(long, "Every paper of the house is where the next person who needs it will look for it first", "0.45");
      atTheTerminal(["todo", "add", todo, "--body", "Sort the letters"]);
      const centre = async (selector: string): Promise<void> => {
        await page.evaluate(`document.querySelector(${JSON.stringify(selector)}).scrollIntoView({ block: "center" })`);
      };
      const pick = async (goal: string, words: string): Promise<void> => {
        await page.type("#serves-find", words);
        await page.waitFor(`document.querySelectorAll(".servespicks .prosopon-button").length === 1`);
        await page.click(".servespicks .prosopon-button");
        await page.waitFor(`document.activeElement?.id === "serves-done-${goal}"`);
      };
      await page.navigate(`${WRITE_BASE}/#/todo/${todo}`);
      await openEditSheet(page);
      await page.waitFor(`document.getElementById("serves-find") !== null`);
      await centre(".serves");
      await snap("moves-form-nothing");
      await pick(near, "free eve");
      await page.type(`#serves-done-${near}`, "50");
      await page.click(EDIT_SAVE);
      await page.waitFor(`document.querySelector(".servesgoal .prosopon-field-said")?.textContent.includes("above 60%") === true`);
      await centre(".serves");
      await snap("moves-form-refused");
      await page.evaluate(`document.getElementById("serves-done-${near}").select()`);
      await page.type(`#serves-done-${near}`, "70");
      await pick(long, "every paper");
      await page.type(`#serves-done-${long}`, "65");
      const due = new Date(Date.now() + 7 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
      await page.clickText(`${EDIT_SHEET} [role=option]`, "Deadline");
      await page.waitFor(`document.getElementById("edit-due") !== null`);
      await page.evaluate(`(() => { const f = document.getElementById("edit-due"); f.value = "${due}"; f.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`);
      await page.waitFor(`document.getElementById("serves-missed-${long}") !== null`);
      await page.type(`#serves-missed-${long}`, "31");
      await page.click(EDIT_SAVE);
      await page.waitFor(`document.activeElement?.id === "serves-missed-${near}"`);
      await snap("moves-form-date");
      await page.type(`#serves-missed-${near}`, "53");
      await centre(".serves");
      await snap("moves-form-two");
      const release = await page.holdRequests(["/objects"]);
      await page.click(EDIT_SAVE);
      await page.waitFor(`document.querySelector("${EDIT_SHEET}") === null`);
      await snap("moves-form-tapped");
      await page.waitFor(UNSENT, { timeout: 15000 });
      await snap("moves-form-sent");
      await release();
      await page.waitFor(`document.querySelector(".todomoves")?.textContent.includes("With this done65%") === true`, { timeout: 15000 });
      await page.waitFor(`document.querySelector(".todomoves").textContent.includes("If not done by ")`);
      await centre(".todomoves");
      await snap("moves-form-saved");
      await openEditSheet(page);
      await page.waitFor(`document.querySelectorAll(".serveslevels .prosopon-button").length === 2`);
      await page.waitFor(`document.getElementById("edit-due").value === "${due}"`);
      await page.click(".serveslevels .prosopon-button");
      await page.waitFor(`document.querySelector(".servesgoal .servesnow")?.textContent === "Leaves when you save"`);
      await centre(".serves");
      await snap("moves-form-leaves");
      await page.block(["*/objects*"]);
      await page.click(EDIT_SAVE);
      await page.waitFor(UNSENT, { timeout: 15000 });
      await snap("moves-form-kept");
      await page.block([]);
      await page.waitFor(`document.querySelector(".todomoves")?.textContent.includes("Every paper") === false`, { timeout: 30000 });
      await centre(".todomoves");
      await snap("moves-form-undone");
    },
  },
  // The two ways to close a todo undone where it holds a goal down, and what each leaves of the goal.
  {
    name: "moves-ended",
    split: true,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      for (const [verb, goal, todo] of [["cancel", "drycellar", "pumpcellar"], ["moot", "warmporch", "sealporch"]] as const) {
        atTheTerminal(["situation", "add", goal, "--body", goal === "drycellar" ? "A dry cellar" : "A warm porch", "--level", "0.4", "--why", "Declared by the gallery."]);
        atTheTerminal(["todo", "add", todo, "--body", goal === "drycellar" ? "Pump out the cellar" : "Seal the porch"]);
        atTheTerminal(["todo", "update", todo, "--moves", `+${goal}=0.8`]);
        await page.navigate(`${WRITE_BASE}/api/about`);
        await page.navigate(`${WRITE_BASE}/#/todo/${todo}`);
        await page.waitFor(`document.querySelector(".actrow .act-${verb}") !== null`, { timeout: 30000 });
        await page.evaluate(`document.querySelector(".actrow").scrollIntoView({ block: "center" })`);
        await snap(`moves-ended-${verb}-asks`);
        await page.click(`.actrow .act-${verb}`);
        await page.waitFor(`document.querySelector(".actrow .act-reopen") !== null`, { timeout: 15000 });
        await snap(`moves-ended-${verb}`);
        const level = verb === "cancel" ? "40%" : "80%";
        await page.navigate(`${WRITE_BASE}/#/todo/${goal}`);
        await page.waitFor(`document.querySelector(".pricebox")?.textContent.includes("${level}") === true`, { timeout: 30000 });
        await page.evaluate(`document.querySelector(".whytree").scrollIntoView({ block: "center" })`);
        await snap(`moves-ended-${verb}-goal`);
      }
    },
  },
  // Add a subtodo over typed words: the sheet keeps them.
  {
    name: "add-subtodo-kept",
    split: true,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(ADD_HANDLE);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
      await page.type(".prosopon-sourcefield-text", "Renew the lease");
      await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
      await openInPlace(page, todos.checklist.id);
      await page.clickText(`${rowActs(todos.checklist.id)} .prosopon-button`, "Add a step");
      await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
      await page.waitFor(`document.querySelector(".prosopon-sourcefield-text").value === "Renew the lease"`);
    },
    undo: async (page: Page): Promise<void> => {
      // The words typed are a draft the device keeps, so they are deleted before the sheet is closed.
      await page.evaluate(`(() => { const f = document.querySelector(".prosopon-sourcefield-text"); f.focus(); f.select(); return true; })()`);
      await page.press("Backspace");
      await page.waitFor(`document.querySelector(".prosopon-sourcefield-text").value === ""`);
      await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
    },
  },
  // The source field's states, in the add sheet: a completion open, the hover line, a source that does not compile, and a
  // compile too slow to be kept (the last page stays, with the field's own words).
  ...(
    [
      { name: "field-completion", text: "#ci", wait: `document.querySelector(".prosopon-sourcefield-menu:not([hidden]) .prosopon-sourcefield-item") !== null` },
      { name: "field-hover", text: "#circle", wait: `(document.querySelector(".prosopon-sourcefield-hover:not([hidden])")?.textContent ?? "") !== ""`, key: "ArrowLeft" },
      { name: "field-broken", text: "Renew the *passport* ] today", wait: `document.querySelector(".prosopon-sourcefield-problems li") !== null` },
      {
        name: "field-slow",
        text: "#let n = 0\n#for i in range(3000) { for j in range(3000) { for k in range(300) { n += 1 } } }",
        wait: `document.querySelector(".prosopon-sourcefield-problems")?.textContent?.includes("took too long") === true`,
      },
    ] as const
  ).map(
    (field): Shot => ({
      name: field.name,
      hash: "#/",
      ready: `document.querySelector("${ROWS}") !== null`,
      base: WRITE_BASE,
      phoneOnly: true,
      act: async (page: Page): Promise<void> => {
        await page.click(ADD_HANDLE);
        await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
        await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
        if (field.name === "field-slow") {
          // A source set whole after the compiler has answered once: its limit starts at the first answer, so keys typed one by one would not reach it.
          await page.type(".prosopon-sourcefield-text", "ok");
          await page.waitFor(`document.querySelector(".prosopon-sourcefield-preview")?.textContent?.includes("ok") === true`, { timeout: 30000 });
          await page.evaluate(`(() => { const f = document.querySelector(".prosopon-sourcefield-text"); f.value = ${JSON.stringify(field.text)}; f.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`);
        } else await page.type(".prosopon-sourcefield-text", field.text);
        if ("key" in field) {
          // The key moves the caret only when no menu is open, and the menu opens when the answer to the typing arrives, so the answer is awaited and an open menu shut first.
          await page.waitFor(`document.querySelector(".prosopon-sourcefield-preview")?.dataset.preview === "Current"`, { timeout: 30000 });
          if ((await page.evaluate(`document.querySelector(".prosopon-sourcefield-menu:not([hidden])") !== null`)) === true) await page.press("Escape");
          await page.press(field.key);
        }
        await page.waitFor(field.wait, { timeout: 30000 });
      },
      undo: async (page: Page): Promise<void> => {
        await page.evaluate(`(() => { const f = document.querySelector(".prosopon-sourcefield-text"); f.focus(); f.select(); return true; })()`);
        await page.press("Backspace");
        await page.waitFor(`document.querySelector(".prosopon-sourcefield-text").value === ""`);
        await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
        await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
      },
    }),
  ),
  // The search open over every todo, in place of the page's two parts.
  {
    name: "list-search",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    act: async (page: Page): Promise<void> => {
      await openSearch(page);
      await page.type("#search", "the");
      await page.waitFor(`document.querySelector(".found") !== null`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".headtap[aria-label='Close the search']");
      await page.waitFor(`document.querySelector(".found") === null`);
    },
  },
  // A line opened in place: its acts under its title, the title not printed twice.
  {
    name: "list-opened",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await openInPlace(page, todos.urgent.id);
      await panelShown(page);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(rowTitle(todos.urgent.id));
      await page.waitFor(`document.querySelector(".rowacts") === null`);
    },
  },
  // The last line of the list at the window's foot, before and after it is opened: its acts stand above the bottom line.
  {
    name: "list-foot",
    hash: "#/",
    ready: `document.querySelectorAll("${ROWS}").length > 1`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.evaluate(`window.scrollTo(0, document.documentElement.scrollHeight)`);
      await page.scrollSettled();
    },
  },
  {
    name: "list-foot-opened",
    hash: "#/",
    ready: `document.querySelectorAll("${ROWS}").length > 1`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.evaluate(`window.scrollTo(0, document.documentElement.scrollHeight)`);
      await page.scrollSettled();
      const last = await page.evaluate<string>(`(() => { const rows = [...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")]; return rows[rows.length - 1].getAttribute("data-todo"); })()`);
      await openInPlace(page, last);
      await page.scrollSettled();
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(`${ROWS} .prosopon-unfolds-title[aria-expanded="true"]`);
      await page.waitFor(`document.querySelector(".rowacts") === null`);
    },
  },
  // The acts of a todo, drawn alike in the list's panel, on the todo's page and on a message's card: the same buttons
  // before, a toast with Undo once Done, and a toast that says what the Undo reversed. Undo from the toast restores the
  // todo, so the next scene starts from the box's own state.
  {
    name: "list-opened-before",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await openInPlace(page, todos.high.id);
      await panelShown(page);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(rowTitle(todos.high.id));
      await page.waitFor(`document.querySelector(".rowacts") === null`);
    },
  },
  {
    name: "list-opened-done",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await doneFromList(page, todos.high.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
    },
    undo: undoFromToast,
  },
  {
    name: "list-opened-undone",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await doneFromList(page, todos.high.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await undoFromToast(page);
    },
  },
  {
    name: "todo-done-undone",
    hash: `#/todo/${todos.flat.id}`,
    ready: `document.querySelector(".actrow .act-done") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(".actrow .act-done");
      await page.waitFor(`document.querySelector(".actrow .act-reopen") !== null`, { timeout: 8000 });
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await undoFromToast(page);
      await page.waitFor(`document.querySelector(".actrow .act-done") !== null`, { timeout: 8000 });
    },
  },
  { name: "mail-list", hash: "#/mail?q=tag%3Anew", base: WRITE_BASE, ready: `document.querySelector(".mailpage .maillist li") !== null`, phoneOnly: true },
  { name: "mail-letter", hash: messageWithCard, base: WRITE_BASE, ready: CARD_DRAWN, phoneOnly: true },
  // A message's card of a todo it started: Done, Cancel and Confirm (the triage agent wrote it), as the panel offers them.
  {
    name: "message-card-before",
    hash: messageWithCard,
    ready: CARD_DRAWN,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await toastAway(page);
      await page.waitFor(`document.querySelector('${CARD} .act-done') !== null`, { timeout: 8000 });
    },
  },
  {
    name: "message-card-done",
    hash: messageWithCard,
    ready: CARD_DRAWN,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(`${CARD} .act-done`);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
    },
    undo: undoFromToast,
  },
  {
    name: "message-card-undone",
    hash: messageWithCard,
    ready: CARD_DRAWN,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(`${CARD} .act-done`);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await undoFromToast(page);
    },
  },
  // The add sheet refusing a todo with no words: the field says so where it is.
  {
    name: "add-sheet-refused",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(ADD_HANDLE);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
      await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
      await page.click(".addbtn");
      await page.waitFor(`[...document.querySelectorAll("[data-layer=add] .formrefusal")].some((p) => !p.hidden)`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
    },
  },
  {
    name: "add-sheet-keyboard",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    width: 360,
    height: 400,
    act: async (page: Page): Promise<void> => {
      await page.click(ADD_HANDLE);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
      await page.type(".prosopon-sourcefield-text", "Renew the lease");
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
    },
  },
  // The foot of the page with a notice on it: over the add sheet, above a composer of five lines, and in the tile it
  // was raised from.
  {
    name: "add-sheet-notice",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await doneFromList(page, todos.high.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await page.click(ADD_HANDLE);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
      await undoFromToast(page);
    },
  },
  {
    name: "composer-notice",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const id = await freshConversation(page, WRITE_BASE);
      await page.evaluate(`location.hash = "#/"`);
      await page.waitFor(`document.querySelector("${ROWS}") !== null`);
      await doneFromList(page, todos.high.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await page.evaluate(`location.hash = "#/secretary/${id}"`);
      await page.waitFor(`document.querySelector("#compose") !== null`);
      await page.type("#compose", "Which bills fall due\nthis week, and which\nof them are already\npaid from the joint\naccount?");
    },
    undo: undoFromToast,
  },
  {
    name: "new-conversation-keyboard",
    hash: "#/secretary/default",
    ready: `document.querySelector(".pagetitle") !== null`,
    base: WRITE_BASE,
    width: 360,
    height: 330,
    act: async (page: Page): Promise<void> => {
      const id = await freshConversation(page, WRITE_BASE);
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`);
      await page.type("#compose", "Which bills fall due\nthis week?");
    },
  },
  {
    name: "answered-conversation-keyboard",
    hash: "#/secretary/default",
    ready: `document.querySelector(".pagetitle") !== null`,
    base: WRITE_BASE,
    width: 360,
    height: 330,
    act: async (page: Page): Promise<void> => {
      await converse(page, WRITE_BASE, "give me a rendered answer", "Untitled", click);
      await page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
      await page.evaluate(`document.querySelector("#compose").focus()`);
    },
  },
  {
    name: "new-conversation-sideways",
    hash: "#/secretary/default",
    ready: `document.querySelector(".pagetitle") !== null`,
    base: WRITE_BASE,
    width: 844,
    height: 390,
    act: async (page: Page): Promise<void> => {
      const id = await freshConversation(page, WRITE_BASE);
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`);
      await page.evaluate(`document.activeElement?.blur()`);
    },
  },
  {
    name: "inbox",
    hash: "#/inbox",
    ready: `document.querySelector("#view h1") !== null`,
    // `BASE`'s Inbox is empty on purpose (`destinations.test.ts`), and a queue is worth photographing with something in it.
    base: PROPOSED_BASE,
  },
  // The Inbox as the owner meets it, the box's own setup cards one closed row after the work; then that row and a card opened.
  {
    name: "inbox-write",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"] .proposal') !== null`,
    base: WRITE_BASE,
  },
  // A card holding a 64-character digest, folded and with its details open: the token wraps inside the card at phone width.
  {
    name: "inbox-long-token",
    split: true,
    hash: "#/inbox",
    ready: `document.querySelector("#view h1") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const id = await longDigestCard(page, click);
      await page.navigate(`${WRITE_BASE}/#/inbox`);
      const card = inboxCard(id);
      await page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 20000 });
      await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
      await snap("inbox-long-token-folded");
      await page.click(`${card} .proposaldetails .prosopon-fold`);
      await page.waitFor(`document.querySelector('${card} .proposaldetails .prosopon-fold').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
      await snap("inbox-long-token-open");
    },
  },
  // The secretary's withdrawals offered back: one whose changes build, one whose changes no longer build (no yes), and
  // one the box refused for good after a tap (no Try again).
  ...[
    ["inbox-undo", ".proposal-standing:not(:has(.proposalproblem))"],
    ["inbox-undo-stale", ".proposal-standing:has(.proposalproblem)"],
    ["inbox-undo-refused", ".proposal-refused"],
  ].map(([name, state]): Shot => {
    const card = `.inboxpage .proposal.proposal-act-restore${state ?? ""}[data-conversation="undo"]`;
    return {
      name: name ?? "inbox-undo",
      hash: "#/inbox",
      ready: `document.querySelector('${card}') !== null`,
      base: WRITE_BASE,
      act: async (page: Page): Promise<void> => {
        await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
      },
    };
  }),
  {
    name: "inbox-setup-open",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"] .setupgroup') !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .setupgroup .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .setupgroup .prosopon-fold").getAttribute("aria-expanded") === "true"`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .setupgroup .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .setupgroup .prosopon-fold").getAttribute("aria-expanded") === "false"`);
    },
  },
  // The client of a bundle's two Gmail tables is asked for once, in the bundle's words: each of its two secrets.
  ...(["id", "secret"] as const).map((part): Shot => ({
    name: `inbox-client-${part}`,
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"] .setupgroup') !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .setupgroup .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .setupgroup .prosopon-fold").getAttribute("aria-expanded") === "true"`);
      await page.evaluate(`[...document.querySelectorAll(".inboxpage .setupgroup .proposal")].find((card) => (card.textContent ?? "").includes("client ${part} of"))?.scrollIntoView({ block: "center" })`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .setupgroup .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .setupgroup .prosopon-fold").getAttribute("aria-expanded") === "false"`);
    },
  })),
  {
    name: "inbox-card-open",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"] > .proposal .proposaldetails') !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .proposals > .proposal .proposaldetails .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .proposals > .proposal .proposaldetails .prosopon-fold").getAttribute("aria-expanded") === "true"`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .proposals > .proposal .proposaldetails .prosopon-fold");
      await page.waitFor(`document.querySelector(".inboxpage .proposals > .proposal .proposaldetails .prosopon-fold").getAttribute("aria-expanded") === "false"`);
    },
  },
  // A dismissal the box has not taken: the hand-over fails, and the card leaves while the tap stays on this device alone.
  {
    name: "inbox-tap-unsent",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    split: true,
    act: async (page: Page): Promise<void> => {
      const card = await answerable(page);
      await page.click(`${card} .act-dismiss`);
      await page.type(`${card} [data-field^=reason]`, "not this week");
      await page.attachWorkers();
      await page.block(["*/api/stores/inbox/letters*"]);
      try {
        await page.click(`${card} .act-dismiss.confirming`);
        await page.waitFor(`document.querySelector('${card}') === null`, { timeout: 8000 });
      } catch (error: unknown) {
        // The next shot's pages hand their writes over again.
        await page.block([]);
        throw error;
      }
      await page.waitFor(newsSays("1 not sent"), { timeout: 15000 });
      await page.evaluate(`window.scrollTo(0, 0)`);
    },
    // The box takes the dismissal before the next shot, whose page a move of the stores would draw again under it.
    undo: async (page: Page): Promise<void> => {
      await page.block([]);
      await page.reload();
      await page.waitFor(`document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null && ${NEWS_QUIET}`, { timeout: 15000 });
    },
  },
  // A dismissal pressed with no reason: the card keeps its question, and the toast says what it lacks.
  {
    name: "inbox-why-first",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const card = ".inboxpage .proposals > .proposal.proposal-standing";
      await page.waitFor(`document.querySelector('${card} .act-dismiss') !== null`, { timeout: 15000 });
      await page.click(`${card} .act-dismiss`);
      await page.click(`${card} .act-dismiss.confirming`);
      await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent?.startsWith("Say why first") === true`, { timeout: 8000 });
      await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".inboxpage .act-canceldismiss");
    },
  },
  // Done, before: the line opened in place, with its acts under it.
  {
    name: "todos-before",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await openInPlace(page, todos.high.id);
      await page.waitFor(`document.querySelector('${rowDone(todos.high.id)}') !== null`, { timeout: 8000 });
      await panelShown(page);
      await toastAway(page);
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(`${rowTitle(todos.high.id)}`);
    },
  },
  // Done, just tapped: the line is gone, the list has closed up, the pile counts it, and the notice offers Undo.
  {
    name: "todos-tapped",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      releaseSending = await page.holdRequests(["/objects"]);
      await doneFromList(page, todos.urgent.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      await undoFromToast(page);
      await releaseSending();
    },
  },
  // Done, on its way: the pile, opened, holds the item and says so; nothing else on the page does.
  {
    name: "todos-onway",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await addedForDemo(page, "sending");
      releaseSending = await page.holdRequests(["/objects"]);
      await doneFromList(page, id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await toastAway(page);
      await page.waitFor(`${piledSays(id)} === "on its way"`, { timeout: 8000 });
      await page.evaluate(`document.querySelector(".settledtoday").scrollIntoView({ block: "center" })`);
    },
    undo: async (page: Page): Promise<void> => {
      await releaseSending();
      await page.waitFor(`${ON_ITS_WAY} === 0`, { timeout: 15000 });
    },
  },
  // Done, taken by the box: the item says when.
  {
    name: "todos-done",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await addedForDemo(page, "taken");
      await doneFromList(page, id, click);
      await toastAway(page);
      await page.waitFor(`${piledSays(id)} !== "" && ${piledSays(id)} !== "on its way"`, { timeout: 15000 });
      await page.evaluate(`document.querySelector(".settledtoday").scrollIntoView({ block: "center" })`);
    },
  },
  // Done, then undone from the notice: the line is back in the list at once and the pile has let go of it.
  {
    name: "todos-undone",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await doneFromList(page, todos.flat.id, click);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await undoFromToast(page);
      await page.waitFor(`document.querySelector('${row(todos.flat.id)}') !== null`, { timeout: 8000 });
    },
  },
  // A device that never heard the fold, and the box refuses it: the list says why and offers Retry.
  {
    name: "todos-fold-failed",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => void (await foldRefused(page)),
    undo: foldRestored,
  },
  // Retry just pressed: the box has not answered, and the button is busy.
  {
    name: "todos-fold-retrying",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await foldRefused(page);
      // Held in place of the refusal with no gap between: a page the box answers again asks for itself, and the line would be gone.
      held = await page.holdRequests(["/api/"]);
      await page.click("#view .problem .prosopon-tap");
      await page.untilHeld();
      // The busy mark dims the control only after 300 ms.
      await new Promise((done) => setTimeout(done, 700));
    },
    undo: foldRestored,
  },
  // Retry answered with the same refusal: the same words, and Retry is there to press again.
  {
    name: "todos-fold-refused-again",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await foldRefused(page);
      await page.click("#view .problem .prosopon-tap");
      await page.untilFailed();
      await refusedShown(page);
    },
    undo: foldRestored,
  },
  // The box answers on the next press: the list is drawn and the line is gone.
  {
    name: "todos-fold-done",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await foldRefused(page);
      // Held while Retry is pressed and let through after, for the same reason: no moment when the box answers and the line is not there.
      const release = await page.holdRequests(["/api/"]);
      await page.click("#view .problem .prosopon-tap");
      await release();
      // Polled inside the page: `waitFor` stops a page that says "Could not load", which this one does until the box answers.
      await page.evaluate(`new Promise((done) => { const t = setInterval(() => { if (document.querySelector("${ROWS}") !== null && document.querySelector("#view .problem") === null) { clearInterval(t); done(true); } }, 50); })`);
    },
    undo: foldRestored,
  },
  // Done, refused for good: the row is open again, and the strip names the refusal once, in the box's words.
  {
    name: "todos-refused",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => void (await doneThenRefused(page)),
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await letGoOfRefused(page);
    },
  },
  // The same refusal, the todo's own row: open again, with no mark that it was sent, while the line still stands above.
  {
    name: "todos-refused-row",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const id = await doneThenRefused(page);
      await toastAway(page);
      // The row stands missing for a moment while the page settles after the refusal.
      await page.waitFor(`document.querySelector('${row(id)}') !== null`, { timeout: 15000 });
      await page.evaluate(`(() => { document.querySelector('${row(id)}').scrollIntoView({ block: "center" }); return true; })()`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await letGoOfRefused(page);
    },
  },
  // A row past its deadline, open, Done tapped: it asks for the day, and says where each goal stands with that day.
  {
    name: "todos-late",
    hash: "#/",
    ready: PRICED,
    base: STALL,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => void (await lateAsked(page)),
  },
  // The same row after the box refused that Done for good: open again, with the refusal named on it. Undone, the same Done
  // is given again on the refused row, and once more after the refusal is let go: each time it is posted, and the page says
  // what the box answered.
  {
    name: "todos-late-refused",
    hash: "#/",
    ready: PRICED,
    base: STALL,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const id = await lateAsked(page);
      await page.refuseObjects(["/objects"], "this device may not complete todos here");
      await page.clickText(`${row(id)} .latequestion .prosopon-button`, "Save");
      await page.waitFor(`document.querySelector('${row(id)} .rowrefused') !== null`, { timeout: 15000 });
      await toastAway(page);
      await page.evaluate(`(() => { document.querySelector('${row(id)}').scrollIntoView({ block: "center" }); return true; })()`);
    },
    undo: async (page: Page): Promise<void> => {
      const refused = `document.querySelector('${row("jars")} .rowrefused')`;
      const giveAgain = async (): Promise<void> => {
        await page.clickText(`${row("jars")} .lateanswers .prosopon-button`, "Done");
        await page.clickText(`${row("jars")} .latequestion .prosopon-button`, "Save");
      };
      // Other words, so that the row can only say them once the second post was answered.
      await page.refuseObjects(["/objects"], "this device still may not complete todos here");
      await giveAgain();
      await page.waitFor(newsSays("1 change refused"), { timeout: 15000 });
      await letIn(page, `(${refused}?.textContent ?? "").includes("this device still may not complete todos here")`);
      await toastAway(page);
      await openInPlace(page, "jars");
      await page.refuseObjects(["/objects"], "this device may not complete todos here");
      await letGoOfRefused(page);
      await letIn(page, `${refused} === null`);
      await giveAgain();
      await page.waitFor(newsSays("1 change refused"), { timeout: 15000 });
      await page.resumeRequests();
      await letGoOfRefused(page);
    },
  },
  // A card answer the box takes but refuses, as the strip names it: "1 change refused", then the panel with the box's words
  // and Open; and a card answer the box keeps until this device is trusted: "1 not sent" and the way to Settings.
  ...(["refused", "trust"] as const).map((stage): Shot => ({
    name: `outbox-${stage}`,
    hash: "#/inbox",
    ready: `document.querySelector("#view h1") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await proposedSend(page);
      await page.navigate(`${WRITE_BASE}/#/inbox`);
      const card = inboxCard(id);
      await page.waitFor(`document.querySelector('${card} .act-dismiss') !== null`, { timeout: 20000 });
      if (stage === "refused") await page.refuseObjects(["/api/stores/inbox/letters"], "this device may not answer cards here");
      else await page.awaitTrust(["/api/stores/inbox/letters"]);
      await page.click(`${card} .act-dismiss`);
      await page.waitFor(`document.querySelector('${card} [data-field^=reason]') !== null`, { timeout: 4000 });
      await page.type(`${card} [data-field^=reason]`, "not wanted");
      await page.click(`${card} .act-dismiss.confirming`);
      await page.waitFor(newsSays(stage === "refused" ? "1 change refused" : "1 not sent"), { timeout: 15000 });
      await page.evaluate(`window.scrollTo(0, 0)`);
      await openPanel(page);
      if (stage === "trust") await page.waitFor(`${panelRow("waits until this device is trusted, in Settings.")} !== undefined`, { timeout: 15000 });
    },
    undo: (page: Page): Promise<void> => dropTaps(page),
  })),
  // The same refusal after the reader let go of it: the line is gone and the todo reads as it did before the tap.
  {
    name: "todos-refused-reset",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await doneThenRefused(page);
      await page.resumeRequests();
      await letGoOfRefused(page);
      // The toast of the refusal goes first, then the picture is of the todo as it was before the tap.
      await toastAway(page);
      // The row stands missing for a moment while the page settles after the refusal.
      await page.waitFor(`document.querySelector('${row(id)}') !== null`, { timeout: 15000 });
      await page.evaluate(`(() => { document.querySelector('${row(id)}').scrollIntoView({ block: "center" }); return true; })()`);
    },
  },
  {
    // A deferral as a curve, flat at 100% until the date and then the term it deferred, authored here so the picture
    // proves the write path draws it.
    name: "deferred-graph",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = "deferralgraphdemo";
      // The fold, not the screen: a deferred todo is fully fulfilled and its group may be folded.
      const exists = await page.evaluate<boolean>(
        `fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "${id}"))`,
      );
      if (!exists) {
        await page.click(ADD_HANDLE);
        await page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
        await page.waitFor(`document.activeElement?.className.includes("sourcefield-text") === true`);
        await page.type(".prosopon-sourcefield-text", "Deferral graph demo");
        // Only a todo with a term can be deferred, and a new todo has one only as a cycle.
        await page.type("#sheet-days", "7");
        await page.click(".addbtn");
        await page.waitFor(`document.querySelector('${row(id)}') !== null`, { timeout: 8000 });
        // The row is the replica's, drawn before the push, and the todo page asks the box: without the toast it can open on a 404.
        await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent === "added ${id}"`, { timeout: 8000 });
      }
      await page.evaluate(`location.hash = "#/todo/${id}"`);
      await page.waitFor(`${HERE} === "#/todo/${id}"`);
      await page.waitFor(`document.querySelector(".deferbox .prosopon-fold") !== null`, { timeout: 4000 });
      await page.click(".deferbox .prosopon-fold");
      await page.waitFor(`document.querySelector(".deferbox .prosopon-fold")?.getAttribute("aria-expanded") === "true"`, { timeout: 2000 });
      // A defer to an already-deferred date replaces the outer deferral (`authoring::defer`'s law), so a rerun is harmless.
      const future = new Date(Date.now() + 30 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
      await page.evaluate(`(() => {
        const node = document.querySelector(".deferbox input[type=date]");
        node.value = "${future}";
        node.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      })()`);
      await page.click(".deferbox .addbtn");
      await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent?.includes("Put off to") === true`, {
        timeout: 4000,
      });
      await page.waitFor(`document.querySelector(".curvebox .curveplot") !== null`, { timeout: 8000 });
    },
  },
  // A deferral the box refuses, on the todo `deferred-graph` made: typing, refused (the box's words under the date, the
  // page where it was), the next edit (the words gone). Taken after `deferred-graph`, which authors the todo.
  {
    name: "defer-done",
    hash: "#/todo/deferralgraphdemo",
    ready: `document.querySelector(".deferbox .prosopon-fold") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const open = `document.querySelector(".deferbox .prosopon-fold")?.getAttribute("aria-expanded") === "true"`;
      if (!(await page.evaluate<boolean>(open))) await page.click(".deferbox .prosopon-fold");
      await page.waitFor(open, { timeout: 2000 });
      const day = (value: string): string => `(() => {
        const node = document.querySelector(".deferbox input[type=date]");
        node.value = "${value}";
        node.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      })()`;
      await page.evaluate(day("2020-01-01"));
      await toastAway(page);
      await snap("defer-typing");
      await page.click(".deferbox .addbtn");
      await page.waitFor(`document.querySelector(".deferbox .prosopon-field-said") !== null`, { timeout: 4000 });
      await snap("defer-refused");
      await page.evaluate(day("2020-01-02"));
      await page.waitFor(`document.querySelector(".deferbox .prosopon-field-said") === null`, { timeout: 4000 });
      await snap("defer-edited");
      await page.evaluate(day(new Date(Date.now() + 60 * 24 * 60 * 60 * 1000).toISOString().slice(0, 10)));
      await page.click(".deferbox .addbtn");
      await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent?.includes("Put off to") === true`, { timeout: 4000 });
    },
  },
  // The conversation's rename open: its field, Rename and the new Cancel.
  {
    name: "conversation-rename",
    hash: "#/secretary/default",
    ready: `document.querySelector(".convhead .act-rename") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(".convhead .act-rename");
      await page.waitFor(`document.querySelector(".convhead .act-cancelrename") !== null`, { timeout: 4000 });
    },
    undo: async (page: Page): Promise<void> => {
      await page.click(".convhead .act-cancelrename");
      await page.waitFor(`document.querySelector(".convhead .act-rename") !== null`, { timeout: 4000 });
    },
  },
  // The fixture's `repo` is a temp dir, so no secretspec and no endpoint: the ceiling is absent here.
  { name: "about", hash: "#/about", ready: `document.querySelector(".aboutversion") !== null` },
  // The page of reads in each standing it can be in: shown (the shot above), loading while the box holds the answer, refused
  // in the box's words, and with only its releases refused.
  {
    name: "about-standings",
    hash: "#/about",
    ready: `document.querySelector(".aboutversion") !== null`,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      const fresh = async (): Promise<void> => {
        await page.navigate("about:blank");
        await page.navigate(`${BASE}/#/about`);
      };
      // The box not being reached is the page saying "Could not load" to the harness, which ends every other wait; here it is the picture.
      app.page.endWaitsWhen(null);
      held = await page.holdRequests(["/api/about", "/api/releases"]);
      await fresh();
      await page.waitFor(`document.querySelector(".readspage .prosopon-awaiting") !== null && document.querySelector(".readspage .pagetitle") !== null`, { timeout: 20000 });
      await snap("about-loading");
      await held();
      held = async () => {};
      await page.waitFor(`document.querySelector(".aboutversion") !== null`, { timeout: 20000 });
      // About refused in the box's words: its question stands in them, and nothing else on the page is taken offline.
      await page.answerAsUnprocessable(["/api/about"], "The box does not say what it runs.");
      await fresh();
      await page.waitFor(`document.querySelector(".readspage .problem") !== null`, { timeout: 20000 });
      await snap("about-refused");
      // Only the releases refused: the other answer stays on the page.
      await page.resumeRequests();
      await page.answerAsUnprocessable(["/api/releases"], "The box does not list its releases.");
      await fresh();
      await page.waitFor(`document.querySelector(".aboutversion") !== null && document.querySelector(".readspage .settingshealth-failing") !== null`, { timeout: 20000 });
      await snap("about-releases-refused");
      // Behind, the tab's last reading under the line that says the box could not be reached, is not drawn here: the harness
      // cannot lose the box while the page holds an answer (every try to fail it ends in the page that could not load).
      await page.resumeRequests();
      app.page.endWaitsWhen(COULD_NOT_LOAD);
    },
  },
  { name: "briefings", hash: "#/briefings", base: PROPOSED_BASE, ready: `document.querySelector(".briefingspage .prosopon-item") !== null` },
  // An answer whose sentences name todos and a card: two in one sentence, one not held, one whose name wraps.
  {
    name: "briefing-today",
    hash: "#/briefings/today",
    base: PROPOSED_BASE,
    ready: `document.querySelector(".turnanswer .answerblock.rich") !== null && document.querySelector(".turnanswer")?.textContent.includes("Pack for the trip") === true`,
  },
  // What is connected, by group, as a writer sees it: Ask, the lines, a card on the line it is about, Change folded.
  {
    name: "settings",
    hash: "#/settings",
    ready: `document.querySelector(".settingsline") !== null && document.querySelector(".settingshere h2") !== null`,
    base: WRITE_BASE,
  },
  // How the connections did when last used: an account's syncs, a sink with no delivery recorded and one whose last failed.
  ...(["mail", "plugins"] as const).map((group) => ({
    name: `settings-${group}`,
    hash: "#/settings",
    ready: `document.querySelector('.settingsgroup[data-group="${group}"] .settingsline') !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.waitFor(`document.querySelector(".settingscards") === null`);
      await page.evaluate(`(() => { document.querySelector('.settingsgroup[data-group="${group}"]').scrollIntoView({ block: "start" }); scrollBy(0, -90); })()`);
    },
  })),
  // The device section a link to `Device` brings into view, on the fixture's IP address: no pairing code.
  {
    name: "settings-device",
    hash: "#/settings?at=device",
    ready: `document.querySelector(".settingsdevice") !== null`,
    base: WRITE_BASE,
    act: lastLine,
  },
  // The same section on a device that leaves an object out, its closed list opened: the one place that names it.
  {
    name: "settings-device-leftout",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await doneThenRefused(page);
      await toastAway(page);
      await page.evaluate(`location.hash = "#/settings?at=device"`);
      await page.waitFor(`document.querySelector(".settingsleftout li") !== null`, { timeout: 15000 });
      await page.evaluate(`(() => { const d = document.querySelector(".settingsleftout"); d.open = true; d.scrollIntoView({ block: "center" }); return true; })()`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await letGoOfRefused(page);
    },
  },
  // The same section where the box has a DNS name and no port, as a real box does: the pairing code is drawn.
  {
    name: "settings-paired",
    hash: "#/settings?at=device",
    ready: `document.querySelector(".settingspair") !== null`,
    base: NAMED_BASE,
    act: lastLine,
  },
  // The new key on this device, in the states a person sees: asked (what is lost is named), cancelled (the button is back
  // as before), and just pressed (the key is being made; held here by a stalled key generator).
  ...(["asked", "cancelled", "running", "refused"] as const).map((state): Shot => ({
    name: `settings-renew-${state}`,
    hash: "#/settings?at=device",
    ready: `document.querySelector(".settingshere .act-renewkey") !== null`,
    base: NAMED_BASE,
    phoneOnly: true,
    split: true,
    act: async (page: Page): Promise<void> => {
      if (state === "running") {
        await page.evaluate(`(() => { const real = crypto.subtle.generateKey.bind(crypto.subtle); window.__stalled = new Promise((go) => { window.__go = go; }); crypto.subtle.generateKey = async (...a) => { await window.__stalled; return real(...a); }; return true; })()`);
      }
      if (state === "refused") {
        await page.evaluate(`(() => { crypto.subtle.generateKey = async () => { throw new Error("the browser refused to make a key"); }; return true; })()`);
      }
      await page.click(".settingshere .act-renewkey");
      await page.waitFor(`document.querySelector(".settingshere .act-renewkey.confirming") !== null`, { timeout: 4000 });
      if (state === "refused") {
        await page.click(".settingshere .act-renewkey.confirming");
        await page.waitFor(`(document.querySelector("#toast:not([hidden])")?.textContent ?? "") !== "" && document.querySelector(".settingshere .act-renewkey.confirming") === null && document.querySelector(".settingshere .act-renewkey[disabled]") === null`, { timeout: 6000 });
      }
      if (state === "cancelled") {
        await page.click(".settingshere .renewask .act-keep");
        await page.waitFor(`document.querySelector(".settingshere .act-renewkey.confirming") === null && document.querySelector(".settingshere .act-renewkey") !== null`, { timeout: 4000 });
      }
      if (state === "running") {
        await page.click(".settingshere .act-renewkey.confirming");
        await page.waitFor(`document.querySelector(".settingshere .act-renewkey[disabled]") !== null`, { timeout: 4000 });
      }
    },
    undo: async (page: Page): Promise<void> => {
      // The held key is made now, and a new key loads the page again.
      if (state === "running") await page.reloadedBy(() => page.evaluate(`window.__go(true)`));
      await nothingOpen(page);
    },
  })),
  // The reset of a copy that does not read, in the strip's panel: asked and cancelled. Its running and
  // refused states pass in a moment: the row is let go of as the copy is written over, and the box is not asked.
  ...(["asked", "cancelled", "running", "refused"] as const).map((state): Shot => ({
    name: `leftout-reset-${state}`,
    hash: "#/",
    ready: `document.querySelector("#view") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    split: true,
    act: async (page: Page): Promise<void> => {
      await new Promise((done) => setTimeout(done, 3000));
      await page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
      await page.evaluate(`new Promise((resolve, reject) => {
        const request = indexedDB.open("suzatary");
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result;
          const tx = db.transaction(["replica"], "readwrite");
          tx.objectStore("replica").put({ through: 1, bytes: new Uint8Array([4, 0, 0, 0, 255, 255, 255, 255]) }, "chain/life/snapshot");
          tx.oncomplete = () => { db.close(); resolve(true); };
          tx.onerror = () => reject(tx.error);
        };
      })`);
      await page.navigate(`${WRITE_BASE}/#/`);
      await page.waitFor(newsSays("left out"), { timeout: 20000 });
      await rowAct(page, UNREAD, RESET);
      await page.waitFor(`${panelRow(ASKED)} !== undefined`, { timeout: 4000 });
      if (state === "cancelled") {
        await rowAct(page, ASKED, "Keep this copy");
        await page.waitFor(`${panelRow(ASKED)} === undefined`, { timeout: 4000 });
      }
      if (state === "running" || state === "refused") {
        // The worker's answer to the reset is held, or is a refusal in the worker's own words.
        await page.evaluate(workerAnswers(state === "running" ? "hold" : "refuse", ["ResetChain"], state === "running"));
        await rowAct(page, ASKED, "Reset this copy");
        await page.waitFor(
          state === "running"
            ? `${panelRow("Resetting this copy…")} !== undefined`
            : `(document.querySelector("#toast:not([hidden])")?.textContent ?? "") !== "" && ${panelRow(UNREAD)}?.querySelector("button") != null`,
          { timeout: 6000 },
        );
      }
    },
    // The copy is written over, so the shots after this one start from a store that reads.
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`window.__release ? window.__release() : true`);
      if (state !== "running") {
        if (state !== "asked") await rowAct(page, UNREAD, RESET);
        await rowAct(page, ASKED, "Reset this copy");
      }
      await page.waitFor(`!(${newsSays("left out")})`, { timeout: 15000 });
      await shutPanel(page);
    },
  })),
  // The reset on the todo page, where unsent acts were made on what the box no longer holds: before, asked,
  // cancelled, running (the worker's answer held) and refused (the worker says it did not reset). The unsent reading is
  // given by the shot, and the reset is never run for real here.
  ...(["before", "asked", "cancelled", "running", "refused"] as const).map((state): Shot => ({
    name: `todo-reset-${state}`,
    hash: "#/",
    ready: `document.querySelectorAll("${ROWS}").length > 0`,
    base: WRITE_BASE,
    phoneOnly: true,
    split: true,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(`document.querySelector("${ROWS} .prosopon-unfolds-title").getAttribute("data-todo")`);
      // The script runs in the next document, so the first unsent reading is the staged one.
      forget = await page.beforeEveryDocument(workerAnswers(state === "refused" ? "refuse" : "hold", ["ResetChain"], false, true));
      await page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
      await page.navigate(`${WRITE_BASE}/#/todo/${id}`);
      await page.waitFor(`document.querySelector(".refusedbox") !== null`, { timeout: 8000 });
      if (state === "before") return;
      await page.click(".refusedbox .sincedismiss");
      await page.waitFor(`document.querySelector(".refusedbox .confirming") !== null`, { timeout: 4000 });
      if (state === "cancelled") {
        await page.click(".refusedbox .act-keep");
        await page.waitFor(`document.querySelector(".refusedbox .confirming") === null && document.querySelector(".refusedbox .sincedismiss") !== null`, { timeout: 4000 });
      }
      if (state === "running" || state === "refused") {
        await page.click(".refusedbox .confirming");
        await page.waitFor(
          state === "running"
            ? `document.querySelector(".refusedbox button[disabled]") !== null`
            : `(document.querySelector("#toast:not([hidden])")?.textContent ?? "") !== "" && document.querySelector(".refusedbox .sincedismiss:not([disabled])") !== null`,
          { timeout: 6000 },
        );
      }
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`window.__release ? window.__release() : true`);
      if (forget !== null) await forget();
      forget = null;
      await page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
      await page.navigate(`${WRITE_BASE}/#/`);
      await page.waitFor(`document.querySelector("#view") !== null`, { timeout: 8000 });
    },
  })),
  {
    name: "todo-undrawn",
    hash: "#/",
    ready: `document.querySelector("${ROWS} .prosopon-unfolds-title") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(`document.querySelector("${ROWS} .prosopon-unfolds-title").getAttribute("data-todo")`);
      forget = await page.beforeEveryDocument(TITLE_REFUSED);
      await page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
      await page.navigate(`${WRITE_BASE}/#/todo/${id}`);
      await page.waitFor(`(document.querySelector(".todohead")?.textContent ?? "").includes("could not be drawn")`, { timeout: 8000 });
      await page.evaluate(`window.scrollTo(0, 0)`);
    },
    undo: async (page: Page): Promise<void> => {
      if (forget !== null) await forget();
      forget = null;
      await page.navigate(`${WRITE_BASE}/.well-known/assetlinks.json`);
      await page.navigate(`${WRITE_BASE}/#/`);
      await page.waitFor(`document.querySelector("#view") !== null`, { timeout: 8000 });
    },
  },
  // A press that waits on the box, in the states a person sees: just tapped, held at the box past 300 ms, and refused
  // in the box's words. The wait is the line that replaces the pressed button, not a spinner on it.
  ...(["tapped", "held", "refused"] as const).map((state): Shot => ({
    name: `settings-ask-${state}`,
    hash: "#/settings?at=device",
    ready: `document.querySelector(".settingshere .act-renewkey") !== null`,
    base: NAMED_BASE,
    act: async (page: Page): Promise<void> => {
      // An ask the box took stands for this device's key, so each shot starts from a new key.
      await page.click(".settingshere .act-renewkey");
      await page.waitFor(`document.querySelector(".settingshere .act-renewkey.confirming") !== null`, { timeout: 4000 });
      await page.click(".settingshere .act-renewkey.confirming");
      await page.waitFor(`document.querySelector(".settingshere .act-asktrust") !== null`, { timeout: 8000 });
      const unmarked = `document.querySelector('[aria-busy="true"]') === null`;
      if (state === "refused") await page.refuseRequests(["/api/devices/ask"], "The box does not take this ask now.");
      else await page.holdRequests(["/api/devices/ask"]);
      await page.click(".settingshere .act-asktrust");
      // The press takes the pressed button out of the view for the wait line, so the host's mark goes with it and no
      // neighbour carries it: a mark left on "Use a new key" would dim it and cover it.
      if (state !== "refused") await page.waitFor(`document.querySelector(".settingshere .settingsasked") !== null`, { timeout: 4000 });
      if (state === "held") await new Promise((done) => setTimeout(done, 600));
      if (state !== "refused") assert.equal(await page.evaluate<boolean>(unmarked), true, "no control is left marked busy");
      if (state === "refused") await page.waitFor(`(document.querySelector("#toast:not([hidden])")?.textContent ?? "").includes("does not take this ask")`, { timeout: 8000 });
    },
    // A held ask is never let through: the box would file a card in the Inbox, which other shots read. The page is
    // forgotten, since it would go on running behind another, with the control it holds busy, for the next shot.
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await nothingOpen(page);
    },
  })),
  // The This box group, where a device's line stands when it holds something: the picture of it holding nothing.
  {
    name: "settings-box",
    hash: "#/settings",
    ready: `document.querySelector(".settingsline") !== null && document.querySelector(".settingshere h2") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector('.settingsline[data-line="build"]').scrollIntoView({ block: "center" })`);
    },
  },
  // A device that says it holds answers it could not make: the line the box draws from its report, which the worker
  // sends once the journal holds a decision.
  {
    name: "settings-device-held",
    hash: "#/settings",
    ready: `document.querySelector(".settingsline") !== null && document.querySelector(".settingshere h2") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const report = {
        build: "abcd123",
        app: { type: "Browser" },
        at: "2026-12-14T06:10:00.000",
        holding: { kept: 0, unmade: 3, spelled: 0, signed: 0, sent: 0, awaiting_trust: 0 },
        unmade: [{ class: "unreadable", store: "inbox", since: "2026-12-14T05:50:00.000", tries: 4, error: "the inbox does not read: object 9f2c" }],
      };
      // The worker's own report of zeros goes with the page's first reads; this one comes after it.
      await page.evaluate(`new Promise((done) => setTimeout(done, 1500))`);
      await page.evaluate(`${SIGNED_POST}("/api/devices/report", JSON.stringify(${JSON.stringify(report)})).then((r) => r.status)`);
      await page.waitFor(`document.querySelector('.settingsline[data-line^="device:"]') !== null`, { timeout: 15000 });
      await page.evaluate(`document.querySelector('.settingsline[data-line^="device:"]').scrollIntoView({ block: "center" })`);
    },
  },
  // The stream on the deployment that holds conversations, and the default conversation itself.
  {
    name: "secretary",
    hash: "#/secretary",
    ready: STREAM_READY,
    base: WRITE_BASE,
  },
  {
    name: "conversation",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
  },
  /** A talk of several turns: each question is asked once the answer before it has ended. */
  {
    name: "conversation-talk",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(opened("Gallery talk"));
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      for (const [turn, said] of ["give me a rendered answer", "and what is due this week?", "thank you"].entries()) {
        await page.type("#compose", said);
        await page.click(".composesend");
        await page.waitFor(`document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]").length > ${turn} && document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
      }
      // The page opens at its end; the picture is of the talk from its first question.
      await page.evaluate(`document.querySelector(".prosopon-talk .turnheld").scrollIntoView({ block: "start" })`);
    },
  },
  /** Four looks at the web, each ended by its one tap: the page, no answer, a site that moved, and a search that failed. */
  {
    name: "conversation-looks",
    hash: "#/secretary/looks",
    ready: `document.querySelectorAll("#view .cardline").length === 4`,
    base: WRITE_BASE,
    // Each look is over, so on its line: the picture is of the cards.
    act: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelectorAll('#view .cardline .prosopon-unfolds-title[aria-expanded="false"]').forEach((line) => line.click())`);
      await page.waitFor(`document.querySelectorAll("#view .proposal").length === 4`, { timeout: 8000 });
    },
  },
  /** A row with a long title and long last words, among the rows of the others: each is a line. */
  {
    name: "conversations",
    hash: "#/conversations",
    ready: `document.querySelector("#view .chatsections") !== null`,
    base: WRITE_BASE,
    act: (page: Page) => longRow(page, click),
  },
  /** The fixture script's `remember my accountant and my answers` line has the secretary remember two facts, once. */
  {
    name: "memory",
    hash: "#/secretary/memory",
    ready: `document.querySelector(".memorypage .memoryfacts, .memorypage .prosopon-pile-without") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      if ((await page.evaluate<number>(`document.querySelectorAll(".memorypage .memoryfacts li").length`)) > 0) return;
      const id = await page.evaluate<string>(
        opened("Gallery memory"),
      );
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      await page.type("#compose", "remember my accountant and my answers");
      await page.click(".composesend");
      await page.waitFor(`document.querySelectorAll(".receipt").length === 2`, { timeout: 20000 });
      await page.navigate(`${WRITE_BASE}/#/secretary/memory`);
      await page.waitFor(`document.querySelector(".memorypage .memoryfacts li") !== null`, { timeout: 15000 });
    },
  },
  /** Not mid-answer: the fixture model (`Scripted`) has no delay, so no `waitFor` can catch the queued turn before its answer. */
  {
    name: "secretary-answering",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(
        opened("Gallery shot"),
      );
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      // A heading and a panel, so the picture shows what a rendered answer looks like.
      await page.type("#compose", "give me a rendered answer");
      await page.click(".composesend");
      await page.waitFor(`document.querySelectorAll(".turnheld[data-who=person]").length > 0`, { timeout: 8000 });
      await page.waitFor(`document.querySelector(".answerblock.rich") !== null`, { timeout: 8000 });
    },
  },
  // A model reply in call markup: the box asks the model again, and the page shows the second reply.
  {
    name: "secretary-markup",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "answer in call markup");
      await page.waitFor(ROUND_ENDED, { timeout: 15000 });
    },
  },
  // Call markup in the second reply too: the round ends on the box's failure line.
  {
    name: "secretary-markup-twice",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "answer in call markup twice");
      await page.waitFor(ROUND_ENDED, { timeout: 15000 });
    },
  },
  // A held file after its Open: the button that saves it to the device, pressed once, and the line under it.
  {
    name: "held-file-open",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await answerRevealed(page);
      const source = btoa("FromMail(message='fixture-approval-notice@example.test', name='approval-notice.pdf')").replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
      await ask(page, `The notice is here: [file approval-notice.pdf, 48.2 KB · tap to show · held:file:${source}.file]`);
      await page.waitFor(`document.querySelector(".heldvalue .heldshow") !== null`, { timeout: 15000 });
      await page.waitFor(ROUND_ENDED, { timeout: 15000 });
      await page.clickText(".heldvalue .heldshow", "Open");
      await page.waitFor(`document.querySelector(".heldvalue.filed .heldsave .heldshow") !== null`, { timeout: 8000 });
      await page.click(".heldvalue.filed .heldsave .heldshow");
      await page.waitFor(`document.querySelector(".heldvalue.filed .heldstatus")?.textContent !== ""`, { timeout: 8000 });
      await page.evaluate(`document.querySelector(".heldvalue.filed").scrollIntoView({ block: "center" })`);
    },
    undo: boxAnswers,
  },
  // Held files in an answer: one that stands alone, and one in a list beside bold words.
  {
    name: "held-file-answer",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: answerWithHeldFiles,
  },
  // A held file in the paragraph of its sentence, as it stands while the box can not be reached.
  {
    name: "held-file-answer-source",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.failRequests(["/blocks/"]);
      await ask(page, "answer with a held file in its sentence");
      await page.waitFor(`document.querySelector(".answerblock.assource") !== null && document.querySelector(".answerheld .heldshow") !== null`, { timeout: 15000 });
      await page.waitFor(ROUND_ENDED, { timeout: 15000 });
    },
    // The page is left first: one that still ran would draw the block, and the device would hold it for the other theme.
    undo: async (page: Page): Promise<void> => {
      await nothingOpen(page);
      await page.resumeRequests();
    },
  },
  // The first file opened: its name, and the button that saves it.
  {
    name: "held-file-answer-open",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await answerRevealed(page);
      await answerWithHeldFiles(page);
      await page.click(".answerheld .heldshow");
      await page.waitFor(`document.querySelector(".answerheld .heldvalue.filed .heldsave .heldshow") !== null`, { timeout: 8000 });
    },
    undo: boxAnswers,
  },
  // The box refuses the handle: this conversation read no such file.
  {
    name: "held-file-answer-refused",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await answerWithHeldFiles(page);
      await page.click(".answerheld .heldshow");
      await page.waitFor(`document.querySelector(".answerheld .heldvalue").textContent.includes("does not hold the file")`, { timeout: 8000 });
    },
  },
  // What a page shows while it waits: a page and a conversation, each held at the box until the wheel is on screen.
  {
    name: "page-waiting",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      // A query this tab has not asked before, so the page waits on the box.
      held = await page.holdRequests(["/api/mail/"]);
      await page.evaluate(`location.hash = "#/mail?q=" + encodeURIComponent("gallery " + Date.now())`);
      await page.waitFor(wheelShown(".mailpage"), { timeout: 8000 });
    },
    undo: release(`document.querySelector(".mailpage .maillist") !== null`),
  },
  {
    name: "conversation-waiting",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(
        opened("Gallery waiting"),
      );
      held = await page.holdRequests(["/api/"]);
      await page.evaluate(`location.hash = "#/secretary/${id}"`);
      // The event stream opened before the hold can draw the conversation at once with no wait, so either ends it.
      await page.waitFor(
        `(() => {
           const waits = document.querySelector("#view .transcriptcontent .prosopon-awaiting") !== null;
           return waits ? ${wheelShown("#view .transcriptcontent")} : document.querySelector("#view #compose") !== null;
         })()`,
        { timeout: 8000 },
      );
    },
    undo: release(`document.querySelector("#view .transcriptcontent .prosopon-awaiting") === null`),
  },
  // A store's sync: the lines forgotten and their content held at the box, so the
  // strip says "Syncing" while the secretary's page waits.
  {
    name: "syncing",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await dropReplica(page, "lines", true);
      held = await page.holdRequests(["/api/stores/lines/content"]);
      await page.navigate(`${WRITE_BASE}/?fresh=${Date.now()}#/secretary/default`);
      await page.waitFor(`${newsSays("Syncing")}`, { timeout: 15000 });
    },
    undo: release(NEWS_QUIET),
  },
  // The Inbox while the todo stores of a new device come: said in the strip, and the same cards after it.
  {
    name: "inbox-synced",
    hash: "#/inbox",
    ready: `document.querySelector(".inboxpage .proposal") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page, snap: (name: string) => Promise<void>): Promise<void> => {
      await dropReplica(page, "chain/life", true);
      held = await page.holdRequests(["/api/life/content"]);
      await openInbox(page, WRITE_BASE);
      await page.waitFor(`${newsSays("Syncing")} && document.querySelector(".inboxpage .proposal") !== null`, { timeout: 15000 });
      await snap("inbox-syncing");
      await release(NEWS_QUIET)(page);
    },
  },
  // The Typst list with an unconfirmed todo open in its pane: every act of the todo, as the other pages offer them.
  {
    name: "typst-opened-before",
    hash: `#/typst/${todos.agents.id}`,
    ready: TYPST_PANE,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.waitFor(`document.querySelector('${PANE_DONE}') !== null`, { timeout: 8000 });
      await page.evaluate(`document.querySelector('${PANE_DONE}').scrollIntoView({ block: "center" })`);
      await page.scrollSettled();
    },
  },
  {
    name: "typst-opened-done",
    hash: `#/typst/${todos.agents.id}`,
    ready: TYPST_PANE,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(PANE_DONE);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
    },
    undo: undoFromToast,
  },
  {
    name: "typst-opened-undone",
    hash: `#/typst/${todos.agents.id}`,
    ready: TYPST_PANE,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await page.click(PANE_DONE);
      await page.waitFor(toastSays("Done: "), { timeout: 8000 });
      await undoFromToast(page);
      await page.waitFor(`document.querySelector('${PANE_DONE}') !== null`, { timeout: 8000 });
    },
  },
  // The Typst list before the tab's Typst is here: a fresh document, so Typst is fetched again and held.
  {
    name: "typst-waiting",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      held = await page.holdRequests([TYPST_MODULE]);
      await page.navigate(`${WRITE_BASE}/?fresh=${Date.now()}#/typst`);
      await page.waitFor(wheelShown(".typstframe"), { timeout: 15000 });
    },
    undo: release(`document.querySelector(".typstframe .prosopon-awaiting") === null`),
  },
  // A slow answer on its way: "Thinking · N s" beside Stop, the script answering once the shot is taken.
  {
    name: "conversation-thinking",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "take your time");
      await page.waitFor(`/^Thinking · \\d+ s$/.test(document.querySelector(".prosopon-talk .answerstate")?.textContent ?? "")`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      releaseModel();
      await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
    },
  },
  // The same line after a visit to the Inbox: the count carries on from the question, never from 0.
  {
    name: "conversation-thinking-returned",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "take your time");
      await page.waitFor(`/^Thinking · \\d+ s$/.test(document.querySelector(".prosopon-talk .answerstate")?.textContent ?? "")`, { timeout: 8000 });
      await new Promise((done) => setTimeout(done, 3000));
      const here = await page.evaluate<string>(HERE);
      await page.evaluate(`location.hash = "#/inbox"`);
      await page.waitFor(`document.querySelector(".prosopon-tile[data-focus] .inboxpage") !== null`, { timeout: 8000 });
      await page.evaluate(`location.hash = ${JSON.stringify(here)}`);
      await page.waitFor(`/^Thinking · ([3-9]|\\d\\d+) s$/.test(document.querySelector(".prosopon-talk .answerstate")?.textContent ?? "")`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      releaseModel();
      await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
    },
  },
  // A stopped answer: the reader's own act, under "You".
  {
    name: "conversation-stopped",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "take your time");
      await page.waitFor(`document.querySelector(".answerplace .stopanswer") !== null`, { timeout: 8000 });
      await page.click(".answerplace .stopanswer");
      await page.waitFor(`[...document.querySelectorAll(".turnheld[data-who=act] .turntext")].some((n) => n.textContent === "You stopped the answer")`, { timeout: 20000 });
    },
  },
  // Stop pressed on a slow answer while the box is out of reach: the line is kept on the device and its turn says it is
  // sending. The tab's own fold reads the answer stopped as the Stop is sealed, so "Stopping…" is gone before a picture can be taken.
  {
    name: "conversation-stop-held",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "take your time");
      await page.waitFor(`document.querySelector(".answerplace .stopanswer") !== null`, { timeout: 8000 });
      releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.click(".answerplace .stopanswer");
      await page.waitFor(`[...document.querySelectorAll(".prosopon-message .prosopon-reached")].some((n) => n.textContent === "Sending…")`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      // The Stop, let through, ends the held answer: a release file here would stay for the next slow answer.
      await releaseOffline();
      await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
    },
  },
  // A question the box refused: the message says why and offers Try again; tried again with the box out of reach, the
  // words stand once and say they are sending.
  {
    name: "conversation-retried",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page, picture): Promise<void> => {
      const id = await page.evaluate<string>(opened("Gallery"));
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      // Held until other words stand in the composer: an empty composer takes a refused question back, and its
      // message goes with it.
      releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.type("#compose", "a question the box refuses");
      await page.click(".composesend");
      await page.untilHeld();
      await page.type("#compose", "and the next one");
      await page.refuseObjects(["/api/stores/lines/objects"], "this device may not write here");
      const again = `[...document.querySelectorAll(".prosopon-talk button")].find((b) => b.textContent === "Try again")`;
      await page.waitFor(`${again} !== undefined`, { timeout: 20000 });
      await picture("conversation-refused");
      releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.evaluate(`${again}.click()`);
      await page.waitFor(`[...document.querySelectorAll(".prosopon-message .prosopon-reached")].some((n) => n.textContent === "Sending…")`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      await releaseOffline();
      await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
    },
  },
  // Regenerate at rest, and pressed while the box is out of reach: the question says it is sending, and no second
  // Regenerate or Edit is offered over it.
  ...(["before", "held"] as const).map((state): Shot => ({
    name: `conversation-regenerate-${state}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "give me a rendered answer");
      await page.waitFor(`document.querySelector(".answerplace .againbutton") !== null`, { timeout: 20000 });
      if (state === "before") return;
      releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.clickText(".answerplace .againbutton", "Regenerate");
      await page.waitFor(`document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached")?.textContent === "Sending…" && document.querySelector(".answerplace .againbutton") === null`, { timeout: 8000 });
      await page.evaluate(`(() => { document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached").scrollIntoView({ block: "center" }); return true; })()`);
    },
    undo: async (): Promise<void> => {
      await releaseOffline();
      releaseOffline = async () => {};
    },
  })),
  // Erase asked of an answer, the list of what goes and stays opened (its top, then its end), the answer while the box has not heard (its words are gone from this device), and erased.
  ...(["confirm", "list", "list-end", "held", "done"] as const).map((state): Shot => ({
    name: `conversation-erase-${state}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "give me a rendered answer");
      await page.waitFor(`document.querySelector(".turnheld[data-who=model] .turnmore > .prosopon-fold") !== null`, { timeout: 20000 });
      await page.click(".turnheld[data-who=model] .turnmore > .prosopon-fold");
      await page.click(".turnheld[data-who=model] .turnerase .act-erase");
      await page.waitFor(`document.querySelector(".turnheld[data-who=model] .turnerase .act-erase.confirming") !== null`, { timeout: 4000 });
      if (state === "confirm") {
        await page.evaluate(`(() => { document.querySelector(".turnheld[data-who=model] .turnerase .act-keep").scrollIntoView({ block: "center" }); return true; })()`);
        return;
      }
      if (state === "list" || state === "list-end") {
        await page.click(".turnheld[data-who=model] .eraselist > .prosopon-fold");
        await page.waitFor(`document.querySelector(".turnheld[data-who=model] .eraselist .erasepart") !== null`, { timeout: 4000 });
        const [at, block] = state === "list" ? [".turnerase .eraseask", "start"] : [".eraselist .erasepart:last-child", "center"];
        await page.evaluate(`(() => { document.querySelector(".turnheld[data-who=model] ${at}").scrollIntoView({ block: "${block}" }); return true; })()`);
        return;
      }
      if (state === "held") releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.click(".turnheld[data-who=model] .turnerase .act-erase.confirming");
      if (state === "held") {
        await page.waitFor(`document.querySelector(".turnheld[data-who=model] .turnerasing") !== null`, { timeout: 8000 });
        await page.evaluate(`(() => { document.querySelector(".turnheld[data-who=model] .turnerasing").scrollIntoView({ block: "center" }); return true; })()`);
        return;
      }
      await page.waitFor(`document.querySelector(".turnheld[data-who=model].gone .turngone") !== null`, { timeout: 20000 });
      await page.evaluate(`(() => { document.querySelector(".turnheld[data-who=model].gone").scrollIntoView({ block: "center" }); return true; })()`);
    },
    undo: async (): Promise<void> => {
      await releaseOffline();
      releaseOffline = async () => {};
    },
  })),
  // Regenerate and Erase refused for good by the box, which says no words for either: the row says what was refused and
  // that nothing changed at the box, and the control is offered again. The box refuses every post of lines from the press
  // on, so the question and its answer reach it first. A refused Stop is drawn by the same row, but its shot is not kept:
  // about a run in three, the tab went on reading the Stop as unsent after the refusal came back.
  ...(["stop", "regenerate", "erase"] as const).map((act): Shot => ({
    name: `conversation-${act}-refused`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await clearToasts(page);
      if (act === "stop") {
        await ask(page, "take your time");
        await page.waitFor(`document.querySelector(".answerplace .stopanswer") !== null`, { timeout: 8000 });
      } else {
        await ask(page, "give me a rendered answer");
        await page.waitFor(`document.querySelector(".answerplace .againbutton") !== null`, { timeout: 20000 });
      }
      await page.refuseObjects(["/api/stores/lines/objects"], `this device may not ${act} here`);
      if (act === "stop") await page.click(".answerplace .stopanswer");
      if (act === "regenerate") await page.clickText(".answerplace .againbutton", "Regenerate");
      if (act === "erase") {
        await page.click(".turnheld[data-who=model] .turnmore > .prosopon-fold");
        await page.click(".turnheld[data-who=model] .turnerase .act-erase");
        await page.waitFor(`document.querySelector(".turnheld[data-who=model] .turnerase .act-erase.confirming") !== null`, { timeout: 4000 });
        await page.click(".turnheld[data-who=model] .turnerase .act-erase.confirming");
      }
      await page.waitFor(`(document.querySelector(".ownrefusal .problem")?.textContent ?? "").includes("did not take your ${act[0]!.toUpperCase()}${act.slice(1)}")`, { timeout: 15000 });
      // The control is offered again where pressing again can work, and the turn reads as the box holds it.
      await page.waitFor(
        act === "stop"
          ? `document.querySelector(".answerplace .stopanswer:not([disabled])") !== null`
          : act === "regenerate"
          ? `document.querySelector(".answerplace .againbutton") !== null`
          : `document.querySelector(".turnheld[data-who=model] .turnerasing") === null && document.querySelector(".turnheld[data-who=model] .turnerase") === null`,
        { timeout: 8000 },
      );
      // The turn and the row under it are in one frame. Where the device had dropped the answer's key at the press, the turn
      // says its words are not here though the box holds them; the refusal row is the same either way.
      await page.evaluate(`(() => { const row = document.querySelector(".ownrefusal"); window.scrollTo(0, row.getBoundingClientRect().bottom + window.scrollY - window.innerHeight + 220); return true; })()`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await click(page, ".ownrefusal .prosopon-tap");
      await page.waitFor(`document.querySelector(".ownrefusal") === null`, { timeout: 8000 });
      if (act === "stop") {
        // A Stop that reaches the box ends the held answer: a release file would stay for the next slow answer.
        await page.click(".answerplace .stopanswer");
        await page.waitFor(`document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
      }
    },
  })),
  // The stream page's Send, as the conversation's: the question says it is sending while the box has not heard, and a
  // question the box refuses for good comes back into the box.
  ...(["held", "refused"] as const).map((state): Shot => ({
    name: `secretary-send-${state}`,
    hash: "#/secretary",
    ready: STREAM_READY,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await clearToasts(page);
      const words = `a question from the stream, ${state}`;
      if (state === "held") releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      else await page.refuseObjects(["/api/stores/lines/objects"], "this device may not ask here");
      await page.type("#compose", words);
      await click(page, ".composesend");
      if (state === "held") {
        await page.waitFor(`[...document.querySelectorAll(".streamround .turnwaits")].some((n) => n.textContent === "Sending…")`, { timeout: 8000 });
      } else {
        await page.waitFor(`document.querySelector("#compose")?.value === ${JSON.stringify(words)}`, { timeout: 15000 });
      }
    },
    undo: async (page: Page): Promise<void> => {
      if (state === "held") {
        await releaseOffline();
        releaseOffline = async () => {};
      } else await page.resumeRequests();
    },
  })),
  // A question sent while the box does not answer its post: first as it reads before the shell calls it late (what the
  // page read for ever before the held lines joined the outbox), then once it has waited for the connection.
  ...(["sending", "waits", "list"] as const).map((stage): Shot => ({
    name: `conversation-offline-${stage}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(opened("Gallery offline"));
      await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      // Held after the conversation is opened, which the box must take first.
      releaseOffline = await page.holdRequests(["/api/stores/lines/objects"]);
      await page.type("#compose", "give me a rendered answer");
      await page.click(".composesend");
      await page.waitFor(`document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached")?.textContent === "Sending…"`, { timeout: 8000 });
      // One question is one change: the toast counts what the person did, not the objects it wrote.
      if (stage !== "sending") {
        await page.waitFor(`document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached")?.textContent?.endsWith("It goes through once the connection is back.") === true`, { timeout: 20000 });
        await page.waitFor(newsSays("1 not sent"), { timeout: 8000 });
      }
      if (stage === "list") await openPanel(page);
      if (stage !== "sending") await page.evaluate(`new Promise((done) => setTimeout(done, 1000)).then(() => { window.scrollTo(0, 0); return true; })`);
    },
    undo: async (page: Page): Promise<void> => {
      await releaseOffline();
      await page.waitFor(`document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached") === null`, { timeout: 20000 });
    },
  })),
  // A question sent in a conversation the device is still pulling: the pull is held at the box, so the window has not
  // landed, and the person's turn is the page's own; then the pull let through, so the window's turn stands in its place.
  ...(["unpulled", "landed"] as const).map((stage): Shot => ({
    name: `conversation-sending-${stage}`,
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      const id = await page.evaluate<string>(opened("Gallery unpulled"));
      // The page may already have pulled the new conversation; the device forgets its lines, so the held pull is the first.
      await dropReplica(page, "lines", true);
      held = await page.holdRequests(["/api/stores/lines/skeleton"]);
      await page.navigate(`${WRITE_BASE}/?fresh=${Date.now()}#/secretary/${id}`);
      await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
      await page.type("#compose", "give me a rendered answer");
      await page.click(".composesend");
      await page.waitFor(`document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached")?.textContent === "Sending…"`, { timeout: 8000 });
      if (stage === "landed") {
        await held();
        held = async () => {};
        await page.waitFor(`document.querySelector(".turnheld[data-who=person]") !== null && document.querySelector(".prosopon-message.prosopon-mine .prosopon-reached") === null`, { timeout: 20000 });
      }
    },
  })),
  // An answer at rest, then its menu open.
  {
    name: "answer-menu",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "propose the harrow reply");
      // The round's own answer once nothing runs: a model turn among its calls is folded away as the round ends.
      const answer = ".turnparts > .turnheld[data-who=model]";
      await page.waitFor(`document.querySelector("${answer} .turnmore > .prosopon-fold") !== null && document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
      await page.click(`${answer} .turnmore > .prosopon-fold`);
      await page.waitFor(`document.querySelector("${answer} .turnmore > .prosopon-fold").getAttribute("aria-expanded") === "true"`);
    },
  },
  // The topic bar with two topics chosen, over the one round that carries both.
  {
    name: "secretary-topics",
    hash: "#/secretary",
    ready: STREAM_READY,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await topicRounds(page);
      await page.navigate(`${WRITE_BASE}/#/secretary?topics=garden%2Cinvoices`);
      await page.waitFor(`document.querySelectorAll(".topicbar .topicchip.on").length === 2 && document.querySelectorAll(".streamround").length === 1`, { timeout: 15000 });
    },
  },
  // One topic chosen: its rounds, each with its topics as chips beside its words.
  {
    name: "secretary-round-topics",
    hash: "#/secretary?topics=garden",
    ready: `${STREAM_READY} && document.querySelectorAll(".streamround .roundtopic").length >= 3`,
    base: WRITE_BASE,
  },
  // The rename sheet on a chosen topic, a name in use typed into it: the merge it would make, said before it is made.
  {
    name: "secretary-rename",
    hash: "#/secretary?topics=garden",
    ready: `${STREAM_READY} && document.querySelector(".topicbar .topicrename") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await page.click(".topicbar .topicrename");
      await page.waitFor(`document.activeElement?.matches("[data-layer=topic] .prosopon-field-input") === true`, { timeout: 8000 });
      await page.evaluate(`(() => { const f = document.querySelector("[data-layer=topic] .prosopon-field-input"); f.value = "trip"; f.dispatchEvent(new Event("input", { bubbles: true })); })()`);
      await page.waitFor(`document.querySelector("[data-layer=topic] .topicsaid")?.textContent.includes("one topic") === true`, { timeout: 8000 });
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`document.querySelector("[data-layer=topic] .prosopon-scrim").click()`);
      await page.waitFor(`document.querySelector("[data-layer=topic]") === null`, { timeout: 8000 });
    },
  },
  // Home stands over the windows on a phone alone: beside them it is in every picture.
  {
    name: "home",
    hash: "#/",
    phoneOnly: true,
    ready: `document.querySelector("${ROWS}") !== null`,
    act: async (page: Page): Promise<void> => {
      await page.click(HOME);
      await page.waitFor(`document.querySelector("#bar [data-over]") !== null`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.evaluate(`history.back()`);
      await page.waitFor(`document.querySelector("#bar [data-over]") === null`);
    },
  },
  // The search of the line at the bottom opens the palette, for a device with no key for it, and then the palette's own row for the keys.
  ...(["bar-palette", "palette-keys"] as const).map((name) => ({
    name,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    act: async (page: Page): Promise<void> => {
      await page.click(FIND);
      await page.waitFor(`document.activeElement?.matches('[data-layer="find"] input[placeholder^="Go to a page"]') === true`, { timeout: 8000 });
      if (name === "palette-keys") {
        await page.evaluate(`[...document.querySelectorAll('[data-layer="find"] .palette *')].find((n) => n.children.length === 0 && n.textContent?.trim() === "Keys")?.click()`);
        await page.waitFor(`document.querySelector('[data-layer="keys"] #keys-body') !== null`, { timeout: 8000 });
      }
      await page.waitFor(`document.getAnimations().length === 0`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.press("Escape");
      await page.waitFor(`document.querySelector('[data-layer="find"], [data-layer="keys"]') === null`);
    },
  })),
  // An answer's Copy where the device refuses the clipboard.
  {
    name: "copy-refused",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    act: async (page: Page): Promise<void> => {
      await ask(page, "propose the harrow reply");
      const answer = ".turnparts > .turnheld[data-who=model]";
      await page.waitFor(`document.querySelector("${answer} .turnmore > .prosopon-fold") !== null && document.querySelector(".prosopon-talk .answerstate") === null`, { timeout: 20000 });
      await page.click(`${answer} .turnmore > .prosopon-fold`);
      await page.waitFor(`document.querySelector("${answer} .turnmore .copyanswer") !== null`);
      await page.evaluate(`Object.defineProperty(navigator.clipboard, "writeText", { configurable: true, value: () => Promise.reject(new Error("NotAllowedError")) })`);
      await page.click(`${answer} .turnmore .copyanswer`);
      await page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent.includes("This device would not copy that") === true`, { timeout: 8000 });
    },
  },
  // Send tapped once, at the two phone widths the audits read: the question that asks for the second tap, in a conversation
  // and in the Inbox.
  ...[360, 412].flatMap((width) => [sendInConversation(width), sendInInbox(width)]),
  sendingToast(360),
  // A value typed for a card whose key the phone never fetched: the card says so and keeps nothing.
  {
    name: "inbox-value-no-key",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      const card = '.inboxpage .proposal.proposal-act-secret[data-conversation="secretask"]';
      await page.failRequests(["/key"]);
      await page.reload();
      await page.waitFor(`document.querySelector('${card} .proposalsecretfield input') !== null`, { timeout: 15000 });
      await page.type(`${card} .proposalsecretfield input`, "a value typed on a phone");
      await page.click(`${card} .act-store`);
      await page.waitFor(`(document.querySelector('${card}')?.textContent ?? "").includes("has not reached the box since the card came")`, { timeout: 8000 });
      await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
    },
    undo: async (page: Page): Promise<void> => {
      await page.resumeRequests();
      await page.reload();
    },
  },
  // A dismissal made while the box takes no letter: the device keeps the answer, the card in its conversation loses its
  // buttons, and the strip says the answer is not sent.
  {
    name: "conversation-tap-kept",
    hash: "#/secretary/default",
    ready: `document.querySelector("#view .pagetitle") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    act: async (page: Page): Promise<void> => {
      await proposedSend(page);
      const card = ".proposal";
      await page.waitFor(`document.querySelector('${card} .act-dismiss') !== null`, { timeout: 20000 });
      await page.click(`${card} .act-dismiss`);
      await page.failRequests(["/api/stores/inbox/letters"]);
      await page.waitFor(`document.querySelector('${card} [data-field^=reason]') !== null`, { timeout: 4000 });
      await page.type(`${card} [data-field^=reason]`, "not this week");
      await page.click(`${card} .act-dismiss.confirming`);
      await page.waitFor(`document.querySelector('${card} .act-dismiss') === null && ${newsSays("1 not sent")}`, { timeout: 20000 });
      await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
    },
    undo: (page: Page): Promise<void> => dropTaps(page),
  },
  // The states of a card answer at phone width, each on a card of changes the triage agent files for it: the card with its
  // buttons; just tapped, when it has left the list; kept on the device while the box takes no post, when the strip says so;
  // and, once the box answers, done and under "Settled today". The refused and trust states are `outbox-refused` and
  // `outbox-trust`.
  ...(["card-tapped", "card-refused", "card-kept-away", "card-held", "card-going", "card-done", "card-undone"] as const).map((name): Shot => ({
    name,
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    cards: true,
    act: async (page: Page, snap): Promise<void> => {
      const card = await cardOfChanges(page);
      // Taken in the world of the tap, so that the badge's falling by one is the whole difference between the two pictures.
      if (name === "card-tapped") {
        await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
        await snap("card-before");
      }
      if (name === "card-going") releaseGoing = await page.holdRequests(["/api/stores/inbox/letters"]);
      else if (name === "card-refused") await page.refuseObjects(["/api/stores/inbox/letters"], "this device may not answer cards here.");
      else if (name !== "card-done" && name !== "card-held" && name !== "card-undone") await page.failRequests(["/api/stores/inbox/letters"]);
      // The place the card stands in, kept so that the picture after the tap frames its neighbours as card-before does.
      const place = await page.evaluate<number>(`(() => { document.querySelector('${card}').scrollIntoView({ block: "center" }); return window.scrollY; })()`);
      await tapped(page, `${card} .act-confirm`);
      await page.waitFor(`document.querySelector('${card} .proposalconfirm') !== null`, { timeout: 4000 });
      await tapped(page, `${card} .act-confirm.confirming`);
      await page.waitFor(`document.querySelector('${card}') === null`, { timeout: 4000 });
      if (name === "card-tapped") await page.evaluate(`window.scrollTo(0, ${place})`);
      if (name === "card-refused") {
        await page.waitFor(`document.querySelector('${card} .problem')?.textContent?.startsWith("Not taken by the box")`, { timeout: 20000 });
        await page.waitFor(`document.getElementById("toast")?.hidden !== false`, { timeout: 15000 });
        await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
      }
      if (name === "card-kept-away") {
        await page.waitFor(newsSays("1 not sent"), { timeout: 15000 });
        await openPanel(page);
      }
      if (name === "card-held" || name === "card-going") {
        const said = name === "card-held" ? "sends in a moment" : "on its way";
        await page.waitFor(`(${OPEN_PILE}, [...document.querySelectorAll("[data-pile] ${PILE_STATE}")].some((w) => w.textContent === ${JSON.stringify(said)}))`, { timeout: 15000 });
        await page.evaluate(`[...document.querySelectorAll("[data-pile] ${PILE_STATE}")].find((w) => w.textContent === ${JSON.stringify(said)}).scrollIntoView({ block: "center" })`);
      }
      if (name === "card-undone") {
        await page.waitFor(`document.querySelector("#toast:not([hidden]) button") !== null`, { timeout: 4000 });
        await tapped(page, "#toast:not([hidden]) button");
        await page.waitFor(`document.querySelector('${card} .act-confirm') !== null && document.getElementById("toast")?.hidden !== false`, { timeout: 4000 });
        await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
      }
      if (name === "card-done") {
        const settled = `[...document.querySelectorAll("[data-pile]")].find((item) => item.textContent.includes("add ${cardName()}"))`;
        await page.waitFor(`(${OPEN_PILE}, ${settled}?.querySelector("${PILE_STATE}").textContent.startsWith("Done ") === true)`, { timeout: 30000 });
        await page.waitFor(`document.getElementById("toast")?.hidden !== false`, { timeout: 15000 });
        await page.evaluate(`${settled}.scrollIntoView({ block: "center" })`);
      }
    },
    undo: async (page: Page): Promise<void> => {
      await releaseGoing();
      releaseGoing = async () => {};
      await dropTaps(page);
    },
  })),
  // A card read while the box is away (`card-box-away`), and the same card once the box is back, with no reload between.
  {
    name: "card-box-back",
    hash: "#/inbox",
    ready: `document.querySelector('.inboxpage .proposals[data-box="Answered"]') !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    cards: true,
    act: async (page: Page, snap): Promise<void> => {
      const card = await cardOfChanges(page);
      await page.navigate(`${WRITE_BASE}/#/`);
      // Every request to the box, as when it is away: an answer to any one of them has the card asked for again.
      await page.failRequests(["/api/"]);
      await page.navigate(`${WRITE_BASE}/#/inbox`);
      await page.reload();
      // Unread, the card has no key yet: it is found by the todo its title names, not by any card an earlier shot left.
      const unread = `[...document.querySelectorAll(".inboxpage .decision-unresolved")].find((c) => c.textContent.includes("e2ecardstate${cardRun}") && c.textContent.includes("the box could not be reached"))`;
      await page.waitFor(`${unread} !== undefined`, { timeout: 15000 });
      await page.evaluate(`${unread}.scrollIntoView({ block: "center" })`);
      await snap("card-box-away");
      await page.resumeRequests();
      await page.waitFor(`document.querySelector('${card} .act-confirm') !== null`, { timeout: 45000 });
      await page.evaluate(`document.querySelector('${card}').scrollIntoView({ block: "center" })`);
    },
    undo: (page: Page): Promise<void> => page.resumeRequests(),
  },
  // A chain that lacks objects, and one that is damaged: the Todos page of a device while its data comes, the same device
  // when the box gives it no more, and one whose stored copy reads as nothing. The sync mark or the red note says which.
  ...(["chain-getting", "chain-waiting", "chain-damaged"] as const).map((name): Shot => ({
    name,
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    base: WRITE_BASE,
    phoneOnly: true,
    split: true,
    act: async (page: Page): Promise<void> => {
      await dropReplica(page, "chain/life", true);
      if (name === "chain-getting") held = await page.holdRequests(["/api/life/content"]);
      if (name === "chain-waiting") await page.failRequests(["/api/life/content"]);
      if (name === "chain-damaged") {
        // A snapshot that is no snapshot, put where the device's copy of the chain is read from.
        await page.evaluate(`new Promise((done, fail) => {
          const open = indexedDB.open("suzatary");
          open.onerror = () => fail(String(open.error));
          open.onsuccess = () => {
            const tx = open.result.transaction("replica", "readwrite");
            tx.objectStore("replica").put({ through: 1, bytes: new Uint8Array([4, 0, 0, 0, 255, 255, 255, 255]) }, "chain/life/snapshot");
            tx.oncomplete = () => (open.result.close(), done(true));
            tx.onerror = () => fail(String(tx.error));
          };
        })`);
      }
      await page.navigate(`${WRITE_BASE}/#/`);
      const [news, said] = {
        "chain-getting": ["Syncing", "Syncing My todos"],
        "chain-waiting": ["Syncing", "Part of My todos is not on this device yet"],
        "chain-damaged": ["left out", UNREAD],
      }[name] as [string, string];
      await page.waitFor(newsSays(news), { timeout: 20000 });
      await openPanel(page);
      // Said, and still said a second on: a refused fetch is asked again at once by each reader, so the row turns at first.
      const says = `(${panelRow(said)} !== undefined)`;
      await page.waitFor(`new Promise((ok) => { if (!${says}) ok(false); else setTimeout(() => ok(${says}), 1000); })`, { timeout: 20000 });
    },
    undo: async (page: Page): Promise<void> => {
      await held();
      held = async () => {};
      await dropReplica(page, "chain/life", true);
    },
  })),
  /** The second chain's list, reached by the chain picker in More. */
  {
    name: "otherchain",
    hash: "#/",
    ready: `document.querySelector("${ROWS}") !== null`,
    act: async (page: Page): Promise<void> => {
      await switchChain(page, "suzatary");
      await page.waitFor(`document.querySelector(".todospane .empty:not([hidden])") !== null`);
    },
    undo: async (page: Page): Promise<void> => {
      await switchChain(page, "life");
      await page.waitFor(`document.querySelector("${ROWS}") !== null`);
    },
  },
];

/** What a waiting shot holds at the box, let through by its `undo` once the picture is taken. */
let held: () => Promise<void> = async () => {};
/** The Todos list's own refusal line, with its Retry. */
const FOLD_REFUSED = `document.querySelector("#view .problem .prosopon-tap") !== null`;

/** A device that holds nothing, opening the list while the box refuses the fold: the page is reloaded cold. */
async function foldRefused(page: Page): Promise<void> {
  // Forgotten from a page that holds nothing open, or the tab writes its copy back as it leaves.
  await page.navigate(`${BASE}/manifest.webmanifest`);
  await page.forget(new URL(BASE).origin);
  // The fold is the worker's request, so the worker is attached before the page starts it.
  await page.attachWorkers();
  await page.failRequests(["/api/"]);
  await page.navigate(`${BASE}/#/`);
  await refusedShown(page);
}

/** Polled inside the page: `waitFor` stops a page that says "Could not load", and this one says it a beat before its Retry is drawn. */
async function refusedShown(page: Page): Promise<void> {
  await page.evaluate(`new Promise((done, fail) => { const until = Date.now() + 30000; const t = setInterval(() => { if (${FOLD_REFUSED}) { clearInterval(t); done(true); } else if (Date.now() > until) { clearInterval(t); fail(new Error("no refusal line with a Retry")); } }, 50); })`);
}


/** What the next shot expects: the box answers again and the page is loaded afresh, so its list is drawn from a held fold. */
async function foldRestored(page: Page): Promise<void> {
  await page.resumeRequests();
  await page.navigate(`${BASE}/manifest.webmanifest`);
  await page.navigate(`${BASE}/#/`);
  await page.waitFor(`document.querySelector("${ROWS}") !== null`, { timeout: 30000 });
}

function release(drawn: string): (page: Page) => Promise<void> {
  return async (page: Page): Promise<void> => {
    await held();
    held = async () => {};
    await page.waitFor(drawn, { timeout: 15000 });
  };
}

/** The proposals a shot answers, one for each theme: an act proposed twice is one card. */
const ANSWERED = ["propose the reply to dismiss", "propose another reply meanwhile"];
let answeredRun = 0;

/** A fresh card in the Inbox, its page loaded with its workers attached so a blocked route reaches them too. */
async function answerable(page: Page): Promise<string> {
  const said = ANSWERED[answeredRun] ?? "propose the reply being answered";
  answeredRun += 1;
  const id = await converse(page, WRITE_BASE, said, "Untitled", click);
  await page.waitFor(`document.querySelector('.proposal[data-proposal="0"] .act-dismiss') !== null`, { timeout: 20000 });
  await page.attachWorkers();
  await page.navigate(`${WRITE_BASE}/#/inbox`);
  await page.reload();
  const card = inboxCard(id);
  await page.waitFor(`document.querySelector('${card} .act-dismiss') !== null`, { timeout: 15000 });
  return card;
}

/** A toast an earlier shot raised is gone before this picture is taken. */
async function clearToasts(page: Page): Promise<void> {
  await page.waitFor(`(document.querySelector("#toast:not([hidden])")?.textContent ?? "") === "" || document.getElementById("toast")?.hidden === true`, { timeout: 15000 });
}

async function ask(page: Page, said: string): Promise<void> {
  const id = await page.evaluate<string>(
    opened("Gallery"),
  );
  await page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await page.waitFor(`document.querySelector("#compose") !== null`, { timeout: 8000 });
  await page.type("#compose", said);
  await page.click(".composesend");
}

/** The fixture's conversations read no file, so the box would refuse a handle: the page is given the answer. */
async function answerRevealed(page: Page): Promise<void> {
  const file = { type: "File", name: "approval-notice.pdf", media: "application/pdf", bytes: btoa("%PDF-1.4") };
  await page.evaluate(`(() => {
    const asked = window.fetch;
    window.fetch = (at, init) => String(at?.url ?? at).includes("/api/held/reveal")
      ? Promise.resolve(new Response(${JSON.stringify(JSON.stringify(file))}, { headers: { "Content-Type": "application/json" } }))
      : asked.call(window, at, init);
    window.boxAnswers = () => { window.fetch = asked; };
  })()`);
}

/** Undoes `answerRevealed`: the box answers for its files again. */
async function boxAnswers(page: Page): Promise<void> {
  await page.evaluate(`window.boxAnswers()`);
}

/** The scripted answer that names two files: one in a paragraph of its own, one in a list beside bold words. */
async function answerWithHeldFiles(page: Page): Promise<void> {
  await ask(page, "answer with held files");
  await page.waitFor(`document.querySelectorAll(".answerheld .heldshow").length === 2`, { timeout: 15000 });
  await page.waitFor(ROUND_ENDED, { timeout: 15000 });
}

/** A `waitFor` answers once an element exists and chromium composites on its own schedule, so this waits for the pixels. */
const painted = async (page: Page): Promise<void> => {
  await page.evaluate(
    `new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 150))))`,
  );
};

/** What the router puts on screen when it knows nothing about a hash. */
const LOST = `document.querySelector("#view .pagetitle")?.textContent === "No such page"`;

/** What a page that could not load says: the loader's own line when no build ran, or a page's "Could not load". */
const FAILED = `(document.documentElement.dataset["started"] === "refused" || [...document.querySelectorAll(".problem")].some((p) => (p.textContent ?? "").startsWith("Could not load")))`;

/** What a load the box answered can fail on: the controlling worker and its build, each registration, the build served now. */
const BROWSER_STATE = `(async () => {
  const strip = (w) => (w === null ? null : w.state + " " + w.scriptURL.replace(location.origin, ""));
  const registrations = await navigator.serviceWorker.getRegistrations();
  return {
    at: location.href,
    started: document.documentElement.dataset["started"] ?? null,
    said: [...document.querySelectorAll(".problem")].map((p) => p.textContent),
    controller: navigator.serviceWorker.controller === null ? null : navigator.serviceWorker.controller.scriptURL.replace(location.origin, ""),
    registrations: registrations.map((r) => ({ scope: r.scope.replace(location.origin, ""), installing: strip(r.installing), waiting: strip(r.waiting), active: strip(r.active) })),
    served: await fetch("/b/current", { cache: "no-store" }).then((r) => r.text(), (e) => "unreadable: " + String(e)),
  };
})()`;

/**
 * ⚠️ Asked only once the mount has settled: `navigate` returns when the location is right and the app's routing is a
 * promise after that, so a bare read would answer about the previous page.
 */
const routed = async (page: Page, ready: string): Promise<boolean> => {
  await page.waitFor(`(${ready}) || (${LOST})`, { timeout: 20000 });
  return !(await page.evaluate<boolean>(LOST));
};

const app = await suite("shots");
await app.journal();
// A page that says it could not load fails the wait it is in at once, with the state of the browser.
const COULD_NOT_LOAD = {
  when: FAILED,
  error: async () => {
    const state = await app.page.evaluate<unknown>(BROWSER_STATE).catch((e: unknown) => `unreadable: ${String(e)}`);
    return new Error(`the page could not load\n  browser state ${JSON.stringify(state)}`);
  },
};
app.page.endWaitsWhen(COULD_NOT_LOAD);

/**
 * The Todos alone in one window, as a new document has them, nothing remembered as open under the page `hash`, and no desk
 * kept for a reload. An address with a desk after the page takes the place of the desk in view, so no document is loaded.
 */
const knownDesk = async (page: Page, base: string, hash: string): Promise<void> => {
  for (const alone of [hash, "#/"]) await page.navigate(`${base}/${alone}~0.0.0`);
  await page.evaluate(FORGET_DESK);
};

/** One scene's pictures: the shots `pick` keeps, at one width and theme. */
const gallery = async (stop: AbortSignal, label: string, size: readonly [number, number], theme: "light" | "dark", pick: (shot: Shot) => boolean): Promise<void> => {
  assert.ok(
    ONLY === undefined || ONLY.every((name) => SHOTS.some((shot) => shot.name === name)),
    `no page named among "${ONLY?.join(",")}"; the pages are ${SHOTS.map((shot) => shot.name).join(", ")}`,
  );
  await app.resize(size);
  await app.page.colorScheme(theme);
  let taken = 0;
  // The shot before. Its page goes on running as the act left it: on a phone the shot's own undo puts it back, and where
  // there is none the next shot opens in a new document. Where a width shows several windows, each shot starts from one
  // desk; a shot from the other server opens in a new document in any case.
  let last: Shot | undefined;
  for (const shot of SHOTS) {
    // A scene past its time ends between two shots, each of which undoes what it did, so the next scene finds the store as it was.
    stop.throwIfAborted();
    if (!pick(shot)) continue;
    if (ONLY !== undefined && !ONLY.includes(shot.name)) continue;
    if (shot.phoneOnly === true && label !== "phone") continue;
    const resized = shot.width !== undefined || shot.height !== undefined;
    if (resized && label !== "phone") continue;
    if (resized) await app.resize([shot.width ?? size[0], shot.height ?? size[1]]);
    if (shot.base === WRITE_BASE) await app.trust();
    const hash = typeof shot.hash === "string" ? shot.hash : await shot.hash();
    const base = shot.base ?? BASE;
    const wide = label !== "phone";
    if (wide && base === (last?.base ?? BASE)) await knownDesk(app.page, base, hash);
    else if (wide || (last?.act !== undefined && last.undo === undefined)) await nothingOpen(app.page);
    last = shot;
    await app.page.navigate(`${base}/${hash}`);
    if (!(await routed(app.page, shot.ready))) {
      // Not built yet on this branch: said once, and the rest of the gallery goes on.
      console.log(`shots: ${hash} is not routed in this build — no ${shot.name} picture`);
      continue;
    }
    const path = join(PICTURES, `${label}-${theme}-${shot.name}.png`);
    try {
      if (shot.act !== undefined) await shot.act(app.page, async (name) => { await painted(app.page); await app.page.screenshot(join(PICTURES, `${label}-${theme}-${name}.png`)); });
      await painted(app.page);
      await app.page.screenshot(path);
      if (shot.undo !== undefined) await shot.undo(app.page);
    } finally {
      // A shot that failed still lets its held requests through, so the next scene's pages can load.
      await held();
      held = async () => {};
      if (resized) await app.resize(size);
    }
    taken += 1;
  }
  assert.ok(taken > 0 || ONLY !== undefined, "the gallery is empty — nothing this suite asked for was routed (a phoneOnly page has no picture at other widths)");
  assert.equal(await app.page.evaluate<boolean>(LOST), false);
};

const SIZES = { phone: PHONE, middle: MIDDLE, wide: WIDE } as const;
const TAKES: Readonly<Record<GalleryScene["takes"], (shot: Shot) => boolean>> = {
  rest: (shot) => shot.split !== true && shot.cards !== true,
  cards: (shot) => shot.cards === true,
  split: (shot) => shot.split === true,
};
for (const { name, width, theme, takes } of GALLERY) {
  app.scene(name, (stop) => gallery(stop, width, SIZES[width], theme, TAKES[takes]));
}
