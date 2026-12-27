// The Prodrome's device host, `prodrome/`, names nothing of the application: the application's stores and databases reach it as
// data. It may reach the algebra, IndexedDB, the decoders, what the core's machines say (printed from the Rust), and the framework's timing measure.

import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const SRC = "web/src";

const DEVICE = [/^prodrome\//, /^algebra\//, /^app\/idb\.ts$/, /^prosopon\/measure\.ts$/, /^wire\/decoder\.ts$/, /^wire\/generated\/(machines|spoken)\.ts$/];

const filesOf = (dir: string): string[] => readdirSync(join(SRC, dir)).filter((f) => f.endsWith(".ts") && !f.endsWith(".d.ts")).map((f) => `${dir}/${f}`);

const importsOf = (file: string): string[] =>
  [...readFileSync(join(SRC, file), "utf8").matchAll(/(?:from|import\()\s*"(\.[^"]*)"/g)].map((m) => {
    const at = join(dirname(file), m[1] ?? "");
    return existsSync(join(SRC, `${at}.ts`)) ? `${at}.ts` : at;
  });

const reached = (roots: readonly string[]): Map<string, string> => {
  const from = new Map<string, string>();
  const todo = [...roots];
  for (let file = todo.pop(); file !== undefined; file = todo.pop()) {
    for (const to of importsOf(file)) {
      if (from.has(to) || roots.includes(to)) continue;
      from.set(to, file);
      if (to.endsWith(".ts")) todo.push(to);
    }
  }
  return from;
};

const codeOf = (file: string): string =>
  readFileSync(join(SRC, file), "utf8").split("\n").filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join("\n");

test("the device host imports nothing of the application, by path, however far an import leads", () => {
  const roots = filesOf("prodrome");
  assert.ok(roots.length >= 7, "the device host's files were found");
  for (const [to, by] of reached(roots)) assert.ok(DEVICE.some((ok) => ok.test(to)), `${by} reaches ${to}, which is the application's`);
});

test("no file of the device host names the application, an API path or one of its stores", () => {
  for (const file of filesOf("prodrome"))
    assert.ok(!/suzatary|\/api\/|"(inbox|lines|topics|topic-aliases|asks|chain|blocks)"/i.test(codeOf(file)), `${file} names the application`);
});
