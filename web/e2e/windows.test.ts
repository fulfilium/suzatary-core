/**
 * The journey across this app's own pages on the desktop of windows, at a phone's width and at a desk's: from a card in
 * the Inbox to its todo, its letter, a question about the letter, back to the todo by Home, a window taken out, and Back.
 * How windows open, turn and are dragged is the library's, whose own scenes prove it.
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { HERE, ASK, BASE, MENTION, PHONE, PICTURES, SETTLED, WIDE, WRITE_BASE, closes, fromHome, openInPlace, openInbox, openTodo, row, rowActs, suite, tapped, unfolded, TAKE_OUT } from "./harness";
import cast from "../test/cast";

const { todos, mail } = cast.world;

const app = await suite("windows");

const urgent = `#/todo/${todos.urgent.id}`;
const agents = `#/todo/${todos.agents.id}`;
const offered = (verb: string): string => `(document.querySelector('#bar button[aria-label="${verb}"]') !== null)`;
const drawn = "#view .todoview .todobody";

for (const [width, size] of [["phone", [412, 915]], ["wide", WIDE]] as const) {
  app.scene(`from a card to its todo, its letter, a question about it, and back to the todo by Home (${width})`, async () => {
    const here = (): Promise<string> => app.page.evaluate<string>(HERE);
    const picture = (step: string): Promise<void> => app.page.screenshot(join(PICTURES, `journey-${width}-${step}.png`));
    await app.resize(size);
    await app.open(WRITE_BASE);
    // The box reads a letter by its hash once a list has named it, as every sync does.
    await app.page.evaluate('fetch("/api/mail/search?q=*").then((r) => r.text())');
    await fromHome(app.page, "#/inbox");
    await openInbox(app.page, WRITE_BASE);
    const card = '.inboxpage .proposal[data-conversation="lease"]';
    const cited = `${card} .proposalsources ${MENTION}[href="${agents}"]`;
    await unfolded(app.page, `${card} .proposaldetails .prosopon-fold`);
    await app.page.waitFor(`document.querySelector('${cited}') !== null`);
    await app.page.evaluate(`document.querySelector('${cited}').scrollIntoView({ block: "center" })`);
    await picture("1-inbox");

    await tapped(app.page, cited);
    await app.page.waitFor(`${HERE} === "${agents}" && document.querySelector('${drawn}') !== null`, { timeout: 15000 });
    await picture("2-todo");

    await tapped(app.page, `#view .todoview ${MENTION}[href^="#/mail/"]`);
    await app.page.waitFor(`document.querySelector("#view .mailmessage h1.pagetitle")?.textContent === ${JSON.stringify(mail[0]?.subject)}`, { timeout: 15000 });
    const letter = await here();
    await picture("3-letter");

    await tapped(app.page, ASK);
    await app.page.waitFor(`document.querySelector("#view .panelbody #compose") !== null`, { timeout: 15000 });
    await app.page.type("#compose", "who signs it");
    await tapped(app.page, ".composesend");
    await app.page.waitFor(`document.querySelector("#view .panelbody .turnheld[data-who=model] .turnanswer") !== null`, { timeout: 20000 });
    await picture("4-talk");

    await fromHome(app.page, agents);
    await app.page.waitFor(`${HERE} === "${agents}" && document.querySelector('${drawn}') !== null`);
    assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${drawn}').length`), 1, "the todo stands once");
    await picture("5-todo-by-home");

    await tapped(app.page, '.prosopon-names-way a[href="#/"]');
    await app.page.waitFor(`${HERE} === "#/" && document.querySelector('${row(todos.urgent.id)}') !== null`);
    await openInPlace(app.page, todos.urgent.id);
    await tapped(app.page, `${rowActs(todos.urgent.id)} a[href="${urgent}"]`);
    await app.page.waitFor(`${HERE} === "${urgent}" && ${offered("Take out")}`);
    const desk = await app.page.evaluate<string>("location.hash");
    await tapped(app.page, TAKE_OUT);
    await app.page.waitFor(`${HERE} === "${urgent}" && !${offered("Take out")} && document.querySelector('${drawn}') !== null`);
    await picture("6-taken-out");

    await app.page.evaluate("history.back()");
    await app.page.waitFor(`location.hash === ${JSON.stringify(desk)} && ${offered("Take out")}`);
    await app.page.evaluate("history.go(-3)");
    await app.page.waitFor(`document.querySelector("#view .panelbody #compose") !== null`);
    await app.page.evaluate("history.back()");
    await app.page.waitFor(`${HERE} === ${JSON.stringify(letter)} && document.querySelector("#view .mailmessage") !== null`);
  });
}

app.scene("an address kept from before the windows opens the page it names before its tilde", async () => {
  await app.resize(PHONE);
  await app.page.navigate(`${BASE}/${agents}~|!(/)`);
  await app.page.waitFor(`document.querySelector('${drawn}') !== null && ${HERE} === "${agents}"`, { timeout: 15000 });
});

app.scene("a letter is one window named by its subject, from Mail and from its todo, and a closed one stays closed", async () => {
  await app.resize(WIDE);
  await app.open(BASE, "#/mail?q=*");
  const subject = mail[0]?.subject ?? "";
  const letters = `[...document.querySelectorAll(".prosopon-names button")].filter((b) => b.getAttribute("aria-label") === ${JSON.stringify(`Close ${subject}`)}).length`;
  const fromTodo = async (): Promise<void> => {
    await fromHome(app.page, "#/");
    await openTodo(app.page, todos.agents.id);
    await tapped(app.page, `#view .todoview ${MENTION}[href^="#/mail/"]`);
    await app.page.waitFor(`${letters} === 1`, { timeout: 15000 });
  };
  await fromTodo();
  const letter = await app.page.evaluate<string>(HERE);
  await fromHome(app.page, "#/mail");
  await tapped(app.page, `#view a[href="${letter}"]`);
  await app.page.waitFor(`${HERE} === ${JSON.stringify(letter)}`);
  await app.page.evaluate(SETTLED);
  assert.equal(await app.page.evaluate<number>(letters), 1, "the letter stands once");
  await tapped(app.page, closes(subject));
  await app.page.waitFor(`${letters} === 0`);
  await app.page.evaluate(SETTLED);
  assert.equal(await app.page.evaluate<number>(letters), 0, "a closed window does not come back");
});
