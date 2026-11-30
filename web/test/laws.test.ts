import { test } from "node:test";
import assert from "node:assert/strict";

import { reconcile } from "../src/algebra/reconcile";
import { forAll, keys, reshuffled } from "./gen";

/** Apply a plan to a key list the way `dom` would: removals, then inserts and moves before their anchor. */
function apply(oldKeys: readonly string[], plan: readonly ReturnType<typeof reconcile>[number][]): string[] {
  const out = [...oldKeys];
  for (const op of plan) {
    if (op.op === "remove") {
      out.splice(out.indexOf(op.key), 1);
      continue;
    }
    if (op.op === "move") out.splice(out.indexOf(op.key), 1);
    const at = op.before === null ? out.length : out.indexOf(op.before);
    out.splice(at, 0, op.key);
  }
  return out;
}

test("law: reconciling a list with itself is no work at all", () => {
  forAll(300, (r) => {
    const same = keys(r);
    assert.deepEqual(reconcile(same, same), []);
  });
});

test("law: applying the plan yields exactly the new order, from any old order", () => {
  forAll(500, (r) => {
    const before = keys(r);
    const after = reshuffled(r, before);
    assert.deepEqual(apply(before, reconcile(before, after)), after, `${before} -> ${after}`);
  });
});

test("law: a plan never names a key twice, and never moves what it inserts", () => {
  forAll(300, (r) => {
    const before = keys(r);
    const after = reshuffled(r, before);
    const plan = reconcile(before, after);
    const named = plan.map((op) => `${op.op === "remove" ? "-" : "+"}${op.key}`);
    assert.equal(new Set(named).size, named.length, `${plan.map((op) => op.op + ":" + op.key)}`);
    for (const op of plan) {
      if (op.op === "insert") assert.equal(before.includes(op.key), false);
      if (op.op === "move" || op.op === "remove") assert.equal(before.includes(op.key), true);
    }
  });
});
