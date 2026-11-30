/**
 * THE VECTORS THE RUST WRITES, AND WHAT THE PURE MODULES SAY BACK
 * (`docs/WEB-SPEC.md` §4).
 *
 * `app/server/tests/web_vectors.rs` builds a `FoldPayload`, a `ChainPayload` and
 * a `ConversationPayload` over the six-todo fixture chain at a fixed instant,
 * and beside each one writes the ANSWER the Rust gives to the question this
 * file asks — never regenerated here, only READ: a disagreement with a
 * vector is a finding, not staleness. Every payload is passed through its runtime guard first
 * (`isFoldPayload` etc.) exactly as a page would, and then folded with the
 * PURE module a page actually uses — `todos.ts` for the fold. The chain vector is
 * asked of the core in `wasm.test.ts`, and the conversation vector of its rounds
 * in `suzatary_topics::secretary::rounds`.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import d from "../src/wire/decoder";
import wire from "../src/wire/generated/payload";
import { DEFAULT_FILTER, listing, total } from "../src/todo/todos";

function vector<T>(file: string, decoder: d.Decoder<T>): T {
  const decoded = decoder(JSON.parse(readFileSync(`app/api/tests/web/${file}`, "utf8")));
  if (decoded.type !== "Val") throw new Error(`${file} does not decode: ${decoded.type === "Error" ? decoded.e : ""}`);
  return decoded.v;
}

function answer<T>(file: string): T {
  return JSON.parse(readFileSync(`app/api/tests/web/${file}`, "utf8")) as T;
}

// --- the fold: the open list's own order -------------------------------------

interface FoldAnswer {
  readonly open_ascending: readonly string[];
  readonly count: number;
}

test("the fold: the open list's ascending order and count match the Rust's", () => {
  const payload = vector("fold.json", wire.FoldPayload);
  const wants = answer<FoldAnswer>("fold.answer.json");

  const list = listing(payload.entries, DEFAULT_FILTER, payload.at);
  assert.deepEqual(
    list.priced.map((entry) => entry.todo),
    wants.open_ascending,
    "todos.ts's byUrgency order",
  );
  assert.equal(total(list), wants.count, "every open todo in the fixture is priced, so nothing is unpriced");
});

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
