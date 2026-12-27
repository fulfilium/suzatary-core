// A tab's act is the core's `append`: a `Change` over its todo's heads in the tab's own fold, and two tabs writing apart converge by adoption in either order.

import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import type { Named, Todos } from "../src/stores/core"
import { objectsOf } from "../src/stores/core"
import type { Lifecycle, TodoWrite } from "../src/wire/generated/pages"
import type { Spelled } from "../src/wire/generated/wire"
import cast from "./cast"
import { appended, core, spelled, verified } from "./core"
import { entriesOf } from "./held"
import { forAll, type Rng } from "./gen"
import { sha256 } from "./print"

const chain = JSON.parse(readFileSync("app/api/tests/web/chain.json", "utf8")) as {
  links: Named[]
  untrusted: string[]
}
const base: Named[] = chain.links.map(l => ({ hash: l.hash, literal: l.literal }))
const actor = cast.world.owner.actor
const ids = [cast.world.todos.urgent.id, cast.world.todos.flat.id, cast.world.todos.checklist.id, cast.world.todos.high.id]
const AT = "2026-09-30T00:00:00"


/** What `ask` reads of a replica that holds `held`. */
const over = <T>(held: readonly Named[], ask: (t: Todos) => T): T => {
  const t = core.Todos.fromKeeper(objectsOf(held))
  try {
    return ask(t)
  } finally {
    t.free()
  }
}

/** A replica's acts, each sealed by the one core instance that read it: the objects cross once per act. */
const writing = <T>(held: readonly Named[], write: (append: (event: string) => readonly Named[]) => T): T => over(held, t => write(event => appended(t, event)))

/** An event that says where `todo` stands, which no other object decides. */
const stands = (kind: Lifecycle, todo: string, at: string): string => over(base, t => spelled(t, { type: "Lifecycle", todo, kind, note: "" }, at, actor).event)

const listed = (held: readonly Named[]): string => JSON.stringify(entriesOf(core, held, AT, chain.untrusted, "life", new core.Chains()))

const tips = (held: readonly Named[]): string[] => [...verified(held).tips].sort()

const act = (r: Rng, day: number): string =>
  stands(r.pick(["Completed", "Cancelled", "Reopened"] as const), r.pick(ids), `2026-09-${String(day).padStart(2, "0")}T${String(r.int(24)).padStart(2, "0")}:00:00`)

const union = (...sets: (readonly Named[])[]): Named[] => {
  const seen = new Set<string>()
  return sets.flat().filter(o => !seen.has(o.hash) && (seen.add(o.hash), true))
}

test("an act is a Change over its todo's heads in this replica, named by the sha256 of its print", () => {
  const todo = cast.world.todos.urgent.id
  const event = stands("Completed", todo, "2026-09-10T12:00:00")
  const [object, ...more] = writing(base, append => append(event))
  assert.ok(object !== undefined && more.length === 0, "one new object")
  assert.equal(object.hash, sha256(object.literal), "the name is what the box rehashes")
  const found = /^Change\(genesis='([0-9a-f]{64})', deps=\(([^)]*)\), event=(.*)\)$/.exec(object.literal)
  assert.ok(found !== null, object.literal)
  assert.equal(found[3], event)
  const writes = base.filter(o => o.literal.includes(`todo='${todo}'`)).map(o => o.hash)
  const deps = [...(found[2] ?? "").matchAll(/[0-9a-f]{64}/g)].map(m => m[0])
  assert.ok(deps.length > 0 && deps.every(dep => writes.includes(dep)), "it rests on writes to its own todo, never on the box's head")
  const verdict = verified([...base, object])
  assert.deepEqual(verdict.found, { type: "Reached" })
})

test("the core spells an undo, a redo and a refused confirmation from what the replica holds of the todo", () => {
  const todo = cast.world.todos.urgent.id
  const done = writing(base, append => append(stands("Completed", todo, "2026-09-10T12:00:00")))
  const revised = (held: readonly Named[], how: Extract<TodoWrite, { type: "Revise" }>["how"], at: string): string =>
    over(held, t => spelled(t, { type: "Revise", todo, how }, at, actor).event)
  const undone = revised([...base, ...done], { type: "Undo" }, "2026-09-10T13:00:00")
  assert.match(undone, /Reopened/, "the inverse of the last event, a completion")
  const held = [...base, ...done, ...writing([...base, ...done], append => append(undone))]
  assert.match(revised(held, { type: "Redo" }, "2026-09-10T14:00:00"), /Completed/, "the undone event, again")
  assert.throws(() => revised(held, { type: "Confirm", note: "" }, "2026-09-10T15:00:00"), /is confirmed already/)
})

test("the core spells a new todo, a subtodo and a change from what the replica holds, and refuses what the parser refuses", () => {
  const at = "2026-09-30T12:00:00"
  const add = (held: readonly Named[], more: object): Spelled =>
    over(held, t => spelled(t, { type: "Add", todo: { body: "Pay the rent", category: "", rationale: "", ...more } as never }, at, actor))
  const first = add(base, {})
  assert.equal(first.todo, "paytherent", "the id is the body's letters")
  assert.deepEqual(first.follows, [])
  const held = [...base, ...writing(base, append => append(first.event))]
  assert.notEqual(add(held, {}).todo, first.todo, "an id the replica holds is not spelled again")
  assert.equal(add(held, { parent: ids[0] }).follows.length, 1, "a subtodo comes with its parent's revision")
  const changed = over(base, t => spelled(t, { type: "Update", update: { todo: ids[0], body: "A new action line" } as never }, at, actor))
  assert.equal(changed.todo, ids[0])
  assert.match(changed.event, /A new action line/)
  assert.throws(() => add(base, { body: "Water #[" }), /body is typst markup/)
})

test("a twin of a held event writes nothing and answers the held name", () => {
  const event = stands("Cancelled", cast.world.todos.flat.id, "2026-09-11T08:00:00")
  const [first] = writing(base, append => append(event))
  assert.ok(first !== undefined)
  const again = writing([...base, first], append => append(event))
  assert.deepEqual(again, [], "the box already lacks nothing of it")
})

test("several heads are no reason to refuse: a replica that wrote to two todos apart writes a third", () => {
  const events = ids.map((todo, n) => stands("Completed", todo, `2026-09-1${n}T09:00:00`))
  const written = writing(base, append => events.flatMap(append))
  const held = [...base, ...written]
  assert.ok(tips(held).length > 1, "the acts rest on different todos' heads")
  assert.equal(verified(held).found.type, "Reached")
})

test("two tabs writing apart converge by adoption in either order", () => {
  forAll(12, r => {
    const left = writing(base, append => r.array(1 + r.int(4), () => append(act(r, 10 + r.int(9)))).flat())
    const right = writing(base, append => r.array(1 + r.int(4), () => append(act(r, 10 + r.int(9)))).flat())
    const leftFirst = union(base, left, right)
    const rightFirst = union(base, right, left)
    assert.equal(verified(leftFirst).found.type, "Reached")
    assert.deepEqual(tips(leftFirst), tips(rightFirst), "one set of heads")
    assert.equal(listed(leftFirst), listed(rightFirst), "one reading, whichever arrived first")
    // Having adopted each other, the next act is the same bytes on either side: deps come from the union.
    const next = act(r, 20)
    assert.deepEqual(
      writing(leftFirst, append => append(next)),
      writing(rightFirst, append => append(next)),
    )
  })
})
