/**
 * The cached fold is SLIM (the two fields that make a fold megabytes never reach `localStorage`, whose quota exception
 * is swallowed) and PARSED: an older build's, half-written or hand-edited cache is `null` and costs one fetch.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import type { Authored, Entry } from "../src/wire/generated/wire";
import { MAX_CHARS, UNPRICED as pricing, fits, keptAt, parseFold, printFold, slim } from "../src/app/cache";
import cast from "./cast";

const body = `reply to ${cast.world.counsel.name}`;

function authored(over: Partial<Authored> = {}): Authored {
  return {
    rich: {
      body: { kind: "drawn", name: "k-body", html: "<p>body</p>" },
      detail: { kind: "drawn", name: "k-detail", html: "<p>a screen and a half</p>" },
      rationale: { kind: "source" },
      waiting_on: { kind: "source" },
    },
    block: { kind: "todo", name: "task" },
    created: "2026-08-01",
    body,
    text: body,
    detail: "several paragraphs of detail",
    waiting_on: "",
    rationale: ["because"],
    spec: null,
    actor: "ada",
    at: "2026-08-01T09:00:00",
    source: null,
    subtodos: [],
    ...over,
  };
}

function entry(over: Partial<Entry> = {}): Entry {
  return {
    todo: "harrowreply",
    loop: null,
    unlinked: "",
    state: "open",
    states: ["open"],
    at: "",
    claimed: "",
    unconfirmed: false,
    moves: [],
    recurring: false,
    noted: [],
    value: 0.42,
    conflicts: {},
    authored: authored(),
    candidates: [],
    stream: ["hash1", "hash2"],
    ...over,
  };
}

test("slimming drops what the first list has no use for", () => {
  const small = slim(entry());
  assert.deepEqual(small.stream, []);
  assert.equal(small.authored?.detail, "");
  assert.deepEqual(small.authored?.rich.detail, { kind: "source" });
  assert.equal(small.authored?.body, body);
  assert.deepEqual(small.authored?.rich.body, { kind: "awaited", name: "k-body" });
  assert.deepEqual(small.authored?.rationale, []);
  assert.equal(small.value, 0.42);
  assert.equal(small.todo, "harrowreply");
});

test("an unconfirmed todo keeps the reason it is to be confirmed by", () => {
  const asked = entry({ unconfirmed: true });
  assert.deepEqual(slim(asked).authored?.rationale, asked.authored?.rationale);
});

test("a fold keeps the open todos and those closed lately", () => {
  const closed = (todo: string, at: string) => entry({ todo, state: "completed", at });
  const printed = printFold({ at: "2026-09-04T11:00:00", fetchedAt: 1, entries: [entry(), closed("lately", "2026-09-03T12:00:00"), closed("long", "2026-09-01T11:00:00")], pricing });
  assert.deepEqual(parseFold(printed)?.entries.map((e) => e.todo), ["harrowreply", "lately"]);
});

test("slimming a todo with no Authored record is not a crash", () => {
  assert.equal(slim(entry({ authored: null })).authored, null);
});

test("a fold round-trips, slimmed", () => {
  const printed = printFold({ at: "2026-09-04T11:00:00", fetchedAt: 1234, entries: [entry()], pricing });
  const back = parseFold(printed);
  assert.notEqual(back, null);
  assert.equal(back?.at, "2026-09-04T11:00:00");
  assert.equal(back?.fetchedAt, 1234);
  assert.equal(keptAt(printed), 1234);
  assert.equal(back?.entries[0]?.authored?.detail, "");
  assert.deepEqual(back?.entries[0]?.stream, []);
});

test("the copy holds the prices of the rows it keeps, and no others", () => {
  const priced = (todo: string) => ({ todo, price: { type: "Open", price: 0.5 } as const, moves: [] });
  const printed = printFold({ at: "t", fetchedAt: 0, entries: [entry()], pricing: { prices: [priced("harrowreply"), priced("gone")], works: { harrowreply: [], gone: [] } } });
  const back = parseFold(printed)?.pricing;
  assert.deepEqual(back?.prices.map((p) => p.todo), ["harrowreply"]);
  assert.deepEqual(Object.keys(back?.works ?? {}), ["harrowreply"]);
});

test("the detail never reaches the stored string at all", () => {
  const printed = printFold({ at: "t", fetchedAt: 0, entries: [entry()], pricing });
  assert.equal(printed.includes("several paragraphs of detail"), false);
  assert.equal(printed.includes("a screen and a half"), false);
  assert.equal(printed.includes("hash1"), false);
});

test("anything else in localStorage is nothing, not a broken page", () => {
  for (const stored of [null, undefined, "", "{", "[]", "3", '"a fold"', "{}", '{"at":"t"}']) {
    assert.equal(parseFold(stored), null, String(stored));
  }
});

test("a cache whose entries are the wrong shape is refused whole", () => {
  // An older build's Entry is not this build's, and half a fold is worse than none.
  assert.equal(parseFold('{"at":"t","tip":"","fetchedAt":1,"entries":[{"todo":"a"}]}'), null);
  // A copy kept without its prices.
  assert.equal(parseFold('{"at":"t","fetchedAt":1,"entries":[]}'), null);
});

test("a fold too big for the box is not kept", () => {
  assert.equal(fits("x".repeat(MAX_CHARS)), true);
  assert.equal(fits("x".repeat(MAX_CHARS + 1)), false);
});
