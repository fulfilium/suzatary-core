// What a device does with the decisions it keeps, over any order of what a person, two tabs, the network and the box do: the
// journal, its settling and the core's reading are the real ones, and the store and the box are small models.

import { test } from "node:test"
import assert from "node:assert/strict"

import decisions from "../src/stores/decisions"
import type { journal } from "../src/prodrome/journal"
import type { Seen } from "../src/wire/generated/machines"
import data from "../src/algebra/data"
import once from "../src/algebra/once"
import { core } from "./core"
import { fakeIndexedDB } from "./fakeidb"
import { forAllAsync, rng, type Rng } from "./gen"

const PLACES: readonly decisions.Place[] = [{ type: "Inbox" }, { type: "Asks" }, { type: "Topics" }]
type Row = { readonly serial: number; readonly store: decisions.Place; readonly decision: string; readonly hold: journal.Hold; readonly spelled: readonly journal.Spelt[] }

// One to three events of a decision, each naming it.
const eventsOf = (decision: string): readonly string[] => Array.from({ length: 1 + (decision.length % 3) }, (_, k) => `${k} of ${decision}`)

type Standing = "Unsent" | "Taken" | "Refused"
type Stored = { readonly event: string; readonly standing: Standing }
// What a device keeps of a store, and what one tab has read of it: `epoch` is the box's when the store last started over,
// `heard` whether it has read the box since, and `box` the objects it read there.
type Copy = { readonly epoch: number; readonly heard: boolean; readonly own: ReadonlyMap<string, Stored>; readonly box: ReadonlySet<string> }
const EMPTY: Copy = { epoch: 0, heard: false, own: new Map(), box: new Set() }

class World {
  now = 1_000
  // The device's log, and the box: its epoch, the event each object it holds spells, and the objects it refused for good.
  log: Copy = EMPTY
  epoch = 0
  readonly box = new Map<string, string>()
  readonly refused = new Set<string>()
  readonly posts: { readonly epoch: number; readonly names: readonly string[] }[] = []
  readonly receipts: string[] = []
  // Every object ever made, by name.
  readonly made = new Map<string, string>()
  // The cards that no longer ask.
  readonly ended = new Set<string>()
  // Whether another tab, frozen, keeps the lock.
  frozen = false
  // Whether the device's log fails to read.
  unread = false
  // Runs once the objects of a decision are named, before the store holds them.
  between = (): void => {}
  // Whether this run still draws faults.
  faults = true
  readonly fake = fakeIndexedDB()
  constructor(readonly r: Rng) {}

  chance = (p: number): boolean => this.faults && this.r.bool(p)
  rows = (): readonly Row[] => [...this.fake.rows(decisions.DB, decisions.STORE).values()] as readonly Row[]
  row = (decision: string): Row | undefined => this.rows().find(e => e.decision === decision)

  // The device's own objects changed in the log.
  mark = (names: readonly string[], standing: Standing): void => {
    const own = new Map(this.log.own)
    for (const n of names) {
      const was = own.get(n)
      if (was !== undefined && was.standing !== "Refused") own.set(n, { ...was, standing })
    }
    this.log = { ...this.log, own }
  }

  pull = (): void => {
    // A store the box started over lets go of what it wrote, and reads the box again from nothing.
    if (this.log.epoch !== this.epoch) this.log = { ...EMPTY, epoch: this.epoch }
    else this.log = { ...this.log, heard: true, box: new Set(this.box.keys()) }
  }
  deliver = (): void => {
    const post = this.posts.splice(this.r.int(this.posts.length), 1)[0]
    if (post === undefined || post.epoch !== this.epoch) return
    for (const n of post.names) {
      if (!this.box.has(n) && this.chance(0.15)) this.refused.add(n)
      if (!this.refused.has(n)) this.box.set(n, this.made.get(n) ?? "")
    }
    this.receipts.push(...post.names)
  }
  receive = (): void => {
    const name = this.receipts.splice(this.r.int(this.receipts.length), 1)[0]
    if (name !== undefined) this.mark([name], this.refused.has(name) ? "Refused" : "Taken")
  }
}

// One tab: its memory of the store, and the real decisions over it.
class Tab {
  memory: Copy = EMPTY
  // The objects said to spell what this tab decided.
  readonly mine = new Set<string>()
  readonly decided = new Set<string>()
  // A tab that dies inside its turn: the lock goes with it, and nothing after that point runs.
  die = (): void => {}
  readonly of: decisions.T
  constructor(readonly w: World) {
    const restored = once.of<void>(async () => void (this.memory = w.log))
    this.of = decisions.of(core, at => this.lends(at, restored), () => w.now)
  }

  sight = (name: string): Seen => {
    if (this.memory.box.has(name)) return { type: "Landed" }
    const own = this.memory.own.get(name)
    if (own === undefined) return { type: "Nowhere" }
    switch (own.standing) {
      case "Unsent":
        return { type: "Unsent", standing: { type: "Sending" } }
      case "Refused":
        return { type: "Unsent", standing: { type: "Refused", why: "no" } }
      case "Taken":
        return { type: "Taken" }
    }
  }

  lends = (at: decisions.Place, restored: once.T<void>): decisions.Lends => {
    const w = this.w
    const died = (): Promise<never> => (this.die(), new Promise<never>(() => {}))
    return {
      turn: async f => {
        if (w.unread) throw new Error("the log does not read")
        if (w.frozen || w.chance(0.1)) return { type: "Busy" }
        this.memory = w.log
        return Promise.race([
          f().then(did => ({ type: "Ran" as const, did })),
          new Promise<{ readonly type: "Busy" }>(done => (this.die = () => done({ type: "Busy" }))),
        ])
      },
      restored,
      landed: () => this.memory.heard,
      seen: names => JSON.stringify((JSON.parse(names) as readonly string[]).map(this.sight)),
      planner: decisions.planned(async (events, named) => {
        const made = events.map(event => ({ name: `object ${w.made.size + events.indexOf(event)}`, event }))
        for (const m of made) w.made.set(m.name, m.event)
        if (w.chance(0.1)) return died()
        if (!(await named(made.map(m => m.name)))) return
        w.between()
        if (w.chance(0.1)) return died()
        if (w.chance(0.1)) throw new Error("the disk is full")
        const own = new Map(w.log.own)
        for (const m of made) own.set(m.name, { event: m.event, standing: "Unsent" })
        w.log = { ...w.log, own }
        this.memory = w.log
        if (w.chance(0.1)) return died()
      }, async decision => {
        if (w.chance(0.1)) throw new Error("the store does not read")
        return lost => {
          if (w.chance(0.1)) throw new Error("the core refuses")
          return lost.length > 0 ? lost : eventsOf(decision)
        }
      }),
      mine: names => names.forEach(name => this.mine.add(name)),
      ...(at.type === "Inbox" ? { ended: (decision: string) => w.ended.has(core.decision_subject(decision)) } : {}),
    }
  }

  post = (): void => {
    const names = [...this.memory.own].flatMap(([n, s]) => (s.standing === "Unsent" ? [n] : []))
    if (names.length > 0) this.w.posts.push({ epoch: this.memory.epoch, names })
  }
  settle = async (): Promise<void> => {
    for (const p of PLACES) await this.of.settle(p)
  }
}

const TARGETS: readonly string[] = ["round:c/1", "note:c/2"]
const CARDS: readonly string[] = ["card-1", "card-2"]

test("law: a_decision_is_spelled_once_and_never_lost, through any keeps, settlings, crashes, resets, posts and receipts of two tabs", async () => {
  await forAllAsync(300, async r => {
    const w = new World(r)
    let tabs = [new Tab(w), new Tab(w)]
    const kept: string[] = []
    const gone = new Set<string>()
    let n = 0
    // The rows the journal gained since `before`, which a keep added.
    const learned = async (t: Tab, f: () => Promise<unknown>): Promise<void> => {
      const before = new Set(w.rows().map(e => e.decision))
      await f()
      const added = w.rows().flatMap(e => (before.has(e.decision) ? [] : [e.decision]))
      kept.push(...added)
      for (const d of added) t.decided.add(d)
    }
    // The rows a person let go of, which are gone after it.
    const lets = async (f: () => Promise<unknown>, of: (e: Row) => boolean): Promise<void> => {
      const before = w.rows().filter(of)
      await f()
      for (const e of before) if (w.row(e.decision) === undefined) gone.add(e.decision)
    }

    const whole = (d: string): boolean => eventsOf(d).every(e => [...w.box.values()].includes(e))
    const denied = (d: string): boolean => [...w.refused].some(name => eventsOf(d).includes(w.made.get(name) ?? ""))
    const lawful = (step: string): void => {
      for (const d of kept) {
        assert.ok(w.row(d) !== undefined || whole(d) || denied(d) || gone.has(d), `${step}: lost ${d}`)
        for (const e of eventsOf(d)) {
          const names = new Set([...w.box].flatMap(([name, of]) => (of === e ? [name] : [])))
          for (const [name, o] of w.log.own) if (o.event === e && o.standing !== "Refused" && w.log.epoch === w.epoch) names.add(name)
          assert.ok(names.size <= 1, `${step}: ${names.size} objects spell ${e}`)
        }
        if (gone.has(d)) assert.ok(!whole(d), `${step}: ${d} was let go, and the box holds it`)
      }
      for (const t of tabs)
        for (const name of t.mine) assert.ok([...t.decided].some(d => eventsOf(d).includes(w.made.get(name) ?? "")), `${step}: a tab takes ${name} for its own`)
      for (const e of w.rows()) if (e.hold.type === "Until" && e.hold.at > w.now) assert.deepEqual(e.spelled, [], `${step}: spelled inside its hold`)
      // First spelled in the order kept, of each subject: an earlier row that names nothing has nothing of its subject after it.
      const rows = [...w.rows()].sort((a, b) => a.serial - b.serial)
      rows.forEach((e, i) => {
        if (e.spelled.length > 0) return
        for (const later of rows.slice(i + 1))
          if (data.same(later.store, e.store) && core.decision_subject(later.decision) === core.decision_subject(e.decision)) assert.deepEqual(later.spelled, [], `${step}: spelled before an earlier one of its subject`)
      })
    }

    for (let i = 0; i < 40; i += 1) {
      const t = r.pick(tabs)
      const at = `2026-01-01T00:00:${String(n % 60).padStart(2, "0")}`
      const step = r.pick(["Topic", "Ask", "Answer", "Settle", "Settle", "Settle", "Settle", "Post", "Post", "Deliver", "Deliver", "Receive", "Pull", "Pull", "Pull", "Reset", "Reset", "LetGo", "LetGoRow", "Reload", "Wait", "Release", "Freeze", "End"] as const)
      switch (step) {
        case "Topic":
          await learned(t, () => t.of.decide({ type: "Topic", write: { type: r.pick(["Add", "Remove"] as const), target: r.pick(TARGETS), topic: `t${(n += 1)}` } }, at, "owner", r.pick([0, 5])))
          break
        case "Ask":
          await learned(t, () => t.of.decide({ type: "Ask", ask: { type: "Register", platform: "ios", token: `k${(n += 1)}` } }, at, "owner", 0))
          break
        case "Answer":
          await learned(t, () => t.of.answer(r.pick(CARDS), { type: "Dismiss", reason: `r${(n += 1)}` }, at, "owner", r.pick([0, 5])))
          break
        case "Settle":
          await t.settle()
          break
        case "Post":
          t.post()
          break
        case "Deliver":
          w.deliver()
          break
        case "Receive":
          w.receive()
          break
        case "Pull":
          w.pull()
          t.memory = w.log
          break
        case "Reset":
          w.epoch += 1
          break
        case "LetGo": {
          const card = r.pick(CARDS)
          await lets(() => t.of.letGo(card), e => e.store.type === "Inbox" && core.decision_subject(e.decision) === JSON.stringify(card))
          break
        }
        case "LetGoRow": {
          const held = await t.of.held()
          if (held.length > 0) await lets(() => t.of.letGoRow(r.pick(held).name), () => true)
          break
        }
        case "Reload":
          tabs = tabs.map(o => (o === t ? new Tab(w) : o))
          break
        case "Wait":
          w.now += 5
          break
        case "Release":
          await t.of.release()
          break
        case "Freeze":
          w.frozen = !w.frozen
          break
        case "End":
          w.ended.add(JSON.stringify(r.pick(CARDS)))
          break
      }
      lawful(`step ${i}, ${step}`)
    }

    // With no more faults, everything kept comes to its end.
    w.faults = false
    w.frozen = false
    w.now += 10
    for (let k = 0; k < 4; k += 1) {
      w.pull()
      w.pull()
      for (const t of tabs) {
        t.memory = w.log
        await t.settle()
        t.post()
      }
      while (w.posts.length > 0) w.deliver()
      while (w.receipts.length > 0) w.receive()
    }
    lawful("at rest")
    for (const t of tabs) assert.deepEqual(t.of.unsettled(), [], "at rest: a tab still waits for its decision to be settled")
    for (const e of w.rows()) assert.ok(denied(e.decision) && e.store.type === "Inbox", `at rest: still kept ${e.decision}`)
  })
})

const TOPIC: decisions.Place = { type: "Topics" }
const choose = async (t: Tab): Promise<string> =>
  (await t.of.decide({ type: "Topic", write: { type: "Add", target: "round:c/1", topic: "garden" } }, "2026-01-01T00:00:00", "owner", 0)).id
const quiet = (seed: number): World => {
  const w = new World(rng(seed))
  w.faults = false
  w.pull()
  w.pull()
  return w
}

test("a settling that finds the lock taken asks to be tried again, and the next one spells the decision once", async () => {
  const w = quiet(1)
  const t = new Tab(w)
  await choose(t)
  w.frozen = true
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 0, again: true })
  assert.equal(w.rows().length, 1)
  w.frozen = false
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 1, again: false })
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 0, again: false })
})

test("a decision spelled whole is spelled once more, and only once, when one of its objects is lost and the others stand", async () => {
  const w = quiet(2)
  const own = (without: readonly string[]): void => void (w.log = { ...w.log, own: new Map([...w.log.own].filter(([n]) => !without.includes(n))) })
  class Whole extends Tab {
    override readonly of = decisions.of(core, at => ({ ...this.lends(at, once.of(async () => {})), whole: async names => (own(names), void (this.memory = w.log)) }), () => w.now)
  }
  const t = new Whole(w)
  await t.of.decide({ type: "Topic", write: { type: "Add", target: "round:c/1", topic: "gardens" } }, "2026-01-01T00:00:00", "owner", 0)
  await t.of.settle(TOPIC)
  const events = [...w.log.own.values()].map(o => o.event)
  assert.ok(events.length > 1, "a decision of several objects")
  own([[...w.log.own.keys()][0] ?? ""])
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 1, again: false })
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 0, again: false })
  assert.deepEqual([...w.log.own.values()].map(o => o.event), events)
  assert.deepEqual(w.rows().map(e => e.spelled.map(s => s.name)), [[...w.log.own.keys()]])
})

test("a decision is told as waiting until its row goes, and beside it each object it names until the store holds that object", async () => {
  const w = quiet(4)
  const t = new Tab(w)
  const id = await choose(t)
  const told: (readonly string[])[] = []
  w.between = () => {
    told.push(t.of.unsettled())
    if (told.length === 1) throw new Error("the disk is full")
  }
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 0, again: true })
  const named = (): readonly string[] => w.rows().flatMap(e => e.spelled.map(s => s.name))
  const first = named()
  assert.equal(first.length, 1)
  assert.deepEqual(t.of.unsettled(), [id, ...first])
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 1, again: false })
  assert.deepEqual(told, [[id, ...first], [id, ...named()]])
  assert.deepEqual(t.of.unsettled(), [id])
  t.post()
  w.deliver()
  w.receive()
  w.pull()
  assert.equal(w.rows().length, 1)
  assert.deepEqual(t.of.unsettled(), [id])
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 0, again: false })
  assert.equal(w.rows().length, 0)
  assert.deepEqual(t.of.unsettled(), [])
})

test("a form whose first settling fails is done, for its decision is kept, and a later settling spells it once", async () => {
  const w = quiet(2)
  const t = new Tab(w)
  const id = await choose(t)
  w.unread = true
  assert.deepEqual(await t.of.formed(TOPIC, id), { type: "Unspelled" })
  assert.equal(w.rows().length, 1)
  w.unread = false
  assert.deepEqual(await t.of.settle(TOPIC), { spelled: 1, again: false })
})

test("a form whose row another settling spelled and let go is told what it was spelled as; one another tab saw to, that it is gone", async () => {
  const w = quiet(2)
  const here = new Tab(w)
  const there = new Tab(w)
  const id = await choose(here)
  assert.deepEqual(await here.of.settle(TOPIC), { spelled: 1, again: false })
  here.post()
  w.deliver()
  w.receive()
  w.pull()
  await here.of.settle(TOPIC)
  assert.equal(w.rows().length, 0)
  const names = [...w.made.keys()]
  assert.deepEqual(await here.of.formed(TOPIC, id), { type: "Spelled", names })
  assert.deepEqual(await there.of.formed(TOPIC, id), { type: "Gone" })
})

test("what a store lacks is refused in the words its fetch ended with, and in none once it is whole", async () => {
  let lacking = 2
  const store = decisions.fetches(() => (lacking > 0 ? Promise.reject(new Error("the box is away")) : Promise.resolve()), () => lacking)
  assert.equal(await store.fetched(), false)
  assert.throws(store.readsWhole, /the box is away/)
  lacking = 0
  assert.equal(await store.fetched(), true)
  store.readsWhole()
})
