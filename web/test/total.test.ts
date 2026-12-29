// A reading is total over what a replica holds (Prodrome SPEC law 44): a print that does not parse at its store's
// schema is left out with what rests on it, every other reading answers as the box does, and the line says what was
// left out.

import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import type { InboxThread, Lines, Named } from "../src/stores/core"
import type { Left, SyncEvent } from "../src/wire/generated/core"
import { core } from "./core"
import { entriesOf, heldChain, inboxHeld } from "./held"
import { barsToldIn, conversationOf, holdIn, inboxOf, linesLeft, listingOf, objectsOf, searchOf, toldIn } from "../src/stores/core"
import excluded from "../src/stores/excluded"
import type { MemoryPayload } from "../src/wire/generated/wire"
import { keyed } from "./keyed"
import { named } from "./print"

type Shipped = { hash: string; text: string }
const box = JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as {
  at: string
  conversations: Shipped[]
  keys: Record<string, string>
  memory: MemoryPayload
}
const shipped = (xs: readonly Shipped[]): Named[] => xs.map(o => ({ hash: o.hash, literal: o.text }))

const proposed = box.conversations.find(o => o.text.includes("event=Proposed("))
if (proposed === undefined) throw new Error("replicas.json has no conversation that proposed a card")
const LOST = "of-an-older-schema"
const lost = (text: string): string => text.replace(/conversation='[^']*'/, `conversation='${LOST}'`)
// A line as an older schema printed it, and a line resting on it.
const unread = named(lost(proposed.text).replace(/deps=\([^)]*\)/, "deps=()").replace(/, object='[^']*'/, ""))
const resting = named(lost(proposed.text).replace(/deps=\([^)]*\)/, `deps=('${unread.hash}',)`))

// No chain held: every proposal's price reads as it would with nothing to refer into.
const none = new core.Chains()
const conversations = shipped(box.conversations)
const held = [...conversations, unread, resting]

// The Inbox and the lines as the worker reads them.
type Reading = { readonly p: InboxThread; readonly lines: Lines }
const answers = ({ p, lines }: Reading): unknown[] => [
  inboxOf(p, box.at, box.memory),
  listingOf(lines, p, []).list,
  ...listingOf(lines, p, []).list.conversations.map(c => conversationOf(lines, p, c.id, {}, box.memory)),
  searchOf(lines, "deed", true),
]
// The worker's join of what the stores left out, as its `Left` question tells it.
const leftOf = ({ lines }: Reading): Left => {
  const out = new core.LeftOut()
  try {
    return toldIn(out, "stores", excluded.told(linesLeft(lines))) ?? excluded.UNTOLD
  } finally {
    out.free()
  }
}
const reading = <A>(c: readonly Named[], ask: (s: Reading) => A): A => {
  const lines = new core.Lines()
  const p = inboxHeld(core)
  try {
    lines.hold(objectsOf(c), "[]")
    keyed(lines, box.keys)
    return ask({ p, lines })
  } finally {
    p.free()
    lines.free()
  }
}

test("law: an unparseable print and what rests on it change no reading of the rest", () => {
  assert.deepEqual(reading(held, answers), reading(conversations, answers))
  assert.deepEqual(reading(conversations, leftOf), excluded.UNTOLD)
})

test("law: what was left out is exactly the print, in the parse's words, with what rests on it", () => {
  const whole = reading(held, leftOf)
  const left = whole.details
  assert.deepEqual(left.map(x => [x.name, x.resting]), [[unread.hash, [resting.hash]]])
  assert.match(left[0]?.why ?? "", /^failed to parse: .*missing object$/)
  assert.deepEqual([whole.said, whole.notices], ["", []])
})

test("law: a chain held over an unreadable print reads what it can, and the set says what it left out", () => {
  const junk = named("Sealed(prev=None, event=Nonsense())")
  assert.deepEqual(entriesOf(core, [junk], null, [], "life", none).entries, [])
  const set = new core.Chains()
  try {
    const left = holdIn(set, "life", heldChain(core, "life", [junk], []).store)
    assert.deepEqual(left.objects.map(x => x.name), [junk.hash])
    assert.deepEqual(left.chains, [])
  } finally {
    set.free()
  }
})

test("the page reads the lines the core's bars print, a store's sync said in kilobytes below a tenth of a megabyte", () => {
  const bars = new core.Bars()
  try {
    const inbox = (event: SyncEvent) => barsToldIn(bars, { of: "Store", name: "inbox", event })
    assert.equal(inbox({ type: "Pulled" }), null)
    assert.deepEqual(inbox({ type: "Piece", size: 40_000, weight: 2_000 }), [{ type: "Syncing", of: "the inbox", said: "Syncing the inbox · 2 of 40 KB", done: 2_000, needed: 40_000 }])
    assert.deepEqual(inbox({ type: "Pulled" }), [])
  } finally {
    bars.free()
  }
})
