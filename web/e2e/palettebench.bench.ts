/**
 * Measures the command palette over the big fixture (600 todos, 100 conversations, so about 700 rows): its first open from a
 * cold profile, as the time from the chord to the first row in the page, and the step of each keystroke of a typed phrase,
 * as the time the input event's handlers take (the painter's step is inside the event, never after it). A throttle of
 * `SUZATARY_LINES_RATE` slows the page's thread, and `SUZATARY_E2E_BROWSER_CPU` caps the whole browser; the median of
 * `SUZATARY_PALETTEBENCH_RUNS` runs (ten by default) goes to `$SUZATARY_PALETTEBENCH`. No gate runs it:
 * `scripts/web-e2e.sh palettebench` does, by name, and it reads the same classes from the palette before and after the
 * palette became a program, so one file measures both builds.
 *
 * To alternate two builds run by two `web-e2e.sh`: `SUZATARY_PALETTEBENCH_TURN=<file>:<mine>:<other>` makes each run wait
 * until the file says `<mine>`, and then say `<other>` once it is done; the file starts with the first run's name.
 */

import assert from "node:assert/strict";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";

import { suite } from "./harness";

const BIG = process.env["E2E_BASE_LINES"];
if (BIG === undefined || BIG === "") throw new Error("E2E_BASE_LINES is unset — run scripts/web-e2e.sh");

const app = await suite("palettebench", [1280, 800], "Reads");

const RATE = Number(process.env["SUZATARY_LINES_RATE"] ?? "1");
const RUNS = Number(process.env["SUZATARY_PALETTEBENCH_RUNS"] ?? "10");
// Typed a key at a time; the big fixture's todos are "Le dossier n° N, à rendre".
const PHRASE = "dossier121";
// Quiet after the list drew, so the open is not measured against the first sync.
const QUIET_MS = Number(process.env["SUZATARY_PALETTEBENCH_QUIET_MS"] ?? "2500");

// `<file>:<mine>:<other>`, or nothing: a run of this build takes its turn, so two builds are measured in turn.
const [turnFile, mine, other] = (process.env["SUZATARY_PALETTEBENCH_TURN"] ?? "").split(":");
const takeTurn = async (): Promise<void> => {
  if (turnFile === undefined || turnFile === "") return;
  while (readFileSync(turnFile, "utf8").trim() !== mine) await new Promise((done) => setTimeout(done, 500));
};
const giveTurn = (): void => {
  if (turnFile !== undefined && turnFile !== "" && other !== undefined) writeFileSync(turnFile, other);
};

const median = (xs: readonly number[]): number => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length === 0 ? NaN : (s[Math.floor((s.length - 1) / 2)] ?? NaN);
};
const round = (x: number): number => Math.round(x * 100) / 100;

type Run = { readonly open: number; readonly again: number; readonly rows: number; readonly steps: readonly number[] };

// The time from the chord to the first row in the page.
const opening = async (): Promise<number> => {
  await app.page.evaluate(
    `(() => { window.__open = new Promise((done) => {
      let start = 0;
      addEventListener("keydown", (e) => { if (e.key.toLowerCase() === "k" && e.ctrlKey) start = performance.now(); }, { capture: true, once: true });
      const watch = new MutationObserver(() => {
        if (start !== 0 && document.querySelector(".palrow") !== null) { watch.disconnect(); done(performance.now() - start); }
      });
      watch.observe(document.body, { subtree: true, childList: true });
    }); })()`,
  );
  await app.page.press("k", { ctrl: true });
  return app.page.evaluate<number>(`window.__open`);
};

const once = async (): Promise<Run> => {
  await app.page.navigate("about:blank");
  await app.page.forget(new URL(BIG).origin);
  await app.page.cold(true);
  await app.page.navigate(`${BIG}/#/`);
  await app.page.waitFor(`document.querySelectorAll("#view .card, #view .prosopon-unfolds").length > 20`, { timeout: 120000 });
  await new Promise((done) => setTimeout(done, QUIET_MS));
  const open = await opening();
  await app.page.waitFor(`document.querySelector(".palettefield") !== null`);
  await app.page.evaluate(
    `(() => {
      window.__steps = [];
      let t0 = 0;
      document.addEventListener("input", () => { t0 = performance.now(); }, { capture: true });
      window.addEventListener("input", () => { window.__steps.push(performance.now() - t0); });
    })()`,
  );
  for (const key of PHRASE) await app.page.press(key);
  const steps = await app.page.evaluate<number[]>(`window.__steps`);
  const rows = await app.page.evaluate<number>(`document.querySelectorAll(".palrow").length`);
  await app.page.press("Escape");
  await app.page.waitFor(`document.querySelector(".palrow") === null`);
  const again = await opening();
  await app.page.press("Escape");
  return { open, again, rows, steps };
};

app.scene("measured: the palette's first open and a keystroke's step on the big store", async () => {
  await app.page.throttle(RATE);
  const runs: Run[] = [];
  try {
    for (let k = 0; k < RUNS; k++) {
      await takeTurn();
      try {
        runs.push(await once());
      } finally {
        giveTurn();
      }
    }
  } finally {
    await app.page.cold(false);
    await app.page.throttle(1);
  }
  assert.ok(runs.every((r) => r.steps.length === PHRASE.length), `every keystroke made a step: ${JSON.stringify(runs.map((r) => [r.open, r.rows, r.steps.length]))}`);
  const perKey = PHRASE.split("").map((_, i) => median(runs.map((r) => r.steps[i] ?? NaN)));
  const all = runs.flatMap((r) => r.steps);
  const row = {
    rate: RATE,
    cpu: process.env["SUZATARY_E2E_BROWSER_CPU"] ?? "all",
    runs: RUNS,
    rowsShown: median(runs.map((r) => r.rows)),
    openMs: round(median(runs.map((r) => r.open))),
    openAgainMs: round(median(runs.map((r) => r.again))),
    stepMedianMs: round(median(all)),
    stepWorstMedianMs: round(Math.max(...perKey)),
    stepSlowestMs: round(Math.max(...all)),
    stepsMs: perKey.map(round),
  };
  console.log(JSON.stringify(row));
  const out = process.env["SUZATARY_PALETTEBENCH"];
  if (out !== undefined && out !== "") appendFileSync(out, `${JSON.stringify(row)}\n`);
});
