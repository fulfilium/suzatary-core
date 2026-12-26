// The todo page's thirty days, sampled by the built core from the fixture chain.

import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import { lifecycleEvent, objectsOf, thirtyOf } from "../src/stores/core"
import { appended, core } from "./core"
import { foldObjects, linked, linker, linkerOf, within } from "./evaluate"
import type { Days, Thirty } from "../src/wire/generated/pages"
import time from "../src/app/time"
import cast from "./cast"
import { heldChain, holdAll } from "./held"

const chain = JSON.parse(readFileSync("app/api/tests/web/chain.json", "utf8")) as {
  links: { hash: string; literal: string }[]
  untrusted: string[]
}
const urgent = cast.world.todos.urgent.id
// No chain held: a reference into one reads ∅.
const none = new core.Chains()
// A sample of `links`, read once by the core and freed after it.
const sample = (links: readonly { hash: string; literal: string }[], untrusted: readonly string[], id: string, ms: number): Thirty => {
  const t = core.Todos.fromKeeper(objectsOf(links))
  // The set holds the todo's own chain alone, so only what it says draws.
  const alone = holdAll(new core.Chains(), [heldChain(core, "life", links, untrusted)])
  try {
    return (JSON.parse(new TextDecoder().decode(thirtyOf(t, alone, untrusted, "life", id, time.moment(ms)).bytes)) as Days).own
  } finally {
    alone.free()
    t.free()
  }
}
const SECOND = Date.parse("2026-09-02T12:00:00Z")

const nowOf = (t: Thirty): { readonly t: number; readonly v: number } | null =>
  t.type === "Drawn" ? t.drawn.now : null
const nowValue = (t: Thirty): number | null => nowOf(t)?.v ?? null

// The box authors with microseconds and the page samples a moment later in the same second: what it wrote is believed.
test("an event dated earlier in the sampling second is part of the thirty days", () => {
  const replica = core.Todos.fromKeeper(objectsOf(chain.links))
  const done = appended(replica, lifecycleEvent(core, "Completed", urgent, "2026-09-02T12:00:00.300", cast.world.owner.actor))
  replica.free()
  const objects = [...chain.links, ...done]
  const before = nowValue(sample(chain.links, chain.untrusted, urgent, SECOND + 600))
  assert.ok(before !== null && before < 1, `open, it is worth ${String(before)}`)
  assert.equal(nowValue(sample(objects, chain.untrusted, urgent, SECOND + 600)), 1)
})

test("the curve's first sample from now on is the sampling moment itself", () => {
  const t = sample(chain.links, chain.untrusted, urgent, SECOND + 600)
  assert.equal(nowOf(t)?.t, (SECOND + 600) / 1000)
})

test("a todo no held object names is unheld, not an error", () => {
  assert.equal(sample(chain.links, chain.untrusted, "nosuchtodo", SECOND).type, "Unheld")
  assert.equal(sample([], chain.untrusted, urgent, SECOND).type, "Unheld")
})

test("a todo held with no spec and no checklist has nothing to draw", () => {
  const created = chain.links.filter(l => l.literal.includes(`event=Created(todo='${urgent}'`))
  assert.equal(created.length, 1)
  // A replica is a down-set: the change, and the genesis it rests on.
  const genesis = chain.links.filter(l => l.literal.startsWith("Genesis("))
  assert.equal(sample([...genesis, ...created], chain.untrusted, urgent, SECOND).type, "Nothing")
})

// A reference into a chain the set holds reads that chain's row; one into a chain it does not hold reads ∅.
test("a reference into another chain is linked through the set the rows are priced through", () => {
  const f = foldObjects(core, chain.links, "2026-09-02T12:00:00", chain.untrusted)
  const home = linked(core, linker(within(core, f.functions)), f.env, f.at)({ kind: "ref", todo: urgent })
  assert.ok(home !== null, "the todo prices in its own chain")
  const held = holdAll(new core.Chains(), [heldChain(core, "life", chain.links, chain.untrusted)])
  try {
    const across = { kind: "refIn", store: "life", entity: urgent } as const
    const [through, nothing] = [linkerOf(held, {}, f.at), linkerOf(none, {}, f.at)]
    try {
      assert.equal(linked(core, linker(t => through.link(t)), f.env, f.at)(across), home)
      assert.equal(linked(core, linker(t => nothing.link(t)), f.env, f.at)(across), null)
    } finally {
      through.free()
      nothing.free()
    }
  } finally {
    held.free()
  }
})
