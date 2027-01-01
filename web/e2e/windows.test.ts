/**
 * The journey across this app's own pages on the desktop of windows, at a phone's width and at a desk's: from a card in
 * the Inbox to its todo, its letter, a question about the letter, back to the todo by Home, a window taken out, and Back.
 * How windows open, turn and are dragged is the library's, whose own scenes prove it.
 */

import assert from "node:assert/strict";
import { join } from "node:path";

import { ASK, BASE, MENTION, PHONE, PICTURES, WIDE, WRITE_BASE, fromHome, openInbox, suite, tapped } from "./harness";
import cast from "../test/cast";

const { todos, mail } = cast.world;

const app = await suite("windows");

const agents = `#/todo/${todos.agents.id}`;
const drawn = "#view .todoview .todobody";

for (const [width, size] of [["phone", PHONE], ["wide", WIDE]] as const) {
  app.scene(`from a card to its todo, its letter, a question about it, and back to the todo by Home (${width})`, async () => {
    const here = (): Promise<string> => app.page.evaluate<string>("location.hash");
    const picture = (step: string): Promise<void> => app.page.screenshot(join(PICTURES, `journey-${width}-${step}.png`));
    await app.resize(size);
    await app.open(WRITE_BASE);
    await fromHome(app.page, "#/inbox");
    await openInbox(app.page, WRITE_BASE);
    const cited = `.inboxpage .proposalsources ${MENTION}[href="${agents}"]`;
    await app.page.waitFor(`document.querySelector('${cited}') !== null`);
    await app.page.evaluate(`document.querySelector('${cited}').scrollIntoView({ block: "center" })`);
    await picture("1-inbox");

    await tapped(app.page, cited);
    await app.page.waitFor(`location.hash === "${agents}" && document.querySelector('${drawn}') !== null`, { timeout: 15000 });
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
    await app.page.waitFor(`location.hash === "${agents}" && document.querySelector('${drawn}') !== null`);
    assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('${drawn}').length`), 1, "the todo stands once");
    await picture("5-todo-by-home");

    await tapped(app.page, '#bar button[aria-label="Take out"]');
    await app.page.waitFor(`location.hash !== "${agents}" && document.querySelector('${drawn}') === null`);
    await picture("6-taken-out");

    await app.page.evaluate("history.back()");
    await app.page.waitFor(`location.hash === "${agents}" && document.querySelector('${drawn}') !== null`);
    await app.page.evaluate("history.back()");
    await app.page.waitFor(`document.querySelector("#view .panelbody #compose") !== null`);
    await app.page.evaluate("history.back()");
    await app.page.waitFor(`location.hash === ${JSON.stringify(letter)} && document.querySelector("#view .mailmessage") !== null`);
  });
}

app.scene("an address kept from before the windows opens the page it names before its tilde", async () => {
  await app.resize(PHONE);
  await app.page.navigate(`${BASE}/${agents}~|!(/)`);
  await app.page.waitFor(`document.querySelector('${drawn}') !== null && location.hash === "${agents}"`, { timeout: 15000 });
});
