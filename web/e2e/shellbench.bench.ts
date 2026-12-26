/**
 * The shell's first draws and a keystroke, measured on the read-only fixture: a deep link to a todo and to a
 * conversation from a cold profile (everything the origin stores and the HTTP cache cleared), a warm load of the list,
 * the bar's first paint in each, and a keystroke's step on the list (`j` to the cursor's move). Each is the median of
 * `SUZATARY_SHELLBENCH_RUNS` (ten) at the page's CPU throttle `SUZATARY_SHELLBENCH_RATE` (1); the browser's cores are
 * `SUZATARY_E2E_BROWSER_CPU`'s. The numbers go to `$SUZATARY_SHELLBENCH` when it is set; no gate runs it:
 * `scripts/web-e2e.sh shellbench` does, by name.
 */

import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";

import { BASE, PHONE, suite } from "./harness";
import cast from "../test/cast";

const app = await suite("shellbench", PHONE);
const { todos } = cast.world;

const RATE = Number(process.env["SUZATARY_SHELLBENCH_RATE"] ?? "1");
const RUNS = Number(process.env["SUZATARY_SHELLBENCH_RUNS"] ?? "10");
const ORIGIN = new URL(BASE).origin;

// When each of these first held, on the document's clock: the bar's first tab, a todo's page, a conversation's turns
// read (its placeholder gone), the list's first row.
const q = (sel: string): string => `document.querySelector(${JSON.stringify(sel)}) !== null`;
const SEEN = {
  bar: q(".tabbar .tab"),
  todo: q("#view .todoview"),
  conversation: `${q("#view .transcriptcontent .turns")} && !${q("#view .transcriptcontent .placeholder")}`,
  list: q("#view .todo-next .prosopon-unfolds"),
} as const;
const MARKS = `(() => {
  const want = { ${Object.entries(SEEN).map(([k, c]) => `${k}: () => ${c}`).join(", ")} };
  window.__seen = {};
  new MutationObserver((_, o) => {
    for (const [k, holds] of Object.entries(want)) if (window.__seen[k] === undefined && holds()) window.__seen[k] = performance.now();
    if (Object.keys(window.__seen).length === Object.keys(want).length) o.disconnect();
  }).observe(document, { subtree: true, childList: true, attributes: true });
})()`;

type Load = { readonly drawn: number; readonly bar: number };

const load = async (url: string, page: keyof typeof SEEN, cold: boolean): Promise<Load> => {
  await app.page.navigate("about:blank");
  if (cold) await app.page.forget(ORIGIN);
  await app.page.navigate(url);
  await app.page.waitFor(`window.__seen.${page} !== undefined && window.__seen.bar !== undefined`, { timeout: 60000 });
  return app.page.evaluate<Load>(`({ drawn: window.__seen.${page}, bar: window.__seen.bar })`);
};

// The time from `key` pressed on the list until the cursor stood on another row.
const keystroke = async (key: string): Promise<number> => {
  await app.page.evaluate(`(() => {
    window.__key = null;
    window.addEventListener("keydown", () => void (window.__key = { down: performance.now(), moved: null }), { capture: true, once: true });
    document.addEventListener("focusin", () => void (window.__key !== null && (window.__key.moved = performance.now())), { once: true });
  })()`);
  await app.page.press(key);
  await app.page.waitFor(`window.__key !== null && window.__key.moved !== null`, { timeout: 30000 });
  return app.page.evaluate<number>(`window.__key.moved - window.__key.down`);
};

const median = (xs: readonly number[]): number => {
  const s = [...xs].sort((a, b) => a - b);
  return Math.round((s[Math.floor((s.length - 1) / 2)] ?? NaN) * 10) / 10;
};
const spread = (xs: readonly number[]): string => `${Math.round(Math.min(...xs))}–${Math.round(Math.max(...xs))}`;

app.scene("measured: the shell's first draws and a keystroke", async () => {
  await app.open(BASE);
  const unmark = await app.page.beforeEveryDocument(MARKS);
  await app.page.throttle(RATE);
  const rows: Record<string, unknown>[] = [];
  try {
    const cases = [
      ["a todo, deep link, cold", `${BASE}/#/todo/${encodeURIComponent(todos.urgent.id)}`, "todo", true],
      ["a conversation, deep link, cold", `${BASE}/#/secretary/default`, "conversation", true],
      ["the list, warm", `${BASE}/#/`, "list", false],
    ] as const;
    for (const [name, url, page, cold] of cases) {
      const loads: Load[] = [];
      for (let k = 0; k < RUNS; k++) loads.push(await load(url, page, cold));
      rows.push({ case: name, drawnMs: median(loads.map((l) => l.drawn)), drawnSpread: spread(loads.map((l) => l.drawn)), barMs: median(loads.map((l) => l.bar)) });
    }
    await load(`${BASE}/#/`, "list", false);
    // The cursor first stands on the list's first row, so each `j` and `k` after it moves it.
    await keystroke("j");
    const keys: number[] = [];
    for (let k = 0; k < RUNS; k++) keys.push(await keystroke(k % 2 === 0 ? "j" : "k"));
    rows.push({ case: "j and k on the list", stepMs: median(keys), stepSpread: spread(keys) });
  } finally {
    await app.page.throttle(1);
    await unmark();
  }
  const out = { rate: RATE, cpu: process.env["SUZATARY_E2E_BROWSER_CPU"] ?? "all", runs: RUNS, rows };
  console.log(JSON.stringify(out));
  const file = process.env["SUZATARY_SHELLBENCH"];
  if (file !== undefined && file !== "") writeFileSync(file, `${JSON.stringify(out, null, 2)}\n`);
  assert.ok(rows.length === 4);
});
