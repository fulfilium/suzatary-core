/**
 * The composer's draft is the question whole: what was written, the references it names and the files attached to it
 * are in the box again after a reload, read from the device's own storage.
 */

import assert from "node:assert/strict";

import { WRITE_BASE, suite } from "./harness";
import cast from "../test/cast";

const { todos } = cast.world;

const app = await suite("draftrestore");

// The smallest file the box takes as a PDF: its first bytes name it.
const PDF = "%PDF-1.4\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";

const COMPOSED = `JSON.stringify({
  text: document.querySelector(".composebox").value,
  chips: [...document.querySelectorAll(".composechip")].map((c) => c.firstChild.textContent),
  files: [...document.querySelectorAll(".composethumbs .filename")].map((n) => n.textContent),
})`;
type Composed = { text: string; chips: string[]; files: string[] };

app.scene("a question written with a chip and a file is whole in the box after a reload", async () => {
  await app.page.navigate(`${WRITE_BASE}/#/secretary?ref=todo:life/${todos.urgent.id}`);
  await app.page.waitFor(`document.querySelector(".composebox") !== null && document.querySelector(".composechip") !== null`, { timeout: 15000 });
  await app.page.evaluate(`(() => {
    const files = new DataTransfer();
    files.items.add(new File([${JSON.stringify(PDF)}], "notice.pdf", { type: "application/pdf" }));
    const input = document.querySelector(".composeattach input[type=file]");
    input.files = files.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  await app.page.waitFor(`document.querySelector(".composethumbs .filename") !== null`);
  await app.page.type(".composebox", "what is due?");
  const written = JSON.parse(await app.page.evaluate<string>(COMPOSED)) as Composed;
  assert.deepEqual(written, { text: "what is due?", chips: [`todo:life/${todos.urgent.id}`], files: ["notice.pdf"] });

  // The address no longer seeds the chip, so the box can hold it only from its draft.
  await app.page.evaluate(`location.hash = "#/secretary/default"`);
  assert.equal(await app.page.evaluate<string>(`location.hash`), "#/secretary/default");
  await app.page.reload();
  await app.page.waitFor(`document.querySelector(".composebox")?.value === "what is due?"`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector(".composechip") !== null && document.querySelector(".composethumbs .filename") !== null`);
  assert.deepEqual(JSON.parse(await app.page.evaluate<string>(COMPOSED)) as Composed, written);
});
