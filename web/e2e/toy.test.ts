/**
 * A second application mounts, steps and draws through the framework's host (`toyapp.ts`): its program's first patches
 * are painted, its timer is performed by the handler it registered, the answer is stepped and drawn, and a move of the
 * address is performed while the page is drawn and dropped while it is hidden, by the verdict the toy declared on the
 * effect. The toy's shell reads its own manifest. The last scene is about the harness: what a wait says of a page that
 * no longer answers.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

import { BASE, PHONE, suite } from "./harness";
import type { Report } from "./toyapp";

const app = await suite("toy", PHONE);

const TOY = execFileSync("esbuild", ["web/e2e/toyapp.ts", "--bundle", "--format=iife", "--global-name=toyapp", "--target=es2022", "--log-level=error"], { encoding: "utf8" });
const run = (shown: string): string => `(async () => { window.toyapp ??= (() => { ${TOY}; return toyapp; })(); return window.toyapp.toy(${JSON.stringify(shown)}); })()`;

app.scene("a one-page application of its own mounts, draws, performs its effects by name and steps on their answers", async () => {
  await app.page.navigate(`${BASE}/#/about`);
  const drawn = await app.page.evaluate<Report>(run("Drawn"));
  assert.equal(drawn.drawn, "hello 0", "the program's first patches are painted at once");
  assert.equal(drawn.later, "hello 1", "the timer's handler answered, the program stepped and the page drew its answer");
  assert.deepEqual(drawn.moves, ["#/elsewhere"], "a page that is drawn performs a move of the address");
  assert.deepEqual(drawn.caches, ["toy-shell-b1", "toy-content", "toy-current"], "the shell's caches are named for the toy");
  assert.equal(drawn.route, JSON.stringify({ type: "Kept", kept: { type: "Built", build: "b1", file: "toy.js" } }), "the toy's file is the toy's manifest's");
});

app.scene("a hidden page performs what its verdict says and drops a move of the address", async () => {
  await app.page.navigate(`${BASE}/#/about`);
  const hidden = await app.page.evaluate<Report>(run("Hidden"));
  assert.equal(hidden.later, "hello 1", "a hidden page's timer still answers");
  assert.deepEqual(hidden.moves, [], "a hidden page's move of the address is dropped");
});

app.scene("a wait that does not settle says whether the page's thread answers or runs a script that has not ended", async () => {
  await app.page.evaluate(`void setTimeout(() => { const until = performance.now() + 6000; while (performance.now() < until); })`);
  await assert.rejects(app.page.evaluate("1 + 1", 500), /did not settle[^]*running JavaScript that has not ended/);
  assert.equal(await app.page.evaluate("1 + 1"), 2, "the page answers again once its script ends");
  await assert.rejects(app.page.evaluate("new Promise(() => {})", 500), /did not settle[^]*only this promise is still open/);
});
