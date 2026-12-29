/**
 * THE CHROME'S ONE EDGE: the window's chrome asks the window, at one width,
 * `measure.wide`. The tiles ask the room they stand in (`main`, the window less the gutters and the open panel) whether it
 * holds a list, a divider and a column, and `web/e2e/tiles.test.ts` holds that no tile stands under a bar in either
 * chrome.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import tokens from "../src/view/tokens";

const css = readFileSync("web/static/style.css", "utf8");
const m = tokens.measure;

/** The strip's line has two widths of its own, until the library's bar takes its columns from its app: where the
 *  library's own two lines end, and where the tabs leave room for the way back's word. */
const OF_THE_STRIP = ["min 20rem", "max 66.25rem"];

test("every width rule of the window's chrome is at the edge", () => {
  const queries = [...css.matchAll(/@media([^{]*)\{/g)].map(([, query]) => query ?? "");
  const rules = queries.flatMap((query) => [
    ...[...query.matchAll(/\((min|max)-width:\s*([\d.]+)(rem|px)\)/g)].map(([, side, n, unit]) => `${side} ${n}${unit}`),
    ...[...query.matchAll(/\(width\s*([<>])=?\s*([\d.]+)(rem|px)\)/g)].map(([, sign, n, unit]) => `${sign === "<" ? "max" : "min"} ${n}${unit}`),
  ]);
  const edge = m.wide / 16;
  assert.ok(rules.includes(`min ${edge}rem`));
  assert.deepEqual(
    [...new Set(rules.filter((r) => r !== `min ${edge}rem` && r !== `max ${edge - 0.01}rem`))],
    OF_THE_STRIP,
    "a width rule not at the edge is a second breakpoint",
  );
});

test("the body's gutters are the token's", () => {
  assert.match(css, /\nbody \{[^}]*\n  padding: 0 var\(--gutter\) /);
});
