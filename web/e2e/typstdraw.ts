// The Typst list's own draw, run on a host of its own in a page of the box: what `typstview.test.ts` checks a redraw
// computes, and what `typstmeasure.bench.ts` times.

import { execFileSync } from "node:child_process";

import type { Page } from "./cdp";
import { TYPST_MODULE } from "./harness";
import type { TypstOpened, TypstState, TypstText } from "../src/wire/generated/pages";

export type Detail = Readonly<Record<string, number>>;
export const entries = (name: string): string => `performance.getEntriesByName(${JSON.stringify(name)}).map((e) => ({ duration: e.duration, end: e.startTime + e.duration, detail: e.detail }))`;

// `typstbench.ts` bundled for the browser, evaluated rather than imported from a `blob:`, which the page's policy
// refuses; its modules are named as the dev build's.
const BENCH = execFileSync(
  "esbuild",
  ["web/e2e/typstbench.ts", "--bundle", "--format=iife", "--global-name=typstbench", "--target=es2022", "--define:__DEV__=false", "--external:./typeset.js", "--external:./prodrome.js", "--log-level=error"],
  { encoding: "utf8" },
).replaceAll(`"./typeset.js"`, `"./b/dev/typeset.js"`).replaceAll(`"./prodrome.js"`, `"./b/dev/prodrome.js"`);

// Installs the bench and a drawer over the kit the page serves, at `window.__bench` (a fresh one each call).
export const bench = `(async () => {
  window.typstbench ??= (() => { ${BENCH}; return typstbench; })();
  if (window.__glue === undefined) {
    const g = await import(new URL("./b/dev/typeset.js", location.href).href);
    await g.default({ module_or_path: new URL("./b/dev/${TYPST_MODULE}", location.href).href });
    const c = await import(new URL("./b/dev/prodrome.js", location.href).href);
    await c.default({ module_or_path: new URL("./b/dev/prodrome_bg.wasm", location.href).href });
    const v = await import(new URL("./b/dev/views.js", location.href).href);
    await v.default({ module_or_path: new URL("./b/dev/views_bg.wasm", location.href).href });
    const read = (f) => fetch(new URL("./b/dev/typst/" + f, location.href).href).then((r) => r.text());
    const [kit, list, packages] = await Promise.all(["kit.typ", "list.typ", "packages.json"].map(read));
    window.__glue = { g, c, v, files: { ...JSON.parse(packages), "/kit.typ": kit, "/list.typ": list } };
  }
  window.__bench?.done();
  window.__bench = window.typstbench.drawer(window.__glue.g, window.__glue.c, window.__glue.v, window.__glue.files, "/list.typ");
  return true;
})()`;

export type Computed = { type: string; key: string | null; depth: number };
export type Redraw = { ms: number; tree: number; fold: number; place: number; compiled: number; computed: Computed[]; placed: { kept: number; refilled: number; made: number; moved: number } };
export const redraw = (s: TypstState): string => `window.__bench.draw(${JSON.stringify(s)})`;

// The fixture's rows, `n` of them under distinct references, titles and values, as long a list as the owner's or longer.
const prose = (text: string): TypstText => ({ type: "Prose", text });
export const sized = (small: TypstState, n: number, salt: string): TypstState => ({
  ...small,
  rows: Array.from({ length: n }, (_, i) => {
    const r = small.rows[i % small.rows.length] ?? small.rows[0];
    if (r === undefined) throw new Error("the fixture has no rows");
    const title: TypstText = r.title.type === "Prose" ? prose(`${r.title.text} ${salt}${i}`) : { type: "Markup", source: `${r.title.source} ${salt}${i}` };
    return { ...r, ref: `todo:life/row${i}`, title, value: ((i * 37) % 100) / 100 };
  }),
});
export const retitled = (s: TypstState, at: number, title: string): TypstState => ({ ...s, rows: s.rows.map((r, i) => (i === at ? { ...r, title: prose(title) } : r)) });
export const opened = (s: TypstState, at: number): TypstState => {
  const row = s.rows[at];
  const open: TypstOpened = row === undefined ? s.open : { type: "Todo", row, created: "2026-10-01", detail: prose("what the todo says, in full"), why: [] };
  return { ...s, open };
};

/** The Typst list's state as the page's program handed it, the first with rows (`parts.ts`'s `typst:first-view`), once the
 * page has loaded its typesetter: `bench` starts the same module, and two starts at once swap its memory under the first. */
export async function fixtureState(page: Page, base: string): Promise<TypstState> {
  await page.navigate(`${base}/#/typst`);
  await page.waitFor(`performance.getEntriesByName("typst:first-view").length > 0 && performance.getEntriesByName("typst:load").length > 0`, { timeout: 30000 });
  return page.evaluate<TypstState>(`performance.getEntriesByName("typst:first-view")[0].detail.state`);
}
