// The tab's replicas of the inbox and the conversations read as the box reads the same objects, byte for byte,
// whatever order the objects arrived in and however a sync was cut, and two tabs that hold the same objects read alike.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import type { Chains, Core, Lines, Named, Window } from "../src/stores/core"
import { conversationOf, inboxOf, listingOf, objectsOf, owedOf } from "../src/stores/core"

import type { InboxProposalsPayload, MemoryPayload, SkeletonPayload } from "../src/wire/generated/wire"
import { forAll, type Rng } from "./gen"
import { heldChain, holdAll, inboxStoreOf, restsOn } from "./held"
import { keyed } from "./keyed"

const core = ((): Core => {
  const built = process.env["SUZATARY_PRODROME_WASM"]
  if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
  return createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core
})()

type Shipped = { hash: string; text: string }
type Asked = { id: string; before: string | null; limit: string | null; about: string | null; memory: boolean; answer: string }
const box = JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as {
  at: string
  chains: { name: string; untrusted: string[]; objects: Shipped[] }[]
  inbox: Shipped[]
  conversations: Shipped[]
  keys: Record<string, string>
  stale: Record<string, string>
  erased: Record<string, string[]>
  memory: MemoryPayload
  list: string
  proposals: string
  windows: Asked[]
  searches: { q: string; answer: string }[]
  skeleton: SkeletonPayload
}
const named = (xs: readonly Shipped[]): Named[] => xs.map(o => ({ hash: o.hash, literal: o.text }))
const inbox = named(box.inbox)
const conversations = named(box.conversations)
const chains = box.chains.map(c => ({ name: c.name, untrusted: c.untrusted, objects: named(c.objects), heads: [] }))

/** A tab's lines once it pulled the box's whole skeleton, as every tab holds it before any content: the list reads its
 * conversations from it. The caller frees them. */
const pulled = (): Lines => {
  const t = new core.Lines()
  t.piece(JSON.stringify(box.skeleton), JSON.stringify(box.skeleton.keys), 0)
  t.land().free()
  return t
}

/** The worker's lines holding `c` and the keys `given`; the caller frees them. */
const linesOf = (c: readonly Named[], given: Record<string, string> = box.keys): Lines => {
  const t = pulled()
  t.hold(objectsOf(c), "[]")
  keyed(t, given)
  return t
}

/** Every answer the box gave, read by the module from the inbox `i` and the lines `t`: the raw strings, so equal means byte for byte. */
const read = (i: readonly Named[], t: Lines, held = chains): string[] => {
  const p = inboxStoreOf(new core.Proposals(), i)
  const priced = new core.Chains()
  try {
    for (const h of held) priced.hold(h.name, objectsOf(h.objects), JSON.stringify(h.untrusted))
    const memory = JSON.stringify(box.memory)
    return [
      ((r): string => {
        try {
          return new TextDecoder().decode(r.text)
        } finally {
          r.free()
        }
      })(p.inbox(box.at, priced, memory)),
      t.list(p),
      ...box.windows.map(w =>
        t.conversation(w.id, p, w.before ?? undefined, w.limit ?? undefined, w.about ?? undefined, w.memory ? memory : undefined)),
      ...box.searches.map(s => t.search(s.q, true)),
    ]
  } finally {
    priced.free()
    p.free()
  }
}

const answers = (i: readonly Named[], c: readonly Named[], held = chains, given: Record<string, string> = box.keys): string[] => {
  const t = linesOf(c, given)
  try {
    return read(i, t, held)
  } finally {
    t.free()
  }
}
const expected = [box.proposals, box.list, ...box.windows.map(w => w.answer), ...box.searches.map(s => s.answer)]

/** A random order the objects may arrive in by sync: every object after the objects it rests on. */
const causal = (r: Rng, objects: readonly Named[]): Named[] => {
  const held = new Set<string>()
  const left = [...objects]
  const out: Named[] = []
  while (left.length > 0) {
    const ready = left.filter(o => restsOn(o).every(p => held.has(p)))
    const next = r.pick(ready)
    out.push(next)
    held.add(next.hash)
    left.splice(left.indexOf(next), 1)
  }
  return out
}

/** A sync cut into rounds: each round's replica is the union so far, so every prefix is a down-set. */
const rounds = (r: Rng, objects: readonly Named[]): Named[][] => {
  const cuts = [...new Set(r.array(r.int(4), () => r.int(objects.length + 1)))].sort((a, b) => a - b)
  return [...cuts, objects.length].map(n => objects.slice(0, n))
}

const shuffled = <A>(r: Rng, xs: readonly A[]): A[] => {
  const out = [...xs]
  for (let i = out.length - 1; i > 0; i -= 1) {
    const j = r.int(i + 1)
    ;[out[i], out[j]] = [out[j] as A, out[i] as A]
  }
  return out
}

test("the module reads the box's objects as the box does, byte for byte", () => {
  assert.deepEqual(answers(inbox, conversations), expected)
})

test("an erased slot reads as erased whatever key a tab still holds, and the tab forgets what the box's sweep does", () => {
  assert.deepEqual(answers(inbox, conversations, chains, box.stale), expected, "a stale key opens nothing an erasure names")
  for (const [given, owed] of [[box.stale, Object.keys(box.erased)], [box.keys, []]] as const) {
    // A tab whose pull handed it `given`, as a tab that pulled before the erasure holds its key.
    const lines = new core.Lines()
    lines.piece(JSON.stringify(box.skeleton), JSON.stringify(given), 0)
    lines.land().free()
    lines.hold(objectsOf(conversations), "[]")
    try {
      assert.deepEqual([...owedOf(lines, [])].sort(), [...owed].sort(), given === box.keys ? "the box gives no key an erasure names" : "a tab holding the stale keys owes each the box's sweep forgets")
    } finally {
      lines.free()
    }
  }
  const deed = JSON.parse(expected[2] ?? "") as { turns: { index: number; text: string; gone: unknown }[] }
  assert.deepEqual(deed.turns.find(t => t.index === 1), { ...deed.turns.find(t => t.index === 1), text: "[Ada erased these words]", gone: { why: "asked", by: "ada" } })
})

test("a reading is a function of the object set: any order, any duplicate", () => {
  forAll(40, r => {
    const twice = (xs: readonly Named[]) => shuffled(r, [...xs, ...xs.filter(() => r.bool(0.3))])
    const held = chains.map(c => ({ ...c, objects: twice(c.objects) }))
    assert.deepEqual(answers(twice(inbox), twice(conversations), held), expected)
  })
})

test("a sync cut anywhere reads, and the last round reads as the box, in lines held round by round", () => {
  forAll(25, r => {
    const i = rounds(r, causal(r, inbox))
    const c = rounds(r, causal(r, conversations))
    // One tab's lines, each round's new objects held on top of the last's, so every round reads through what the
    // rounds before it computed.
    const t = pulled()
    keyed(t, box.keys)
    try {
      let held = 0
      for (const lines of c) {
        t.hold(objectsOf(lines.slice(held)), "[]")
        held = lines.length
        // The two stores sync apart, so a conversation can name a proposal the inbox has not brought yet: that refusal
        // is the reading's, and any other is a bug.
        for (const inboxHeld of i) {
          try {
            read(inboxHeld, t)
          } catch (error: unknown) {
            assert.match(String(error), /does not hold|no conversation named|lacks \d+ of its lines here/)
          }
        }
      }
      assert.deepEqual(read(i.at(-1) ?? [], t), expected)
    } finally {
      t.free()
    }
  })
})

test("two tabs that took the same objects in different rounds read alike", () => {
  forAll(25, r => {
    const one = answers(causal(r, inbox), causal(r, conversations))
    const two = answers(shuffled(r, inbox), causal(r, conversations).reverse())
    assert.deepEqual(two, one)
    assert.deepEqual(one, expected)
  })
})

test("a proposal is priced by the todo it serves, and by nothing where the tab holds no chain", () => {
  const values = (held: typeof chains) =>
    (JSON.parse(answers(inbox, conversations, held)[0] ?? "") as { proposals: { serves: string | null; value: unknown }[] }).proposals
      .filter(p => p.serves !== null)
      .map(p => p.value)
  assert.ok(values(chains).length > 0 && values(chains).every(v => typeof v === "number"), "a served todo prices it")
  assert.ok(values([]).every(v => v === "absent"), "a chain not held reads ∅")
})

test("the decoded readings are the wire's shapes", () => {
  const lines = linesOf(conversations)
  const p = inboxStoreOf(new core.Proposals(), inbox)
  const held = holdAll(new core.Chains(), chains.map(c => heldChain(core, c.name, c.objects, c.untrusted)))
  const s = {
    inbox: (at: string, memory: MemoryPayload | null, chains: typeof held): InboxProposalsPayload => JSON.parse(new TextDecoder().decode(inboxOf(p, at, memory, chains).text.bytes)),
    list: () => listingOf(lines, p, []).list,
    conversation: (id: string, w: Window, memory: MemoryPayload | null) => conversationOf(lines, p, id, w, memory),
  }
  try {
    const listed = s.inbox(box.at, box.memory, held).proposals.map(p => p.headline)
    assert.equal(listed.length, 5)
    assert.ok(listed.includes(`remember (person): ${box.memory.cards[0]?.fact}`), "a kept card's words")
    assert.ok(listed.includes("remember (person): its words are deleted"), "a dismissed card's are gone")
    assert.ok(s.inbox(box.at, null, held).proposals.some(p => p.headline === "remember (person)"), "no memory, no words")
    assert.deepEqual(
      s.list().conversations.map(c => [c.id, c.words.held === "read" ? c.words.unplaced.length : c.words.held]),
      [["trains", 0], ["lagging", 2], ["about-the-deed", 0]],
    )
    const lagging = s.conversation("lagging", {}, null)
    assert.deepEqual(lagging.unplaced, [{ index: 0, why: "notHeld" }, { index: 1, why: "unasked" }], "lines the inbox cannot place, with why")
    assert.deepEqual(lagging.proposals.map(p => p.index), [2], "the placed one keeps its card and its number")
    const trains = s.conversation("trains", {}, box.memory)
    assert.deepEqual(trains.turns.flatMap(t => (t.who === "verb" && t.outcome.is === "remembered" ? [t.outcome.receipt] : [])), [
      { state: "standing", fact: 1, text: "Takes the early train" },
    ])
    assert.deepEqual(
      s.conversation("trains", {}, null).turns.flatMap(t => (t.who === "verb" && t.outcome.is === "remembered" ? [t.outcome.receipt.state] : [])),
      ["unread"],
    )
    assert.ok(trains.turns.flatMap(t => (t.who === "model" ? t.blocks : [])).every(b => b.drawing.is === "source"), "the module renders nothing")
    const words = (memory: MemoryPayload | null) =>
      s.conversation("trains", {}, memory).proposals.flatMap(p => (p.act.kind === "remember" ? [p.act.words.state] : []))
    assert.deepEqual(words(box.memory), ["kept", "gone"], "a card's words as the memory keeps them")
    assert.deepEqual(words(null), ["unread", "unread"], "and none without it")
    assert.throws(() => s.conversation("nowhere", {}, null), /no conversation named/)
  } finally {
    held.free()
    p.free()
    lines.free()
  }
})

// The agent completes the deed's todo: trusted, the completion binds and the function goes flat; untrusted, it does not.
test("a chain whose policy alone moved is held again, and links as a fresh set under that policy", () => {
  const served = { kind: "refIn", store: "life", entity: "email-harrow" }
  const completed = chains.map(c => {
    if (c.name !== "life") return c
    const t = new core.Todos(objectsOf(c.objects))
    try {
      const written = JSON.parse(t.append(core.lifecycle("Completed", "email-harrow", "2026-09-01T12:00:00", "triage", ""), null)) as { objects: Shipped[] }
      return { ...c, objects: [...c.objects, ...named(written.objects)] }
    } finally {
      t.free()
    }
  })
  const linkedIn = (set: Chains): string => {
    const l = set.linker("{}", box.at)
    try {
      return l.link(JSON.stringify(served))
    } finally {
      l.free()
    }
  }
  const fresh = (untrusted: string[]): string => {
    const set = holdAll(new core.Chains(), completed.map(c => heldChain(core, c.name, c.objects, untrusted)))
    try {
      return linkedIn(set)
    } finally {
      set.free()
    }
  }
  const kept = new core.Chains()
  try {
    for (const untrusted of [[], ["triage"], [], ["triage"]]) {
      assert.equal(linkedIn(holdAll(kept, completed.map(c => heldChain(core, c.name, c.objects, untrusted)))), fresh(untrusted), `under [${untrusted.join(", ")}]`)
    }
    assert.notEqual(fresh([]), fresh(["triage"]), "the policy moves what the todo links to")
  } finally {
    kept.free()
  }
})
