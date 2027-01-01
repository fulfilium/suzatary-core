/**
 * Each page's offers say what a key means (`app/pages/src/todos/keys.rs`, `app/pages/src/keys.rs`); this file checks the meaning is wired in a browser: `j` reaches the
 * list's cursor, `/` lands the caret in the search field, and Ctrl-K opens the palette. The cursor is asserted through
 * `document.activeElement`, because focus is what the app made the cursor (`app/pages/src/todos.rs`), so a test that
 * read a private variable would pass while the ring was elsewhere.
 */

import assert from "node:assert/strict";

import { HERE, BASE, IN_PRICE_ORDER, freshConversation, SETTLED, suite, WRITE_BASE, ROWS, ADD_HANDLE, ADD_SHEET } from "./harness";
import stay from "../src/prosopon/stay";
import cast from "../test/cast";

const { todos, mail, counsel } = cast.world;
/** One word that finds the agent's todo AND the first seeded message. */
const query = counsel.name.toLowerCase();

const app = await suite("keyboard");

const cursor = (): Promise<string | null> =>
  app.page.evaluate<string | null>(`document.activeElement?.getAttribute("data-key") ?? null`);

/** What holds the focus, as a red run names it. */
const seen = (): Promise<string> =>
  app.page.evaluate<string>(`(() => { const a = document.activeElement; return a === null ? "nothing" : (a.getAttribute("data-key") ?? a.className) || a.tagName })()`);

/** The page focuses the cursor once it has drawn the move, so a move is waited for, never read at once. */
const focusReaches = async (step: string, holds: string): Promise<void> => {
  try {
    await app.page.waitFor(`(a => ${holds})(document.activeElement)`);
  } catch (error) {
    throw new Error(`${step}: the focus never reached it, and stood on ${await seen()} (${String(error)})`);
  }
};
const arrives = (step: string, key: string): Promise<void> =>
  focusReaches(step, `a?.getAttribute("data-key") === ${JSON.stringify(key)}`);

/** The keys of the first two actions of the page. */
const actions = async (): Promise<[string, string]> =>
  app.page.evaluate(`[...document.querySelectorAll(".todo-next .prosopon-unfolds-title")].slice(0, 2).map((title) => title.dataset.key)`);

app.scene("j and k move the cursor down and up the actions", async () => {
  await app.open(BASE);
  await app.page.waitFor(IN_PRICE_ORDER);
  const [first, second] = await actions();
  await app.page.press("j");
  await arrives("j from nowhere", first);
  await app.page.press("j");
  await arrives("j down to the second action", second);
  await app.page.press("k");
  await arrives("k back to the first", first);
  await app.page.press("k");
  // A wrap would land a task after the press, so the page is let go still before the cursor is read.
  await app.page.evaluate(SETTLED);
  assert.equal(await cursor(), first, `k at the top stays at the top rather than wrapping; the focus stood on ${await seen()}`);
});

// `a` opens the secretary from Todos, and only a writer's page draws a compose box to land in, so its case is
// pressed on the writer's server.
app.scene("slash puts the caret in the search field, and the field then owns the keyboard", async () => {
  for (const [base, key] of [[BASE, "j"], [WRITE_BASE, "a"]] as const) {
    await app.open(base);
    const before = await app.page.evaluate<string>(HERE);
    await app.page.press("/");
    await focusReaches(`/ on ${base}`, `a?.dataset.field === "search"`);
    // The negative property, live: a key in a field is its letter, not a move or a verb.
    await app.page.press(key);
    assert.equal(await app.page.evaluate<string>(`document.querySelector("[data-field=search]").value`), key, `${key} typed into the field, focus on ${await seen()}`);
    assert.equal(await app.page.evaluate<string>(HERE), before, `${key} in the field moved the page`);
    await app.page.press("Escape");
    // Escape shut the search and dropped its words, so the scenes below, which share this profile, see the whole list.
    await app.page.waitFor(`document.querySelector("[data-field=search]") === null`);
    await app.page.waitFor(`document.querySelector("${ROWS}") !== null`);
  }
});

// The source field's completion menu takes Escape, so the sheet that holds the field hears only the next one.
app.scene("a field that takes Escape keeps the page as it is", async () => {
  await app.open(WRITE_BASE);
  await app.page.click(ADD_HANDLE);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.querySelector(".prosopon-sourcefield-text") !== null`);
  await app.page.type(".prosopon-sourcefield-text", "#ci");
  await app.page.waitFor(`document.querySelector(".prosopon-sourcefield-menu:not([hidden]) .prosopon-sourcefield-item") !== null`, { timeout: 30000 });
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelector(".prosopon-sourcefield-menu:not([hidden])") === null`);
  await app.page.evaluate(SETTLED);
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("${ADD_SHEET}") !== null`), true, "the Escape that shut the menu shut the sheet too");
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
});

app.scene("a refused key says why where it is seen", async () => {
  await app.open(BASE);
  await app.page.waitFor(IN_PRICE_ORDER);
  await app.page.press("x");
  await app.page.waitFor(`document.querySelector(".prosopon-keys-why") !== null`);
  const onTop = `(w => { const r = w.getBoundingClientRect(); return w.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)) })(document.querySelector(".prosopon-keys-why"))`;
  assert.equal(await app.page.evaluate<boolean>(onTop), true, "the words are off the window or under something");
});

// Every field a page draws that takes text, on the pages that draw fields, as a writer sees them.
// The page's fields, and those of a sheet stood above it in the window's layer.
const FIELDS = `[...document.querySelectorAll("#view input:not([type=hidden]):not([type=checkbox]):not([type=radio]):not([type=file]):not([disabled]), #view textarea:not([disabled]), #view [contenteditable=true], #layers input:not([type=hidden]):not([type=checkbox]):not([type=radio]):not([type=file]):not([disabled]), #layers textarea:not([disabled])")].filter((e) => e.getClientRects().length > 0)`;
// Each key the keymap binds that a person types as a letter, `g` then a destination's last.
const LETTERS = ["j", "k", "l", "h", "c", "x", "a", "u", "U", "/", "n", "?", "g", "t"];

app.scene("a key pressed in a field of any page is the field's, never the desk's", async () => {
  let fields = 0;
  await app.open(WRITE_BASE);
  for (const hash of ["#/", "#/secretary/default", "#/inbox", "#/settings", "#/mail", `#/todo/${encodeURIComponent(todos.urgent.id)}`]) {
    await app.page.evaluate(`void (location.hash = ${JSON.stringify(hash)})`);
    await app.page.waitFor(`document.querySelector("#view > .prosopon-tile") !== null && document.querySelector("#view .pagewaiting") === null`);
    await app.page.evaluate(SETTLED);
    // The add sheet's fields stand in the window's layer once it is up.
    if (hash === "#/") {
      await app.page.click(ADD_HANDLE);
      await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`);
    }
    const count = await app.page.evaluate<number>(`${FIELDS}.length`);
    for (let i = 0; i < count; i += 1) {
      const field = `${FIELDS}[${i}]`;
      await app.page.evaluate(`void ${field}?.focus()`);
      if (!(await app.page.evaluate<boolean>(`document.activeElement === ${field}`))) continue;
      fields += 1;
      const before = await app.page.evaluate<string>(HERE);
      for (const key of LETTERS) await app.page.press(key);
      await app.page.evaluate(SETTLED);
      const where = `${hash}, field ${i} (${await seen()})`;
      assert.equal(await app.page.evaluate<string>(HERE), before, `a letter in ${where} moved the page`);
      assert.equal(await app.page.evaluate<boolean>(`document.activeElement === ${field}`), true, `a letter in ${where} took the focus away`);
      assert.equal(await app.page.evaluate<boolean>(`document.querySelector('[data-layer="find"]') !== null`), false, `a letter in ${where} opened a sheet`);
    }
    if (hash === "#/") {
      await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
      await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
    }
  }
  assert.ok(fields >= 4, `the pages drew ${fields} fields`);
});

app.scene("Ctrl-K opens the palette and typing filters it", async () => {
  await app.open(BASE);
  await app.page.press("k", { ctrl: true });
  await app.page.waitFor(`document.querySelector('[data-layer="find"] .palette') !== null`);
  assert.equal(
    await app.page.evaluate<string | null>(`document.activeElement?.className ?? null`),
    "draftfield palettefield",
    "the field is the point of the palette; it takes the keyboard immediately",
  );
  const before = await app.page.evaluate<number>(`document.querySelectorAll(".palrow").length`);
  assert.ok(before > 1, `the palette should offer the destinations and the todos, it offered ${before}`);

  await app.page.type(".palettefield", query);
  await app.page.waitFor(`document.querySelectorAll(".palrow").length === 1`);
  assert.equal(
    await app.page.evaluate<string | null>(`document.querySelector(".palrow .palhint")?.textContent ?? null`),
    todos.agents.id,
  );

  await app.page.press("Enter");
  await app.page.waitFor(`${HERE} === "#/todo/${todos.agents.id}"`);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll('[data-layer="find"]').length`),
    0,
    "going somewhere closes the palette",
  );
});

// A row of the palette does on the page beneath what its key does there.
app.scene("the palette's Search row gives the list below it the slash key", async () => {
  await app.open(BASE);
  await app.page.press("k", { ctrl: true });
  await app.page.waitFor(`document.querySelector('[data-layer="find"] .palette') !== null`);
  await app.page.type(".palettefield", "search todos");
  await app.page.waitFor(`[...document.querySelectorAll(".palrow .pallabel")].some((l) => l.textContent === "Search todos")`);
  await app.page.press("Enter");
  await focusReaches("Enter on the Search row", `a?.dataset.field === "search"`);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('[data-layer="find"]').length`), 0, "the row lets the palette go");
  // The focus is left on no field, as the scenes below share this page.
  await app.page.evaluate(`document.activeElement instanceof HTMLElement && document.activeElement.blur()`);
});

// The sheet holds the keys while it is open, and the page that held them has them again once it is let go.
app.scene("Escape lets the palette go and the list below holds its keys again", async () => {
  await app.open(BASE);
  await app.page.press("k", { ctrl: true });
  await app.page.waitFor(`document.querySelector('[data-layer="find"] .palette') !== null`);
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelectorAll('[data-layer="find"]').length === 0`);
  await app.page.press("j");
  await arrives("j after the sheet", (await actions())[0]);
});

// The fixture's own notmuch database holds two synthetic messages, the first about the same deed as the agent's todo,
// so one query matches a local row and a mail row together.
app.scene("the mail group appears below the local rows without disturbing them", async () => {
  await app.open(BASE);
  await app.page.press("k", { ctrl: true });
  await app.page.waitFor(`document.querySelector('[data-layer="find"] .palette') !== null`);
  await app.page.type(".palettefield", query);
  await app.page.waitFor(`document.querySelectorAll(".palrow").length === 1`);
  assert.equal(
    await app.page.evaluate<string | null>(`document.querySelector(".palrow .palhint")?.textContent ?? null`),
    todos.agents.id,
    "the local row is on screen at once, before any async answer could have arrived",
  );

  // The debounce (250ms) plus the round trip to the fixture's own database.
  await app.page.waitFor(
    `[...document.querySelectorAll(".palgroup")].some((p) => p.textContent === "Mail")`,
    { timeout: 8000 },
  );
  assert.equal(
    await app.page.evaluate<string | null>(
      `[...document.querySelectorAll(".palrow")]
        .find((r) => r.querySelector(".palhint")?.textContent !== "${todos.agents.id}")
        ?.querySelector(".pallabel")?.textContent ?? null`,
    ),
    mail[0].subject,
  );
  assert.equal(
    await app.page.evaluate<string | null>(
      `[...document.querySelectorAll(".palrow")]
        .find((r) => r.querySelector(".palhint")?.textContent !== "${todos.agents.id}")
        ?.querySelector(".palhint")?.textContent ?? null`,
    ),
    counsel.email,
  );
  // The group is appended below the local row, not instead of it.
  assert.equal(
    await app.page.evaluate<string | null>(`document.querySelector(".palrow .palhint")?.textContent ?? null`),
    todos.agents.id,
  );
  await app.page.press("Escape");
});

// The second seeded subject matches nothing local, so its one row proves a mail row is a real destination.
app.scene("a seeded mail result opens on Enter, and its page draws the message", async () => {
  await app.open(BASE);
  await app.page.press("k", { ctrl: true });
  await app.page.waitFor(`document.querySelector('[data-layer="find"] .palette') !== null`);
  await app.page.type(".palettefield", "ferret census");
  await app.page.waitFor(
    `[...document.querySelectorAll(".palgroup")].some((p) => p.textContent === "Mail")`,
    { timeout: 8000 },
  );
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll(".palrow").length`),
    1,
    "the seeded subject matches nothing else, local or mail",
  );
  assert.equal(
    await app.page.evaluate<string | null>(`document.querySelector(".palrow .pallabel")?.textContent ?? null`),
    mail[1].subject,
  );
  await app.page.press("Enter");
  await app.page.waitFor(`${HERE}.startsWith("#/mail/")`);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll('[data-layer="find"]').length`),
    0,
    "opening the message closes the palette",
  );
  await app.page.waitFor(`document.body.textContent.includes(${JSON.stringify(mail[1].subject)})`);
});

/**
 * A short window stands in for the keyboard: the button that ends a write stays in reach while a person types. The
 * page may be scrolled to a composer's Send, not the sheet to its button.
 * The layout has fractions of a pixel, so a button that ends on the window's foot can end a fraction below it.
 */
const reached = (selector: string, scroll: boolean): string => `(() => {
  const button = document.querySelector(${JSON.stringify(selector)});
  if (${scroll}) button.scrollIntoView({ block: "nearest" });
  const r = button.getBoundingClientRect();
  const at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  return { button: at !== null && button.contains(at), inWindow: r.top >= 0 && r.bottom <= innerHeight + 1, covered: at?.className ?? "nothing" };
})()`;

app.scene("with the keyboard up on a phone, Add todo and a new conversation's Send answer a tap", async () => {
  await app.resize([390, 844]);
  await app.open(WRITE_BASE);
  await app.page.click(ADD_HANDLE);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null && document.getAnimations().length === 0`);
  await app.page.waitFor(`document.querySelector(".prosopon-sourcefield-text") !== null`);
  await app.page.type(".prosopon-sourcefield-text", "one\ntwo\nthree\nfour\n*five*");
  await app.page.waitFor(`document.querySelector(".prosopon-sourcefield-preview strong")?.textContent === "five"`, { timeout: 20000 });
  const drawn = await app.page.evaluate<{ button: boolean; inWindow: boolean; covered: string }>(reached(".addbtn", false));
  assert.ok(drawn.button && drawn.inWindow, `Add todo under a preview: ${JSON.stringify(drawn)}`);

  await app.resize([360, 400]);
  await app.page.evaluate(`document.querySelector(".prosopon-sourcefield-text").focus()`);
  const add = await app.page.evaluate<{ button: boolean; inWindow: boolean; covered: string }>(reached(".addbtn", false));
  assert.ok(add.button && add.inWindow, `Add todo at 400 px tall: ${JSON.stringify(add)}`);
  await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);

  await app.resize([360, 330]);
  const id = await freshConversation(app.page, WRITE_BASE, "Keyboard");
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  // The default conversation's composer stays on screen until this page mounts over it, and the mount takes the focus and the scroll.
  await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent.trim() === "Keyboard" && document.querySelector("#compose") !== null`);
  await app.page.type("#compose", "one\ntwo\nthree\nfour\nfive");
  const send = await app.page.evaluate<{ button: boolean; inWindow: boolean; covered: string }>(reached(".composesend", true));
  assert.ok(send.button && send.inWindow, `Send at 330 px tall: ${JSON.stringify(send)}`);
  const [left, right] = await app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector(".compose").getBoundingClientRect(); return [r.left, innerWidth - r.right]; })()`);
  assert.ok(left <= right + 1, `the composer starts ${left} px in and ends ${right} px before the edge: Home keeps room beside it`);
  const [x, y] = await app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector(".composesend").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  // Typing moved the composer, and a press on what has just moved does nothing. One raw press: a second aim would hide a miss.
  await new Promise((done) => setTimeout(done, stay.WINDOW_MS));
  await app.page.pointer("Down", [x, y], "Mouse");
  await app.page.pointer("Up", [x, y], "Mouse");
  await app.page.waitFor(`document.querySelector("#compose").value === ""`);
  assert.equal(await app.page.evaluate<string>(HERE), `#/secretary/${id}`, "the tap sent the question and opened no other page");

  // Answered, the composer sticks: it rests on the window's foot, and a second press on Send still sends.
  await app.page.waitFor(`document.querySelector(".turnanswer") !== null`, { timeout: 20000 });
  await app.page.type("#compose", "give me a rendered answer");
  const rest = await app.page.evaluate<number>(`innerHeight - document.querySelector(".compose").getBoundingClientRect().bottom`);
  assert.ok(Math.abs(rest) <= 1, `the composer stands ${rest} px above the window's foot`);
  const [ax, ay] = await app.page.evaluate<[number, number]>(`(() => { const r = document.querySelector(".composesend").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  await new Promise((done) => setTimeout(done, stay.WINDOW_MS));
  await app.page.pointer("Down", [ax, ay], "Mouse");
  await app.page.pointer("Up", [ax, ay], "Mouse");
  await app.page.waitFor(`document.querySelector("#compose").value === ""`);

  // Held sideways, with nothing focused, a conversation page keeps its bar: the person can leave by it.
  await app.resize([844, 390]);
  await app.page.evaluate(`document.activeElement?.blur()`);
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#bar").getClientRects().length > 0`), true, "the bar is hidden with no field focused");
});
