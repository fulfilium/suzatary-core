/**
 * Mail, a message and a thread, drawn by their Rust programs (`app/pages/src/{mail,message,thread}.rs`) in a real
 * browser against the real box's corpus of the seeded messages: a search is a navigation to its address, a row opens
 * its message, its body is text, and Back returns to the list.
 */

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { BASE, PHONE, suite } from "./harness";
import cast from "../test/cast";

const { mail } = cast.world;
const [, ferret] = mail;

const app = await suite("mail");

/** Where the gallery's pictures go: the gate uploads `phone-*.png` from here. */
const SHOTS = process.env["SUZATARY_SHOTS"] ?? join(tmpdir(), "suzatary-shots");
mkdirSync(SHOTS, { recursive: true });

const subjects = (): Promise<string[]> =>
  app.page.evaluate<string[]>(`[...document.querySelectorAll(".mailpage .maillist .prosopon-item-title")].map((n) => n.textContent)`);

app.scene("Mail is a search away: the query goes to its own address, and the list holds what matches", async () => {
  await app.open(BASE);
  await app.page.evaluate(`location.hash = "#/mail"`);
  await app.page.waitFor(`document.querySelector(".mailpage .maillist") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".mailpage h1.pagetitle").textContent`), "Mail");
  assert.equal(
    await app.page.evaluate<string | null>(`document.querySelector(".mailpage .prosopon-choice [aria-current=true]")?.textContent ?? null`),
    "All",
    "every account is the one that is lit",
  );

  await app.page.type("#mailsearch", "ferret");
  await app.page.press("Enter");
  await app.page.waitFor(`location.hash === "#/mail?q=ferret"`);
  await app.page.waitFor(`document.querySelector(".mailpage h1.pagetitle")?.textContent === "Mail search"`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length === 1`, { timeout: 15000 });
  assert.deepEqual(await subjects(), [ferret.subject]);
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#mailsearch").value`), "ferret", "the field holds the query");
  assert.match(await app.page.evaluate<string>(`document.querySelector(".mailpage .count").textContent`), /^1 message matching/);

  await app.resize(PHONE);
  await app.page.evaluate(`location.hash = "#/mail?q=*"`);
  await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length > 1`, { timeout: 15000 });
  await app.page.screenshot(join(SHOTS, "phone-light-mail.png"));
});

app.scene("a row opens its message, whose body is text, and Back returns to the list", async () => {
  await app.open(BASE);
  await app.page.evaluate(`location.hash = "#/mail?q=ferret"`);
  await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length === 1`, { timeout: 15000 });
  await app.page.click(".mailpage .maillist .prosopon-item-open");
  await app.page.waitFor(`location.hash.startsWith("#/mail/")`);
  await app.page.waitFor(`document.querySelector(".mailmessage .mailbody") !== null`, { timeout: 15000 });
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".mailmessage h1.pagetitle").textContent`), ferret.subject);
  assert.ok(
    (await app.page.evaluate<string>(`document.querySelector(".mailmessage .mailbody").textContent`)).includes(ferret.body),
    "the body is the message's text",
  );
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll(".mailmessage .mailbody *").length`), 0, "a body holds no element");
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll('#view a[href^="#/aside"]').length`), 0, "the page draws no door of its own");
  assert.equal(await app.page.evaluate<string>(`document.querySelector(".mailmessage .why .prosopon-fold").getAttribute("aria-expanded")`), "false", "the headers are folded");

  await app.page.click(".mailmessage button.back");
  await app.page.waitFor(`location.hash === "#/mail?q=ferret"`);
  await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length === 1`, { timeout: 15000 });
});

app.scene("a message draws the todos it is the source of, each opening its todo, with no act for a viewer", async () => {
  const { agents } = cast.world.todos;
  await app.open(BASE);
  await app.page.evaluate(`location.hash = "#/mail?q=harrow"`);
  await app.page.waitFor(`document.querySelectorAll(".mailpage .maillist .prosopon-item").length === 1`, { timeout: 15000 });
  await app.page.click(".mailpage .maillist .prosopon-item-open");
  const card = `document.querySelector('.mailmessage .cards article.card[data-todo="${agents.id}"]')`;
  await app.page.waitFor(`${card} !== null`, { timeout: 15000 });
  assert.deepEqual(
    await app.page.evaluate<string[]>(`[...document.querySelectorAll(".mailmessage .cards article.card")].map((c) => c.dataset.todo)`),
    [agents.id],
  );
  assert.equal(await app.page.evaluate<string>(`[...document.querySelectorAll(".mailmessage h2")].find((h) => h.textContent.startsWith("Todos"))?.textContent ?? ""`), "Todos from this mail (1)");
  assert.equal(await app.page.evaluate<string>(`${card}.querySelector("a.cardopen").getAttribute("href")`), `#/todo/${agents.id}`);
  assert.match(await app.page.evaluate<string>(`${card}.querySelector(".rowtitle.assource").textContent`), /Harrow/, "the agent's words, never rendered");
  assert.ok(await app.page.evaluate<boolean>(`[...${card}.querySelectorAll(".cardmeta .chip")].some((c) => c.textContent === "unconfirmed")`));
  assert.equal(await app.page.evaluate<number>(`${card}.querySelectorAll("button").length`), 0, "a viewer is offered no act");
  await app.page.click(`.mailmessage .cards article.card[data-todo="${agents.id}"] a.cardopen`);
  // The address names the todo, and what it was opened over after it.
  await app.page.waitFor(`location.hash.startsWith("#/todo/${agents.id}") && document.querySelector(".todoview") !== null`);
});
