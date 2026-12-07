/**
 * The Prosopon example application, built and served with no deployment behind it (`scripts/prosopon-example.sh`), in a
 * browser: the counter counts and its block is filled by the page's port, a new row takes the focus, and each row keeps
 * its words when the rows are moved.
 */

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { after } from "node:test";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { PHONE, suite } from "./harness";

const app = await suite("example", PHONE, "Reads");

const site = mkdtempSync(join(tmpdir(), "prosopon-example-"));
execFileSync("scripts/prosopon-example.sh", ["build", site], { encoding: "utf8" });
const server = spawn("node", ["web/example/serve.mjs", site, "0"], { stdio: ["ignore", "pipe", "pipe"] });
after(() => void server.kill());
// The server prints its address as its one line.
const BASE = await new Promise<string>((found, lost) => {
  server.on("error", lost);
  server.stdout?.on("data", (line) => found(line.toString().trim()));
});

const fields = `[...document.querySelectorAll("[data-field]")].map((n) => [n.dataset.field, n.value])`;

app.scene("the example counts, fills its block, and keeps each row's words when the rows move", async () => {
  await app.page.navigate(BASE);
  await app.page.waitFor(`document.querySelector(".count")?.textContent === "Count: 0"`);
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "0 squared is 0"`);

  await app.page.click(".increment");
  await app.page.click(".increment");
  await app.page.waitFor(`document.querySelector(".count")?.textContent === "Count: 2"`);
  await app.page.waitFor(`document.querySelector(".typeset .block")?.textContent === "2 squared is 4"`);

  await app.page.click(".add");
  await app.page.waitFor(`document.activeElement?.dataset.field === "row-0"`);
  await app.page.click(".add");
  await app.page.waitFor(`document.activeElement?.dataset.field === "row-1"`);

  await app.page.type(`[data-field="row-0"]`, "first words");
  await app.page.type(`[data-field="row-1"]`, "second words");
  assert.deepEqual(await app.page.evaluate(fields), [["row-0", "first words"], ["row-1", "second words"]]);

  await app.page.clickNode(`document.querySelectorAll(".row .down")[0]`);
  await app.page.waitFor(`document.querySelector("[data-field]")?.dataset.field === "row-1"`);
  assert.deepEqual(await app.page.evaluate(fields), [["row-1", "second words"], ["row-0", "first words"]], "each row kept its words and moved with its field");
});
