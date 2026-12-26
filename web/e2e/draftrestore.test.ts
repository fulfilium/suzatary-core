/**
 * The composer's draft is the question whole: what was written, the references it names and the files attached to it
 * are in the box again after a reload, read from the device's own storage.
 */

import assert from "node:assert/strict";

import { WRITE_BASE, converse, suite, tapped } from "./harness";

const app = await suite("draftrestore");

// The smallest file the box takes as a PDF: its first bytes name it.
const PDF = "%PDF-1.4\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";

const COMPOSED = `JSON.stringify({
  text: document.querySelector("#compose").value,
  chips: [...document.querySelectorAll(".chipwords")].map((c) => c.textContent),
  files: [...document.querySelectorAll(".composethumbs .filename")].map((n) => n.textContent),
})`;
type Composed = { text: string; chips: string[]; files: string[] };

app.scene("a question written with a chip and a file is whole in the box after a reload", async () => {
  await converse(app.page, WRITE_BASE, "propose a summary changeset");
  await app.page.waitFor(`document.querySelector(".act-replyto") !== null`, { timeout: 20000 });
  await tapped(app.page, ".act-replyto");
  await app.page.waitFor(`document.querySelector(".chipwords")?.textContent === "Proposed changes"`);
  await app.page.evaluate(`(() => {
    const files = new DataTransfer();
    files.items.add(new File([${JSON.stringify(PDF)}], "notice.pdf", { type: "application/pdf" }));
    const input = document.querySelector(".composeattach input[type=file]");
    input.files = files.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  await app.page.waitFor(`document.querySelector(".composethumbs .filename") !== null`);
  await app.page.type("#compose", "what is due?");
  const written = JSON.parse(await app.page.evaluate<string>(COMPOSED)) as Composed;
  assert.deepEqual(written, { text: "what is due?", chips: ["Proposed changes"], files: ["notice.pdf"] });

  await app.page.reload();
  await app.page.waitFor(`document.querySelector("#compose")?.value === "what is due?"`, { timeout: 15000 });
  await app.page.waitFor(`document.querySelector(".chipwords")?.textContent === "Proposed changes" && document.querySelector(".composethumbs .filename") !== null`);
  assert.deepEqual(JSON.parse(await app.page.evaluate<string>(COMPOSED)) as Composed, written);
});
