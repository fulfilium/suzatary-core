/**
 * An object's name is the sha256 of its print, so content that is admitted by name is checked with the same hash: the
 * two literals below are made up in the exact bytes `events/objects/` holds, with the filenames they would be stored under.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { sha256Hex } from "../src/prodrome/hash";

const GENESIS_HASH = "5f24da3fa50a9dbe144a4aadce04f8833e49292f95f78f35ceef89486596a9cb";
const GENESIS_LITERAL =
  "Sealed(prev='', event=Created(todo='harrowsigneddeed', at=datetime(2025, 10, 2, 0, 0, 0), actor='backfill', text='', note='backfilled from daily/2025-10-02.typ@abb11c0b0e'))";

const SECOND_HASH = "619b8e5207059a60707e9b36bd502356d25fe5c985acae6686a8e61b22fd39d5";
const SECOND_LITERAL =
  "Sealed(prev='5f24da3fa50a9dbe144a4aadce04f8833e49292f95f78f35ceef89486596a9cb', event=Created(todo='x7k2q9wf', at=datetime(2026, 6, 20, 0, 0, 0), actor='backfill', text='', note='backfilled from daily/2026-06-20.typ@00c07fbeda'))";

test("a literal hashes to the name the store filed it under", async () => {
  assert.equal(await sha256Hex(GENESIS_LITERAL), GENESIS_HASH);
  assert.equal(await sha256Hex(SECOND_LITERAL), SECOND_HASH);
});

test("bytes and the text they spell hash to one name", async () => {
  assert.equal(await sha256Hex(new TextEncoder().encode(GENESIS_LITERAL).buffer), GENESIS_HASH);
});

test("sha256 is over UTF-8 bytes with no trailing newline", async () => {
  assert.notEqual(await sha256Hex(GENESIS_LITERAL + "\n"), GENESIS_HASH);
  assert.equal(await sha256Hex(""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
});
