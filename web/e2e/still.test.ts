/**
 * The page that stays still (`docs/design/stillpage.md`), on the Todos list: a tap on Done moves its row once, at the tap,
 * into the pile at the foot of the list, and the box's later answer moves nothing the reader can see. It drives
 * `E2E_BASE_WRITE`, a server of its own, since each scene resolves a todo.
 */

import assert from "node:assert/strict";
import { NEWS_QUIET, SENTENCE, newsSays, openPanel, panelRow, rowAct, shutPanel, ON_ITS_WAY, OPEN_PILE, PHONE, PILE_STATE, ROWS, SETTLED, WRITE_BASE, askAtTheTerminal, atTheTerminal, converse, doneFromList, fold, freshConversation, openInPlace, openInbox, piledSays, row, rowDone, stillAround, suite, tapped, untilReplica, updatesPicture } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("still");

// A page is told what is in view when that changes, so a touch is a real scroll there and back.
const touched = async (): Promise<void> => {
  const at = await app.page.evaluate<number>(`(document.scrollingElement ?? document.documentElement).scrollTop`);
  const to = async (top: number): Promise<void> => {
    await app.page.evaluate<void>(`(document.scrollingElement ?? document.documentElement).scrollTo({ top: ${top}, behavior: "instant" })`);
    await app.page.scrollSettled();
    await new Promise((later) => setTimeout(later, 150));
  };
  await app.page.wheel(300);
  await app.page.scrollSettled();
  await to(at === 0 ? 40 : 0);
  await to(at);
};

const gone = async (todo: string): Promise<boolean> => app.page.evaluate<boolean>(`document.querySelector('${row(todo)}') === null`);

const scrolled = async (): Promise<void> => {
  await app.page.wheel(300);
  await app.page.scrollSettled();
  assert.ok((await app.page.evaluate<number>(`(document.scrollingElement ?? document.documentElement).scrollTop`)) > 0, "the scene reads a page that is scrolled");
};

app.scene("Done moves its row into the pile at the tap, and a late answer moves no line the reader can see", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  // The post is held after the line is open, so the reads the page makes to open it are not.
  await openInPlace(app.page, todos.high.id);
  const done = rowDone(todos.high.id);
  await app.page.waitFor(`document.querySelector('${done}') !== null`, { timeout: 8000 });
  const release = await app.page.holdRequests(["/objects"]);
  await app.page.click(done);
  await app.page.evaluate(SETTLED);
  assert.ok(await gone(todos.high.id), "the row is out of the list in the first frames after the tap");
  await app.page.waitFor(`${piledSays(todos.high.id)} === "on its way"`, { timeout: 8000 });
  await scrolled();
  // It looks once the box's answer is drawn, so a button that the answer moves fails it every time.
  await stillAround(app.page, async () => {
    await release();
    await app.page.waitFor(`(${OPEN_PILE}, document.querySelector('[data-pile="${todos.high.id}"] ${PILE_STATE}')?.textContent !== "on its way")`, { timeout: 15000 });
  });
  assert.equal(await app.page.evaluate<number>(ON_ITS_WAY), 0, "the box took it");
  assert.equal((await fold(app.page)).find((e) => e.todo === todos.high.id)?.state, "completed");
});

// A person lets go of what the box refused; a scene does it so the next opens on a store with nothing left over.
async function letGoOfRefusals(): Promise<void> {
  await app.page.resumeRequests();
  while (await app.page.evaluate<boolean>(newsSays("refused"))) {
    await openPanel(app.page);
    const row = await app.page.evaluate<string>(`${panelRow("refused")}.textContent`);
    await rowAct(app.page, row, "Let it go");
    await app.page.waitFor(`${panelRow("refused")}?.textContent !== ${JSON.stringify(row)}`, { timeout: 15000 });
  }
  await shutPanel(app.page);
}

app.scene("a refused Done brings the row back in the box's words", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
  await doneFromList(app.page, todos.flat.id);
  await app.page.waitFor(`document.querySelector('${row(todos.flat.id)} .rowrefused')?.textContent === "Not taken by the box: this device may not complete todos here."`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(piledSays(todos.flat.id)), "", "a refused item leaves the pile");
  await letGoOfRefusals();
});

app.scene("a change refused while another page is read is said over that page, moves nothing on it, and is settled from there", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await openInPlace(app.page, todos.flat.id);
  await app.page.holdRequests(["/objects"]);
  try {
    await app.page.click(rowDone(todos.flat.id));
    await app.page.untilHeld();
    await app.page.click('#tabbar [data-field="more"]');
    await app.page.click('#moresheet .morelink[href="#/settings"]');
    await app.page.waitFor(`document.querySelector(".settingspage") !== null && document.querySelector("#moresheet") === null`);
    await scrolled();
    await stillAround(app.page, async () => {
      await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
      await app.page.waitFor(`document.querySelector("${SENTENCE}")?.textContent.includes("this device may not complete todos here.") === true`, { timeout: 15000 });
    });
    await app.page.resumeRequests();
    await openPanel(app.page);
    assert.equal(await app.page.evaluate<string>(`document.querySelector("${SENTENCE}").textContent.trim()`), "", "the sentence is read once the panel is open");
    await rowAct(app.page, "may not complete todos here", "Let it go");
    await app.page.waitFor(`document.querySelector("#strip .elsewhere.settled")?.textContent.includes("Not kept here any more.") === true`, { timeout: 15000 });
    await shutPanel(app.page);
    await app.page.waitFor(NEWS_QUIET);
    assert.equal(await app.page.evaluate<string>(`document.querySelector("${SENTENCE}").textContent.trim()`), "", "nothing is said once the change is let go");
  } finally {
    await app.page.resumeRequests();
  }
});

app.scene("a fast double tap on Done never reaches the row that moved under it", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.viewport(PHONE[0], PHONE[1], "Finger");
  try {
    await openInPlace(app.page, todos.agents.id);
    const done = rowDone(todos.agents.id);
    await app.page.waitFor(`document.querySelector('${done}') !== null`, { timeout: 8000 });
    const at = await app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector('${done}').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    const before = (await fold(app.page)).filter((e) => e.state === "completed").length;
    for (const turn of [0, 1]) {
      if (turn > 0) await new Promise((later) => setTimeout(later, 120));
      await app.page.pointer("Down", at, "Finger");
      await app.page.pointer("Up", at, "Finger");
    }
    // The box takes the one act; then the page is given the time the second tap would have needed.
    await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.filter((e) => e.state === "completed").length === ${before + 1})`, { timeout: 15000 });
    await new Promise((later) => setTimeout(later, 700));
    assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('.prosopon-unfolds-title[aria-expanded="true"]').length`), 0, "the second tap opened no row");
    assert.equal((await fold(app.page)).filter((e) => e.state === "completed").length, before + 1, "one act was kept");
  } finally {
    await app.page.viewport(PHONE[0], PHONE[1], "Mouse");
  }
});

app.scene("a Done pressed after a refused Done goes to the pile and stays there, and the pile shows its time once the box takes it", async () => {
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
  await doneFromList(app.page, todos.urgent.id);
  await app.page.waitFor(`document.querySelector('${row(todos.urgent.id)} .rowrefused') !== null`, { timeout: 15000 });
  // The old refusal stays in every reading until it is let go; the box takes what is sent now.
  await app.page.resumeRequests();
  await doneFromList(app.page, todos.urgent.id);
  await app.page.waitFor(`${piledSays(todos.urgent.id)} !== ""`, { timeout: 8000 });
  await app.page.waitFor(`${piledSays(todos.urgent.id)} !== "" && ${piledSays(todos.urgent.id)} !== "on its way"`, { timeout: 15000 });
  await new Promise((later) => setTimeout(later, 1000));
  assert.ok(await gone(todos.urgent.id), "the row stays out of the list");
  assert.match(await app.page.evaluate<string>(piledSays(todos.urgent.id)), /^Done \d\d:\d\d$/, "the pile shows the time the box took it");
  await letGoOfRefusals();
});

// The Inbox half. A changeset card is a one-press answer, so its hold is 5 s; each scene has its own scripted card.
const HOLD_MS = 5000;
const card = (id: string): string => `.inboxpage .proposal[data-conversation="${id}"]`;
const pileWhen = (said: string): string =>
  `(${OPEN_PILE}, [...document.querySelectorAll(".settledtoday [data-pile] ${PILE_STATE}")].filter((w) => w.textContent === ${JSON.stringify(said)}).length)`;
const HELD = "sends in a moment";

async function cardProposed(said: string): Promise<string> {
  const id = await converse(app.page, WRITE_BASE, said);
  await app.page.waitFor(`document.querySelector('.proposal[data-conversation="${id}"]') !== null`, { timeout: 20000 });
  await openInbox(app.page, WRITE_BASE);
  return id;
}

/** The two presses of Confirm: the first asks, the second answers. */
async function confirmed(id: string): Promise<void> {
  await tapped(app.page, `${card(id)} .act-confirm`);
  await app.page.waitFor(`document.querySelector('${card(id)} .act-confirm.confirming') !== null`, { timeout: 4000 });
  await new Promise((later) => setTimeout(later, 600));
  await tapped(app.page, `${card(id)} .act-confirm.confirming`);
}

const todoIn = async (todo: string): Promise<boolean> => (await fold(app.page)).some((e) => e.todo === todo);

/** Where each item of the open pile stands and how tall it is. */
const PILE_PLACES = `(${OPEN_PILE}, [...document.querySelectorAll(".settledtoday [data-pile]")].map((b) => { const r = b.getBoundingClientRect(); return [b.dataset.pile, Math.round(r.top), Math.round(r.height)]; }))`;

app.scene("an Inbox answer leaves the list at the tap, is held, and a late answer moves nothing the reader can see", async () => {
  // An item the box has taken, to stand under the held one.
  await confirmed(await cardProposed("propose a held first answer"));
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "e2eholdfirst"))`, { timeout: HOLD_MS + 15000 });
  await app.page.waitFor(`${pileWhen(HELD)} + ${pileWhen("on its way")} === 0`, { timeout: 15000 });
  const id = await cardProposed("propose a held late answer");
  await confirmed(id);
  await app.page.evaluate(SETTLED);
  assert.equal(await app.page.evaluate<number>(`document.querySelector('${card(id)}') === null ? 1 : 0`), 1, "the card is out of the list");
  await app.page.waitFor(`${pileWhen(HELD)} === 1`, { timeout: 4000 });
  assert.equal(await todoIn("e2eholdlate"), false, "nothing reached the box during the hold");
  const release = await app.page.holdRequests(["/api/stores/inbox/letters"]);
  const held = await app.page.evaluate<[string, number, number][]>(PILE_PLACES);
  assert.ok(held.length > 1, "a settled item stands under the held one");
  await app.page.waitFor(`${pileWhen("on its way")} === 1`, { timeout: HOLD_MS + 8000 });
  assert.deepEqual(await app.page.evaluate(PILE_PLACES), held, "the end of the hold moves no item of the pile");
  await stillAround(app.page, async () => {
    await release();
    await app.page.waitFor(`${pileWhen("on its way")} === 0`, { timeout: 15000 });
  });
  assert.deepEqual(await app.page.evaluate(PILE_PLACES), held, "the box's time moves no item of the pile");
  assert.equal(await todoIn("e2eholdlate"), true, "the box took it");
});

app.scene("a refused Inbox answer brings the card back in the box's words", async () => {
  const id = await cardProposed("propose a held refused answer");
  await app.page.refuseObjects(["/api/stores/inbox/letters"], "this device may not answer cards here.");
  await confirmed(id);
  await app.page.waitFor(`document.querySelector('${card(id)} .problem') !== null`, { timeout: HOLD_MS + 15000 });
  assert.match(await app.page.evaluate<string>(`document.querySelector('${card(id)}').textContent`), /Not taken by the box: this device may not answer cards here\./);
  assert.equal(await app.page.evaluate<number>(`${pileWhen(HELD)} + ${pileWhen("on its way")}`), 0, "a refused answer leaves the pile");
  // Answered again, the card clears its refusal from the strip.
  await app.page.resumeRequests();
  await confirmed(id);
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "e2eholdrefused"))`, { timeout: HOLD_MS + 15000 });
  await app.page.waitFor(NEWS_QUIET, { timeout: 15000 });
});

app.scene("the foot notice ends with the hold", async () => {
  const id = await cardProposed("propose a held notice end");
  await confirmed(id);
  await app.page.waitFor(`document.querySelector("#toast:not([hidden]) button") !== null`, { timeout: 4000 });
  await app.page.waitFor(`${pileWhen(HELD)} === 0 && document.querySelectorAll(".settledtoday [data-pile]").length > 0`, { timeout: HOLD_MS + 8000 });
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("#toast:not([hidden]) button").length`), 0, "no Undo stands once the row has left the hold");
});

app.scene("a held Inbox answer survives a reload and is sent at its end", async () => {
  const id = await cardProposed("propose a held reload");
  await confirmed(id);
  await app.page.waitFor(`${pileWhen(HELD)} === 1`, { timeout: 4000 });
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('.inboxpage') !== null && document.querySelector('${card(id)}') === null`, { timeout: 15000 });
  await app.page.waitFor(`${pileWhen(HELD)} + ${pileWhen("on its way")} + document.querySelectorAll(".settledtoday [data-pile]").length > 0`, { timeout: 8000 });
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "e2eholdreload"))`, { timeout: HOLD_MS + 15000 });
});

app.scene("Undo inside the hold brings the card back and nothing reaches the box", async () => {
  const id = await cardProposed("propose a held undo");
  await confirmed(id);
  await app.page.waitFor(`${pileWhen(HELD)} === 1`, { timeout: 4000 });
  await app.page.evaluate(`(${OPEN_PILE}, [...document.querySelectorAll(".settledtoday [data-pile]")].find((b) => b.querySelector("${PILE_STATE}").textContent === ${JSON.stringify(HELD)}).querySelector("button").click())`);
  await app.page.waitFor(`document.querySelector('${card(id)} .act-confirm') !== null`, { timeout: 8000 });
  await new Promise((later) => setTimeout(later, HOLD_MS + 1500));
  assert.equal(await todoIn("e2eholdundo"), false, "the answer never reached the box");
  assert.equal(await app.page.evaluate<number>(pileWhen(HELD)), 0, "the pile holds nothing of it");
});

app.scene("the foot notice offers Undo for the hold, and its Undo brings the card back", async () => {
  const id = await cardProposed("propose a held notice undo");
  await confirmed(id);
  await app.page.waitFor(`/^(Answered|Sending):/.test(document.querySelector("#toast:not([hidden])")?.textContent ?? "")`, { timeout: 4000 });
  await app.page.evaluate(`document.querySelector("#toast:not([hidden]) button").click()`);
  await app.page.waitFor(`document.querySelector('${card(id)} .act-confirm') !== null`, { timeout: 4000 });
  await new Promise((later) => setTimeout(later, HOLD_MS + 1500));
  assert.equal(await todoIn("e2eholdnotice"), false, "the answer never reached the box");
});

// The updates control, by parameter: what a writer other than this tab adds beside the reader waits behind one standing
// line on each page that is read, and Show lets it in. A page names how it is opened, which keyed rows stand in its window,
// what the other writer does, and the words that writer's act puts there. A row's place is measured on the page, so a browser's own scroll adjustment is not a move of the content. A page no outside writer can change at the
// terminal (the mail list reads the box's mail store) is held to the other half: a quiet page shows no line and moves nothing.
const WORDS = `document.getElementById("toast")?.hidden === false ? document.getElementById("toast").textContent : ""`;

interface Reading {
  readonly name: string;
  /** Open the page and say which keyed row stands in its window and the selector of the words that will change. */
  readonly open: () => Promise<{ readonly row: string; readonly words: string }>;
  /** `null` for a page no outside writer can change at the terminal. */
  readonly writer: Writer | null;
}

interface Writer {
  /** What a writer other than this tab does, once; the page then holds one reading. */
  readonly writes: () => Promise<void>;
  /** The words that appear in `words` once the reading is in. */
  readonly arrives: string;
  /**
   * What the reader sees of the reading. `held`: it changes the window, so it waits behind the line until Show.
   * `drawn`: it is drawn at once with no line, on a page with no keyed rows. `above`: the same, for a card that comes
   * in above the window, which keeps the window row in its place. `below`: it is drawn at once under the window and
   * the line counts it, and Show takes the reader there.
   */
  readonly lands: "held" | "drawn" | "above" | "below";
}

const READINGS: readonly Reading[] = [
  {
    name: "the Todos list",
    open: async () => {
      await app.open(WRITE_BASE);
      await untilReplica(app.page);
      await scrolled();
      const seen = (await app.page.evaluate<string[]>(visibleRows))[0];
      assert.ok(seen !== undefined, "the scene reads a window with a row in it");
      seeing = seen;
      return { row: row(seen), words: row(seen) };
    },
    writer: {
      writes: async () => void atTheTerminal(["todo", "update", seeing, "--body", "Changed elsewhere"]),
      arrives: "Changed elsewhere",
      lands: "held",
    },
  },
  {
    name: "a todo's page",
    open: async () => {
      await app.page.navigate(`${WRITE_BASE}/#/todo/${todos.flat.id}`);
      await app.page.waitFor(`document.querySelector(".todomast") !== null`, { timeout: 15000 });
      await untilReplica(app.page);
      seeing = todos.flat.id;
      // A short window, so that the page scrolls and is told what is in view.
      await app.resize([PHONE[0], 300]);
      return { row: ".todomast", words: "main" };
    },
    writer: {
      writes: async () => void atTheTerminal(["todo", "update", todos.flat.id, "--body", "Changed on its own page"]),
      arrives: "Changed on its own page",
      lands: "drawn",
    },
  },
  {
    name: "the Inbox",
    open: async () => {
      // The conversation is made first, so that the answer that arrives later touches nothing on the page the reader is on.
      asking = await freshConversation(app.page, WRITE_BASE);
      await openInbox(app.page, WRITE_BASE);
      await scrolled();
      // A card that stands in the window, found by its own keys, is the place to keep.
      const keys = await app.page.evaluate<string>(`(() => { const c = [...document.querySelectorAll(".inboxpage .proposal[data-conversation][data-proposal]")].find((p) => p.getBoundingClientRect().bottom > 40 && p.getBoundingClientRect().top < window.innerHeight - 40); return c === undefined ? "" : c.dataset.conversation + " " + c.dataset.proposal; })()`);
      const [conversation, proposal] = keys.split(" ");
      assert.ok(conversation !== undefined && proposal !== undefined && keys !== "", "the scene reads an Inbox with a card in its window");
      return { row: `.inboxpage .proposal[data-conversation="${conversation}"][data-proposal="${proposal}"]`, words: ".inboxpage" };
    },
    writer: {
      writes: async () => void (await askAtTheTerminal(asking, "propose the harrow reply")),
      arrives: "The deed documents",
      lands: "above",
    },
  },
  {
    name: "a conversation",
    open: async () => {
      const id = await converse(app.page, WRITE_BASE, "remember that I take calls after ten");
      await app.page.waitFor(`document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]").length > 0`, { timeout: 20000 });
      // The remembered fact's words can be read after its turn; a page scrolled by then holds them back as an update.
      await app.page.waitFor(`document.querySelector(".prosopon-talk .receipt .receipttext") !== null`, { timeout: 20000 });
      seeing = id;
      await askAtTheTerminal(id, "give me a rendered answer");
      await app.page.waitFor(`document.querySelectorAll(".prosopon-talk .turnanswer").length === 2`, { timeout: 20000 });
      // A reader within a screen of the end follows the newest turn by the page's own design; the place worth keeping is the
      // reader who scrolled further up than that.
      await app.resize([PHONE[0], 300]);
      await app.page.wheel(1000000);
      await app.page.scrollSettled();
      // The question and its answer came from the terminal, and one left unseen counts as new. The wheel can settle short
      // of the end, and the line and the compose box cover the foot of this window, so each is scrolled into view itself.
      for (const back of [1, 2]) {
        await app.page.evaluate(`[...document.querySelectorAll(".prosopon-talk .prosopon-message")].at(-${back}).scrollIntoView({ block: "center" })`);
        await app.page.scrollSettled();
      }
      await app.page.waitFor(`!/^\\d+ (new|updates?)/.test(${WORDS})`, { timeout: 8000 });
      await app.page.wheel(-1000000);
      await app.page.scrollSettled();
      await new Promise((later) => setTimeout(later, 600));
      return { row: ".prosopon-talk .turnheld", words: ".prosopon-talk" };
    },
    writer: {
      writes: async () => void (await askAtTheTerminal(seeing, "remember the garden gate")),
      arrives: "garden gate",
      lands: "below",
    },
  },
  {
    name: "the mail list",
    open: async () => {
      await app.page.navigate(`${WRITE_BASE}/#/mail?q=*`);
      await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length > 0`, { timeout: 15000 });
      return { row: ".mailpage .maillist .prosopon-item", words: ".mailpage" };
    },
    writer: null,
  },
];

let seeing = "";
let asking = "";

for (const page of READINGS) {
  app.scene(`the updates control: ${page.name}`, async () => {
    await app.resize(PHONE);
    await app.open(WRITE_BASE);
    await untilReplica(app.page);
    const at = await page.open();
    await updatesPicture(app.page, page.name, "1-at-rest");
    const standing = await app.page.evaluate<string>(WORDS);
    assert.equal(/^\d+ (new|updates?)/.test(standing), false, `a page at rest stands no updates line, and this one says "${standing}"`);
    // A reader has touched the page: until then a page reports an empty window and holds nothing back.
    await touched();
    const before = await app.page.evaluate<string>(`document.querySelector('${at.words}')?.textContent ?? ""`);
    const top = await app.page.evaluate<number>(`Math.round((document.querySelector('${at.row}')?.getBoundingClientRect().top ?? -1))`);
    const rowTop = async (): Promise<number> => await app.page.evaluate<number>(`Math.round(document.querySelector('${at.row}').getBoundingClientRect().top)`);
    if (page.writer === null) {
      await new Promise((later) => setTimeout(later, 3000));
      assert.equal(await app.page.evaluate<string>(WORDS), "", "a quiet page stands no line");
      assert.equal(await rowTop(), top, "a quiet page moves nothing");
      return;
    }
    const { writes, arrives, lands } = page.writer;
    const arrived = `document.querySelector('${at.words}').textContent.includes(${JSON.stringify(arrives)})`;
    const show = async (): Promise<void> => {
      await app.page.click("#toast:not([hidden]) .prosopon-toastact");
      // The library counts what is out of view in the next frame.
      await app.page.waitFor(`${WORDS} === ""`, { timeout: 2000 });
    };
    await writes();
    switch (lands) {
      case "drawn":
      case "above": {
        await app.page.waitFor(arrived, { timeout: 20000 });
        assert.equal(await app.page.evaluate<boolean>(`/^\\d+ (new|updates?)/.test(${WORDS})`), false, "nothing in the window changed, so no line stands");
        await app.page.scrollSettled();
        if (lands === "above") assert.ok(Math.abs((await rowTop()) - top) <= 1, "the row in the window kept its top");
        await updatesPicture(app.page, page.name, "2-arrived");
        return;
      }
      case "below": {
        await app.page.waitFor(`/^\\d+ new/.test(${WORDS})`, { timeout: 20000 });
        await app.page.scrollSettled();
        assert.equal(await rowTop(), top, "the row in the window kept its top while the line stood");
        await updatesPicture(app.page, page.name, "2-told");
        await show();
        await app.page.waitFor(
          `[...document.querySelectorAll('${at.words} .prosopon-message')].some((m) => m.textContent.includes(${JSON.stringify(arrives)}) && m.getBoundingClientRect().bottom > 0 && m.getBoundingClientRect().top < window.innerHeight)`,
          { timeout: 8000 },
        );
        await updatesPicture(app.page, page.name, "3-shown");
        return;
      }
      case "held": {
        await app.page.waitFor(`/^\\d+ (new|updates?)/.test(${WORDS})`, { timeout: 20000 });
        assert.equal(await app.page.evaluate<boolean>(arrived), false, "nothing was put into the window");
        assert.equal(await rowTop(), top, "the row in the window kept its top while the line stood");
        await updatesPicture(app.page, page.name, "2-held");
        await show();
        await app.page.waitFor(arrived, { timeout: 8000 });
        await updatesPicture(app.page, page.name, "3-shown");
        // Chromium's anchoring keeps a row within a pixel of where it stood: the cards above
        // it grew by a fraction, and the page rounds each edge.
        await app.page.scrollSettled();
        const kept = await rowTop();
        assert.ok(Math.abs(kept - top) <= 1, `the row in the window kept its top once Show was pressed (${kept} against ${top})`);
        assert.notEqual(await app.page.evaluate<string>(`document.querySelector('${at.words}').textContent`), before, "the reading is in once it is let in");
        return;
      }
    }
  });
}

app.scene("the updates control: a reload with a leftover refusal", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await app.page.refuseObjects(["/objects"], "this device may not complete todos here.");
  await doneFromList(app.page, todos.flat.id);
  await app.page.waitFor(`document.querySelector('${row(todos.flat.id)} .rowrefused') !== null`, { timeout: 15000 });
  await app.page.resumeRequests();
  await app.page.reload();
  await untilReplica(app.page);
  await app.page.waitFor(`document.querySelector('${row(todos.flat.id)} .rowrefused') !== null`, { timeout: 15000 });
  await new Promise((later) => setTimeout(later, 2500));
  const said = await app.page.evaluate<string>(WORDS);
  await updatesPicture(app.page, "reload", "1-reloaded");
  await letGoOfRefusals();
  assert.equal(said, "", "a page's load is never held, so a reload opens with no notice and no updates line");
});

const visibleRows = `[...document.querySelectorAll("${ROWS} .prosopon-unfolds-title")].filter((r) => r.getBoundingClientRect().bottom < window.innerHeight - 40 && r.getBoundingClientRect().top > 0).map((r) => r.dataset.todo)`;

app.scene("the updates control: two outside writes count as two updates", async () => {
  await app.resize(PHONE);
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await scrolled();
  await touched();
  await app.page.scrollSettled();
  await app.page.evaluate(`window.scrollTo(0, 0)`);
  await app.page.scrollSettled();
  await app.page.scrollSettled();
  const [one, two] = await app.page.evaluate<string[]>(visibleRows);
  assert.ok(one !== undefined && two !== undefined, "the window holds two rows");
  atTheTerminal(["todo", "update", one, "--body", "Changed once elsewhere"]);
  await app.page.waitFor(`/^1 update(?!s)/.test(${WORDS})`, { timeout: 20000 });
  await updatesPicture(app.page, "two writes", "1-one");
  atTheTerminal(["todo", "update", two, "--body", "Changed twice elsewhere"]);
  await app.page.waitFor(`/^2 updates/.test(${WORDS})`, { timeout: 20000 });
  await updatesPicture(app.page, "two writes", "2-two");
  // A key is the person's own act: it is not queued behind what waits, and it lets none of that in.
  await app.page.press("j");
  await app.page.waitFor(`document.activeElement?.dataset.key !== undefined`, { timeout: 4000 });
  assert.match(await app.page.evaluate<string>(WORDS), /^2 updates/, "what waits still waits");
});

app.scene("the updates control: after an act of this device, an outside write is still held", async () => {
  // Taller than a phone: once the act closes its group, rows must still be in view below the one the outside write changes.
  await app.resize([PHONE[0], 1100]);
  await app.open(WRITE_BASE);
  await untilReplica(app.page);
  await scrolled();
  await touched();
  await app.page.scrollSettled();
  await app.page.evaluate(`document.querySelector('${row(todos.flat.id)}')?.scrollIntoView({ block: "center" })`);
  await app.page.scrollSettled();
  assert.ok((await app.page.evaluate<string[]>(visibleRows)).includes(todos.flat.id), "the window holds the row to finish");
  await doneFromList(app.page, todos.flat.id);
  await app.page.waitFor(`document.querySelector('${row(todos.flat.id)}') === null`, { timeout: 8000 });
  await app.page.scrollSettled();
  await updatesPicture(app.page, "own done", "4-own-act");
  // The end of the Undo window is the answer to the person's own ask, which draws what waits with it. Until the box
  // takes the act, a reading that holds it is the person's too, whatever else it holds.
  await app.page.waitFor(`document.querySelector("#toast:not([hidden])")?.textContent.includes("Undo") !== true`, { timeout: HOLD_MS + 8000 });
  await app.page.waitFor(`/^Done \\d\\d:\\d\\d$/.test(${piledSays(todos.flat.id)})`, { timeout: 15000 });
  // Chosen after the act: the group it left may have closed, and a change to a closed group's one line moves nothing.
  const [other, below] = await app.page.evaluate<string[]>(visibleRows);
  assert.ok(other !== undefined && below !== undefined, "the window holds another row, and one below it to be moved");
  // No scroll between the act and the outside write, which is long enough to wrap: its row grows and moves those below.
  atTheTerminal(["todo", "update", other, "--body", "Changed beside the act, in words enough that the row stands a line or two taller than it stood"]);
  await app.page.waitFor(`/^\\d+ (new|updates?)/.test(${WORDS})`, { timeout: 20000 });
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector('${row(other)}')?.textContent.includes("Changed beside the act") ?? false`), false, "the outside write waits behind the line");
  assert.ok(await gone(todos.flat.id), "the act's own answer left the list at once");
});

// The person's own act with the hold on: the page is touched and the card or the turn is in view, so a reading that moved it
// would wait. The line is recorded as it is drawn, since one that stood for a moment is a failure too.
const WATCH_THE_LINE = `(() => {
  window.__lineStood = [];
  const toast = document.getElementById("toast");
  const look = () => { if (!toast.hidden && /^\\d+ (new|updates?)/.test(toast.textContent)) window.__lineStood.push(toast.textContent); };
  new MutationObserver(look).observe(toast, { attributes: true, childList: true, characterData: true, subtree: true });
  look();
  return true;
})()`;
const LINE_STOOD = `window.__lineStood`;
// How long past the box's answer a line is waited for: the tab retires its record of a write with the next readings.
const AFTER_MS = 4000;

app.scene("the updates control: the person's own Inbox answer is drawn at once, and no line follows it", async () => {
  await app.resize(PHONE);
  const id = await cardProposed("propose a held own answer");
  await app.page.evaluate(`document.querySelector('${card(id)}').scrollIntoView({ block: "center" })`);
  await touched();
  await app.page.evaluate(WATCH_THE_LINE);
  await confirmed(id);
  await app.page.evaluate(SETTLED);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${card(id)}').length`), 0, "the card left at the tap");
  await app.page.waitFor(`fetch("/api/fold").then((r) => r.json()).then((b) => b.entries.some((e) => e.todo === "e2eholdown"))`, { timeout: HOLD_MS + 15000 });
  await app.page.waitFor(`${pileWhen(HELD)} + ${pileWhen("on its way")} === 0`, { timeout: 15000 });
  await new Promise((later) => setTimeout(later, AFTER_MS));
  await updatesPicture(app.page, "own answer", "4-own-act");
  assert.deepEqual(await app.page.evaluate<string[]>(LINE_STOOD), [], "no updates line stood");
});

app.scene("the updates control: the person's own line to the Secretary is drawn at once, and no line follows it", async () => {
  await app.resize(PHONE);
  const id = await converse(app.page, WRITE_BASE, "remember that I water the plants on Fridays");
  await app.page.waitFor(`document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]").length > 0`, { timeout: 20000 });
  await app.resize([PHONE[0], 300]);
  await touched();
  await app.page.evaluate(WATCH_THE_LINE);
  const answers = await app.page.evaluate<number>(`document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]").length`);
  await app.page.type("#compose", "remember the side door");
  await tapped(app.page, ".composesend");
  await app.page.waitFor(`document.querySelector(".prosopon-talk").textContent.includes("remember the side door")`, { timeout: 4000 });
  await app.page.waitFor(`document.querySelectorAll(".prosopon-talk .turnheld[data-who=model]").length > ${answers}`, { timeout: 20000 });
  await updatesPicture(app.page, "own line", "4-own-act");
  await new Promise((later) => setTimeout(later, AFTER_MS));
  assert.ok((await app.page.evaluate<string>("location.hash")).includes(id), "the reader is on the conversation");
  assert.deepEqual(await app.page.evaluate<string[]>(LINE_STOOD), [], "no updates line stood");
});
