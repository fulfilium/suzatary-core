/**
 * A reported coding session's card, over the conversation the fixture's `a_coding_session` seeds on the write server:
 * it shows the branch, the diff stat's total and the branch's commits whole, and dropping needs a reason and ends the session.
 * Nothing is fired here; the fixture's routine is unreachable by construction.
 */

import assert from "node:assert/strict";

import { HERE, WRITE_BASE, suite } from "./harness";

const app = await suite("coding");

const SESSION = ".proposal .codingsession";

// What a failure writes down of the card: its register and intent as it draws them, and its DOM whole.
const PROBE = `(() => { const n = document.querySelector('${SESSION}'); return n === null ? null : { ui: n.dataset.ui, asked: n.dataset.asked, hash: ${HERE}, focus: document.activeElement?.className ?? null, place: document.querySelector(".answerplace")?.hidden, turns: [...document.querySelectorAll(".turnheld")].map((t) => t.dataset.who + ": " + t.textContent.slice(0, 60)), html: new XMLSerializer().serializeToString(n) }; })()`;

app.scene("a reported session shows its report, then is dropped", async () => {
  const { mark } = await app.journal();
  mark("open");
  await app.page.navigate(`${WRITE_BASE}/#/secretary/codingsession`);
  await app.page.reload();
  await app.page.waitFor(`document.querySelector('${SESSION}.codingsession-reported') !== null`, {
    timeout: 15000,
  });

  const text = (selector: string): Promise<string> =>
    app.page.evaluate<string>(`document.querySelector('${selector}')?.textContent ?? ""`);
  assert.equal(await text(`${SESSION} .codinghead`), "Reported on claude/c0dec0dec0de-retitle");
  assert.equal(await text(`${SESSION} .codingtotal`), "1 file, +1 −1");
  assert.match(await text(`${SESSION} .codingreport`), /Gates: cargo test and web-test green\./);
  assert.match(await text(".proposal .proposaloutcome"), /started a coding session/);

  mark("drop");
  await app.page.click(`${SESSION} .act-drop`);
  mark("drop with no reason");
  await app.page.click(`${SESSION} .act-drop.confirming`);
  assert.equal(
    await app.page.evaluate<number>(`document.querySelectorAll('${SESSION}.codingsession-dropped').length`),
    0,
    "no reason, no drop",
  );
  // The drop step and its half-typed reason outlive a redraw: the page drawn again from nothing finds both.
  mark("type done");
  await app.page.type(`${SESSION} [data-field^=reason]`, "done");
  mark("leave");
  await app.page.navigate(`${WRITE_BASE}/#/secretary`);
  await app.page.waitFor(`document.querySelector('${SESSION}') === null`, { timeout: 8000 });
  mark("back");
  await app.page.navigate(`${WRITE_BASE}/#/secretary/codingsession`);
  await app.page.waitFor(`document.querySelector('${SESSION} .act-drop.confirming') !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector('${SESSION} [data-field^=reason]').value`), "done");
  await app.page.type(`${SESSION} [data-field^=reason]`, " by hand");
  assert.equal(await app.page.evaluate<string>(`document.querySelector('${SESSION} [data-field^=reason]').value`), "done by hand");
  mark("drop done by hand");
  await app.page.click(`${SESSION} .act-drop.confirming`);
  await app.page.waitFor(`document.querySelector('${SESSION}.codingsession-dropped') !== null`, {
    timeout: 10000,
  });
  assert.equal(await text(`${SESSION} .codinghead`), "Dropped: done by hand");
}, PROBE);
