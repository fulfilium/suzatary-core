// The framework's files name nothing of the application: the painter and the host import only each other, the algebra
// they stand on, the view tree's generated contract and the timing measure. A second application then takes both by
// moving files, and the moved files compile unchanged. The Prodrome's device host, `prodrome/`, is held to the same
// rule: the application's stores and databases reach it as data.

import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const SRC = "web/src";

// What a framework file may reach, by path from web/src.
const FRAMEWORK = [/^painter\//, /^host\//, /^algebra\//, /^wire\/generated\/viewtree\.ts$/, /^app\/perf\.ts$/];

// What a file of the device host may reach: IndexedDB, the decoders and the timing measure besides the algebra.
const DEVICE = [/^prodrome\//, /^algebra\//, /^app\/idb\.ts$/, /^app\/perf\.ts$/, /^wire\/decoder\.ts$/];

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

test("the painter and the host import nothing of the application, by path, however far an import leads", () => {
  const roots = [...filesOf("painter"), ...filesOf("host")];
  assert.ok(roots.length >= 9, "the framework's files were found");
  for (const [to, by] of reached(roots)) assert.ok(FRAMEWORK.some((ok) => ok.test(to)), `${by} reaches ${to}, which is the application's`);
});

const codeOf = (file: string): string =>
  readFileSync(join(SRC, file), "utf8").split("\n").filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join("\n");

test("no file of the framework names the application, an API path or a stored name", () => {
  for (const file of [...filesOf("painter"), ...filesOf("host")]) assert.ok(!/suzatary|\/api\/|rich"/i.test(codeOf(file)), `${file} names the application`);
});

test("the device host imports nothing of the application, by path, however far an import leads", () => {
  const roots = filesOf("prodrome");
  assert.ok(roots.length >= 7, "the device host's files were found");
  for (const [to, by] of reached(roots)) assert.ok(DEVICE.some((ok) => ok.test(to)), `${by} reaches ${to}, which is the application's`);
});

test("no file of the device host names the application, an API path or one of its stores", () => {
  for (const file of filesOf("prodrome"))
    assert.ok(!/suzatary|\/api\/|"(inbox|lines|topics|topic-aliases|asks|chain|blocks)"/i.test(codeOf(file)), `${file} names the application`);
});
