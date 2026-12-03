/**
 * The vectors the Rust writes (`app/server/tests/web_vectors.rs`), read here and never regenerated:
 * a disagreement with one is a finding. The chain vector is asked of the core in `wasm.test.ts`, the
 * fold vector in `app/pages/src/typstlist.rs`'s tests, the conversation vector in
 * `suzatary_topics::secretary::rounds`.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import d from "../src/wire/decoder";
import wire from "../src/wire/generated/payload";

function vector<T>(file: string, decoder: d.Decoder<T>): T {
  const decoded = decoder(JSON.parse(readFileSync(`app/api/tests/web/${file}`, "utf8")));
  if (decoded.type !== "Val") throw new Error(`${file} does not decode: ${decoded.type === "Error" ? decoded.e : ""}`);
  return decoded.v;
}

function answer<T>(file: string): T {
  return JSON.parse(readFileSync(`app/api/tests/web/${file}`, "utf8")) as T;
}

// --- the proposals: a card at every stage (whether it is open is the Rust card's, `app/pages/tests/vectors.rs`) --

test("law: every open proposal's card offers an answer, runs its own act or asks for his check, and no closed one does", () => {
  const rows = vector("proposals.json", d.arr(wire.ProposalRow));
  const wants = answer<{ readonly open: boolean }[]>("proposals.answer.json");
  assert.equal(rows.length, wants.length);
  assert.ok(rows.some((row) => row.state === "unknown") && rows.some((row) => row.state === "checked"));
  rows.forEach((row) => {
    assert.equal(
      row.card.answers.length > 0,
      row.state === "standing" || row.state === "failed",
      `${row.state}: a yes only where one is safe`,
    );
    if (row.state === "failed") assert.equal(row.card.answers[0]?.label, "Try again");
  });
});
