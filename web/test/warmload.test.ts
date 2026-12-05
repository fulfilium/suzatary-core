// A warm load holds what a cold one holds, and two tabs converge, and a fetch hands the core exactly the prints it
// lacks: the lines are the core's replica, kept on the device as its snapshot and the frames after it (`replicalog`),
// and a tab's worker (`questions.serve` over the real core, a fake box and the fake IndexedDB) reads them back on a
// reload. After any interleaving of the box's growth, two tabs' pulls, compactions and reloads, each tab, once pulled,
// reads the conversations exactly as a core handed the box's whole store reads them; and a reload reads what the device
// kept with no answer from the box at all. Which prints are held is the core's alone to say, whatever its loads,
// landings and evictions.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"

import type { Core, Lines, Named } from "../src/stores/core"
import { barOf, heldOf, holdAdmitted, inboxOf, lackingOf, listingOf, writtenAt } from "../src/stores/core"
import content from "../src/prodrome/content"
import replicalog from "../src/prodrome/replicalog"
import { CONTENT } from "../src/stores/objects"
import questions from "../src/stores/questions"
import type { ContentPayload, InboxSkeleton, PostedObjects, ReceiptPayload, SkeletonNode, SkeletonPayload, StorePayload, StoredObject } from "../src/wire/generated/wire"
import { fakeIndexedDB } from "./fakeidb"
import { forAllAsync } from "./gen"
import { headsOf as objectHeads, held as prodromes, BOX_INBOX_NODES, inboxStoreOf, storeOf } from "./held"

const built = process.env["SUZATARY_PRODROME_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
const core = createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core

type Shipped = { hash: string; text: string }
const box = JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as {
  inbox: Shipped[]
  conversations: Shipped[]
  skeleton: SkeletonPayload
  keys: Record<string, string>
}
const inbox: Named[] = box.inbox.map(o => ({ held: "literal" as const, hash: o.hash, literal: o.text }))
const literals = new Map(box.conversations.map(o => [o.hash, o.text]))

// The box's nodes parents first, so each prefix is a store the box held.
const order = ((): SkeletonNode[] => {
  const out: SkeletonNode[] = []
  const left = [...box.skeleton.nodes]
  while (left.length > 0) {
    const at = left.findIndex(n => n.parents.every(p => out.some(o => o.hash === p) || !left.some(l => l.hash === p)))
    out.push(...left.splice(at, 1))
  }
  return out
})()

// The frontier the box names after its first `held` nodes, which a replica names back as `since`.
const digestOf = (held: number): string => String(held).padStart(64, "0")

// The box holding its first `held` nodes, answering a replica at `since` with the nodes it lacks and the keys they name.
const answer = (held: number, since: string): SkeletonPayload => {
  const nodes = order.slice(0, held)
  const from = nodes.findIndex((_, i) => digestOf(i + 1) === since) + 1
  const sent = since === "" ? nodes : nodes.slice(from)
  const named = new Set(sent.flatMap(n => (n.header.node === "line" ? n.header.keys : [])))
  const parents = new Set(nodes.flatMap(n => n.parents))
  return {
    ...box.skeleton,
    heads: { are: "these", heads: nodes.filter(n => !parents.has(n.hash)).map(n => n.hash) },
    nodes: sent,
    since: since === "" || from > 0 ? "Known" : "Unknown",
    frontier: { digest: digestOf(held), count: held },
    keys: Object.fromEntries(Object.entries(box.keys).filter(([name]) => named.has(name))),
    rest: 0,
    size: 0,
    weight: 0,
  }
}

const objectsAnswer = (objects: readonly StoredObject[], since: string): StorePayload => {
  const frontier = { digest: String(objects.length).padStart(64, "9"), count: objects.length }
  const sent = since === frontier.digest ? [] : [...objects]
  return { objects: sent, heads: objectHeads(objects), untrusted: [], root: null, geneses: prodromes(objects), epoch: 1, since: "Known", frontier, keys: {}, rest: 0, size: 0, weight: 0, erased: [] }
}

// The inbox's skeleton as the box serves it: the nodes of its first objects, none to a replica at its frontier.
const inboxAnswer = (objects: readonly StoredObject[], since: string): InboxSkeleton => {
  const frontier = { digest: String(objects.length).padStart(64, "9"), count: objects.length }
  const given = new Set(objects.map(o => o.hash))
  const here = BOX_INBOX_NODES.filter(n => given.has(n.hash))
  const named = new Set(here.flatMap(n => n.parents))
  const nodes = since === frontier.digest ? [] : here
  return { heads: { are: "these", heads: here.map(n => n.hash).filter(h => !named.has(h)) }, geneses: prodromes(objects), epoch: 1, nodes, since: "Known", frontier, rest: 0, size: 0, weight: 0 }
}

// A store's first object, as the box begins one.
const begun = (label: string): StoredObject => {
  const literal = `Genesis(label='${label}', nonce='${"0".repeat(32)}')`
  return { hash: createHash("sha256").update(literal, "utf8").digest("hex"), literal }
}
// The box as `fetch` reaches it: `holds` of its lines, its inbox's first `proposals` objects, its two topic stores,
// which take what a tab posts, and the asks, holding nothing; or no box at all.
let holds = 1
let proposals = box.inbox.length
let topicStores: Record<"topics" | "topic-aliases", StoredObject[]> = { topics: [begun("topics")], "topic-aliases": [begun("topic-aliases")] }
let down = false
// What the box was asked, in order (`skeleton sent`, `skeleton answered`, `inbox sent`), and what the skeleton's answer
// waits on before it goes.
let asked: string[] = []
let skeletonHeld: Promise<void> = Promise.resolve()
const json = (v: unknown): Response => new Response(JSON.stringify(v), { status: 200, headers: { "content-type": "application/json" } })
Object.assign(globalThis, {
  fetch: async (input: string | URL, init?: RequestInit): Promise<Response> => {
    if (down) return new Response("", { status: 503 })
    const method = init?.method ?? "GET"
    const url = new URL(String(input), "http://box")
    const since = url.searchParams.get("since") ?? ""
    if (url.pathname === "/api/stores/lines/skeleton") {
      asked.push("skeleton sent")
      await skeletonHeld
      asked.push("skeleton answered")
      return json(answer(holds, since))
    }
    if (url.pathname === "/api/stores/inbox/skeleton") {
      asked.push("inbox sent")
      return json(inboxAnswer(inbox.slice(0, proposals), since))
    }
    if (url.pathname === "/api/stores/inbox/content") {
      const hashes = (url.searchParams.get("hashes") ?? "").split(",")
      return json({ objects: hashes.flatMap(hash => inbox.filter(o => o.hash === hash).map(o => ({ held: "literal" as const, hash, literal: o.literal }))) } satisfies ContentPayload)
    }
    if (url.pathname === "/api/stores/asks/objects") return json(objectsAnswer([], since))
    const store = /^\/api\/stores\/(topics|topic-aliases)\/objects$/.exec(url.pathname)?.[1] as "topics" | "topic-aliases" | undefined
    if (store !== undefined && method === "POST") {
      const posted = JSON.parse(String(init?.body)) as PostedObjects
      const held = topicStores[store]
      const adopted = posted.objects.map(literal => ({ hash: createHash("sha256").update(literal, "utf8").digest("hex"), literal })).filter(o => !held.some(h => h.hash === o.hash))
      held.push(...adopted)
      return json({ heads: objectHeads(held), adopted: adopted.map(o => o.hash), already: [], refused: [], since: "Known", frontier: { digest: "8".repeat(64), count: held.length } } satisfies ReceiptPayload)
    }
    if (store !== undefined) return json(objectsAnswer(topicStores[store], since))
    if (url.pathname === "/api/stores/lines/content") {
      const hashes = (url.searchParams.get("hashes") ?? "").split(",")
      return json({ objects: hashes.flatMap(hash => (literals.has(hash) ? [{ held: "literal" as const, hash, literal: literals.get(hash)! }] : [])) } satisfies ContentPayload)
    }
    return new Response("", { status: 404 })
  },
})

// A tab's worker over the device. Every tab made is kept until `settled`, since its timers outlive the run that made it.
type Tab = { readonly ask: <K extends questions.Kind>(q: questions.Of<K>) => Promise<questions.Answer<K>> }
let live: Tab[] = []
const tab = (): Tab => {
  const serve = questions.serve(core)
  const t: Tab = { ask: async q => (await serve(q, () => Promise.resolve())) as never }
  live.push(t)
  return t
}
// Every tab made since the last settling pulled whole with the box answering, which stops its retries, then hidden, which
// compacts and stops its quiet timer: a timer left running would pull or compact into the next run's device.
const settled = async (): Promise<void> => {
  down = false
  for (const t of live) await t.ask({ type: "Pull" })
  for (const t of live) await t.ask({ type: "Shown", on: false })
  live = []
}

// The conversations as a tab's worker lists them once each row's words are held: the list answers with what the
// device holds and asks for the rest behind its answer, so it is asked again until no row waits for its words.
const listed = async (t: Tab): Promise<string> => {
  for (;;) {
    const a = await t.ask({ type: "Conversations" })
    if (a.conversations.every(c => c.words.held !== "nothere")) return JSON.stringify(a)
    await new Promise(next => setTimeout(next, 0))
  }
}

// A search on a tab once it has read every conversation: the one reading that asks for every line.
const searchedAll = async (t: Tab): Promise<void> => {
  for (;;) {
    const a = await t.ask({ type: "Search", q: "a" })
    if (a.searched === a.of) return
    await new Promise(next => setTimeout(next, 0))
  }
}

// A reading of a reload with the box gone, which never answers when the device does not hold the lines landed: it
// waits for a landing no box can bring. That is said, rather than waited on.
const offline = <A>(read: Promise<A>): Promise<A> =>
  Promise.race([read, new Promise<never>((_, no) => setTimeout(() => no(new Error("the reload waits for the box: the device does not hold the lines landed")), 10_000))])

// The conversations as a core handed the box's whole store, cold, lists them.
const cold = async (): Promise<string> => {
  const held = new core.Lines()
  const proposals = inboxStoreOf(new core.Proposals(), inbox)
  try {
    const whole = answer(holds, "")
    held.piece(JSON.stringify(whole), JSON.stringify(whole.keys), 0)
    held.land().free()
    const rows = await content.admit(
      order.slice(0, holds).map(n => n.hash),
      { objects: order.slice(0, holds).map(n => ({ held: "literal" as const, hash: n.hash, literal: literals.get(n.hash)! })) },
    )
    assert.equal(rows.type, "Val")
    if (rows.type === "Val") holdAdmitted(held, rows.v.literals)
    return JSON.stringify(listingOf(held, proposals, []).list)
  } finally {
    proposals.free()
    held.free()
  }
}

test("law: a warm load reads what a cold load reads, and two tabs converge, whatever their pulls, compactions and reloads", async () => {
  // How many reloads read a log with frames, and how many read a snapshot, so the runs read both.
  const seen = { frames: 0, snapshots: 0 }
  await forAllAsync(30, async r => {
    const device = fakeIndexedDB()
    down = false
    holds = 1 + r.int(order.length)
    const tabs = [tab(), tab()]
    // A device that never landed the lines waits for the box to read them, and a pull brings their skeleton alone, their
    // content coming as a reading reads it: each tab lands and reads them first, so the device holds what a reload reads.
    for (const t of tabs) {
      assert.equal(await t.ask({ type: "Pull" }), true)
      await listed(t)
    }
    for (let step = 0; step < 12; step += 1) {
      const i = r.int(tabs.length)
      const op = r.pick(["Grow", "Pull", "Hide", "Reload"] as const)
      switch (op) {
        case "Grow":
          holds = Math.min(order.length, holds + 1 + r.int(4))
          break
        case "Pull":
          assert.equal(await tabs[i]!.ask({ type: "Pull" }), true, "the pull ends whole")
          break
        case "Hide":
          await tabs[i]!.ask({ type: "Shown", on: false })
          break
        case "Reload": {
          const kept = [...device.rows("suzatary", "replica").keys()].map(String)
          if (kept.includes("lines/snapshot")) seen.snapshots += 1
          if (kept.some(k => k.startsWith("lines/log/"))) seen.frames += 1
          // The tabs pulled after the step before, so the device holds the box's lines: a reload with the box gone reads
          // them from the device alone.
          down = true
          try {
            tabs[i] = tab()
            assert.equal(await offline(listed(tabs[i]!)), await cold(), "a reload reads what a cold core reads, with no answer from the box")
          } finally {
            down = false
          }
          break
        }
      }
      for (const t of tabs) {
        await t.ask({ type: "Pull" })
        assert.equal(await listed(t), await cold(), `after ${op} of tab ${i}, a tab reads what a cold core reads`)
      }
    }
    await settled()
  })
  assert.ok(seen.frames > 0 && seen.snapshots > 0, `the reloads read frames (${seen.frames}) and a snapshot (${seen.snapshots})`)
})

// What a core that landed the box's first `count` nodes holds, as its snapshot prints it.
const snapshotOf = (count: number): Uint8Array => {
  const held = new core.Lines()
  try {
    landed(held, count)
    return held.snapshot()
  } finally {
    held.free()
  }
}

// `held` with the box's first `count` nodes landed, and the keys they name.
const landed = (held: Lines, count: number): void => {
  const whole = answer(count, "")
  held.piece(JSON.stringify(whole), JSON.stringify(whole.keys), 0)
  held.land().free()
}

test("law: a fetch hands the core exactly the prints it lacks, and asks the box for none it holds, whatever came before", async () => {
  const lines = order.filter(n => literals.has(n.hash))
  const names = (nodes: readonly SkeletonNode[]): string[] => nodes.map(n => n.hash)
  // How many fetches found a print the core held and one it lacked, so the runs read both.
  const seen = { held: 0, lacked: 0 }
  await forAllAsync(40, async r => {
    fakeIndexedDB()
    let held = new core.Lines()
    let handed: string[] = []
    let asked: string[] = []
    const fetcherOf = (reader: Lines): content.Fetcher<SkeletonNode> => {
      const f = content.fetcher<SkeletonNode>(new core.Fetches(), CONTENT, {
        ask: hashes => {
          asked.push(...hashes)
          return Promise.resolve({ objects: hashes.map(h => ({ held: "literal" as const, hash: h, literal: literals.get(h)! })) })
        },
        asked: () => {},
        came: () => {},
        lost: () => {},
        atOnce: () => 4,
        lacking: wanted => lackingOf(reader, wanted),
        held: rows => {
          handed.push(...rows.map(x => content.rowOf(x).hash))
          holdAdmitted(reader, rows)
          return Promise.resolve()
        },
        husked: husks => Promise.resolve(void reader.take_husks(JSON.stringify(husks)).free()),
      }, writtenAt)
      f.shown(true)
      return f
    }
    let fetcher = fetcherOf(held)
    try {
      for (let step = 0; step < 12; step += 1) {
        const op = r.pick(["Fetch", "Load", "Land", "Evict", "Reload"] as const)
        switch (op) {
          case "Fetch": {
            const some = lines.filter(() => r.bool())
            const lacked = lackingOf(held, names(some))
            if (lacked.size > 0) seen.lacked += 1
            if (lacked.size < some.length) seen.held += 1
            handed = []
            asked = []
            await fetcher.fetch(r.pick(["First", "Behind"] as const), some)
            assert.deepEqual([...handed].sort(), [...lacked].sort(), "the core is handed exactly the prints it lacked")
            assert.ok(asked.every(h => lacked.has(h)), "the box is asked for none the core held")
            assert.equal(lackingOf(held, names(some)).size, 0, "and the core lacks none of them after")
            break
          }
          case "Load":
            held.load(snapshotOf(1 + r.int(order.length)), replicalog.framed([]))
            break
          case "Land":
            landed(held, 1 + r.int(order.length))
            break
          case "Evict": {
            const kept = new Set(names(lines.filter(() => r.bool())))
            const was = heldOf(held)
            const done = await content.keepOnly(CONTENT, [
              { heard: () => true, names: () => Promise.resolve(kept), held: () => was, letGo: drop => Promise.resolve(held.hold("[]", JSON.stringify(drop))) },
            ])
            assert.equal(done.type, "Val")
            assert.deepEqual([...lackingOf(held, was)].sort(), was.filter(n => !kept.has(n)).sort(), "an eviction lets go exactly what it does not keep")
            break
          }
          case "Reload":
            held.free()
            held = new core.Lines()
            fetcher = fetcherOf(held)
            break
        }
      }
    } finally {
      held.free()
    }
  })
  assert.ok(seen.held > 0 && seen.lacked > 0, `the runs fetched prints the core held (${seen.held}) and lacked (${seen.lacked})`)
})

test("a husk one tab's purge kept stands through another tab's compaction, and a reload reads its line with no box", async () => {
  const device = fakeIndexedDB()
  down = false
  holds = order.length
  const [quiet, reading] = [tab(), tab()]
  assert.equal(await reading.ask({ type: "Pull" }), true)
  assert.equal(await quiet.ask({ type: "Pull" }), true)
  // The quiet tab compacts; then the reading tab reads every line, a line whose every key is gone among them, and its
  // purge husks that line and deletes its print. The quiet tab read nothing, so it holds no husk of its own.
  await quiet.ask({ type: "Shown", on: false })
  await searchedAll(reading)
  // The inbox is read too, so its content is on the device when the box goes: a device holds what it read.
  await reading.ask({ type: "Proposals", at: AT, memory: null })
  const husked = (): string[] => {
    const rows = [...device.rows("suzatary", "replica").entries()]
    const probe = new core.Lines()
    try {
      const snapshot = rows.find(([k]) => k === "lines/snapshot")?.[1] as { readonly bytes: Uint8Array } | undefined
      probe.load(snapshot?.bytes, replicalog.framed(rows.filter(([k]) => String(k).startsWith("lines/log/")).map(([, v]) => v as Uint8Array)))
      return JSON.parse(probe.husks()) as string[]
    } finally {
      probe.free()
    }
  }
  // The purge runs after the reading, and nothing else is asked meanwhile, so no frame comes after its own.
  const done = (): boolean => husked().length > 0 && husked().every(n => !device.rows("suzatary", "content").has(n))
  for (let waited = 0; !done() && waited < 200; waited += 1) await new Promise(next => setTimeout(next, 5))
  const was = husked()
  assert.ok(was.length > 0, "the purge husked a line")
  assert.ok(was.every(n => !device.rows("suzatary", "content").has(n)), "and deleted its print")
  await quiet.ask({ type: "Shown", on: false })
  assert.deepEqual(husked(), was, "the quiet tab's compaction keeps the husk")
  down = true
  try {
    assert.equal(await offline(listed(tab())), await cold(), "a reload reads the husked line with no answer from the box")
  } finally {
    down = false
  }
  await settled()
})

const utf8 = new TextDecoder()
// The Inbox's rows and the topics in use as a tab's worker reads them, at one instant.
const AT = "2026-11-03T09:00:00"
const storesRead = async (t: Tab): Promise<string> => {
  const rows = await t.ask({ type: "Proposals", at: AT, memory: null })
  const stream = await t.ask({ type: "Stream", chosen: [], pages: 1 })
  assert.equal(stream.type, "Held", JSON.stringify(stream))
  const bar: unknown = stream.type === "Held" ? JSON.parse(utf8.decode(stream.v.text.bytes)).read.bar : null
  return JSON.stringify({ rows: (JSON.parse(utf8.decode(rows.bytes)) as { payload: unknown }).payload, bar })
}
// The same, as cores handed the box's whole stores, cold, read them.
const storesCold = (): string => {
  const [i, m, a] = [inboxStoreOf(new core.Proposals(), inbox.slice(0, proposals)), storeOf(new core.Memberships(), topicStores.topics), storeOf(new core.TopicAliases(), topicStores["topic-aliases"])]
  const chains = new core.Chains()
  const reading = new core.TopicReading(m, a)
  try {
    return JSON.stringify({ rows: JSON.parse(utf8.decode(inboxOf(i, AT, null, chains).text.bytes)), bar: JSON.parse(utf8.decode(barOf(reading).bytes)) })
  } finally {
    for (const x of [reading, chains, i, m, a]) x.free()
  }
}

test("law: the inbox and the topics read from a warm load what they read cold, and two tabs converge on each, whatever they write", async () => {
  const seen = { snapshots: 0, frames: 0, writes: 0 }
  await forAllAsync(20, async r => {
    const device = fakeIndexedDB()
    down = false
    holds = order.length
    proposals = 1 + r.int(inbox.length)
    topicStores = { topics: [begun("topics")], "topic-aliases": [begun("topic-aliases")] }
    const tabs = [tab(), tab()]
    // Each tab reads once while the box answers, so the device holds the lines' prints the stream reads on a reload.
    for (const t of tabs) {
      assert.equal(await t.ask({ type: "Pull" }), true)
      await storesRead(t)
    }
    for (let step = 0; step < 10; step += 1) {
      const i = r.int(tabs.length)
      const op = r.pick(["Grow", "Write", "Pull", "Hide", "Reload"] as const)
      switch (op) {
        case "Grow":
          proposals = Math.min(inbox.length, proposals + 1 + r.int(4))
          break
        case "Write": {
          const write = r.bool(0.7)
            ? { type: "Add" as const, target: `round:default/${r.int(4)}`, topic: r.pick(["travel", "work"]) }
            : { type: "Rename" as const, from: "travel", to: "trips" }
          await tabs[i]!.ask({ type: "Topic", write, at: `2026-11-03T08:${String(10 + step).padStart(2, "0")}:00`, actor: "owner" })
          seen.writes += 1
          break
        }
        case "Pull":
          assert.equal(await tabs[i]!.ask({ type: "Pull" }), true, "the pull ends whole")
          break
        case "Hide":
          await tabs[i]!.ask({ type: "Shown", on: false })
          break
        case "Reload": {
          const kept = [...device.rows("suzatary", "replica").keys()].map(String)
          if (kept.some(k => /^(inbox|topics|topic-aliases)\/snapshot$/.test(k))) seen.snapshots += 1
          if (kept.some(k => /^(inbox|topics|topic-aliases)\/log\//.test(k))) seen.frames += 1
          down = true
          try {
            tabs[i] = tab()
            assert.equal(await offline(storesRead(tabs[i]!)), storesCold(), "a reload reads what cold cores read, with no answer from the box")
          } finally {
            down = false
          }
          break
        }
      }
      for (const t of tabs) {
        await t.ask({ type: "Pull" })
        assert.equal(await storesRead(t), storesCold(), `after ${op} of tab ${i}, a tab reads what cold cores read`)
      }
    }
    await settled()
  })
  assert.ok(seen.frames > 0 && seen.snapshots > 0 && seen.writes > 0, `the reloads read frames (${seen.frames}) and a snapshot (${seen.snapshots}), and the tabs wrote (${seen.writes})`)
})

test("what a device holds that the box has not taken is counted for the lease, and is none once the box has taken it", async () => {
  fakeIndexedDB()
  proposals = inbox.length
  topicStores = { topics: [begun("topics")], "topic-aliases": [begun("topic-aliases")] }
  holds = order.length
  const t = tab()
  assert.equal(await t.ask({ type: "Pull" }), true)
  assert.equal(await t.ask({ type: "Owed" }), 0)
  down = true
  try {
    await t.ask({ type: "Topic", write: { type: "Add", target: "round:default/0", topic: "travel" }, at: "2026-11-03T08:10:00", actor: "owner" })
    assert.equal(await t.ask({ type: "Owed" }), 1, "a topic write the box has not taken is owed")
  } finally {
    down = false
  }
  assert.equal(await t.ask({ type: "Pull" }), true)
  assert.equal(await t.ask({ type: "Owed" }), 0, "once the box has taken it, nothing is owed")
  await settled()
})

test("a tab another tab's landing wakes reads it with no pull of its own, and with every wake lost reads it at its next pull", async () => {
  for (const lost of [false, true]) {
    const device = fakeIndexedDB()
    down = false
    // The box's inbox and topics whole, as another law may have left them otherwise.
    proposals = inbox.length
    topicStores = { topics: [begun("topics")], "topic-aliases": [begun("topic-aliases")] }
    holds = Math.ceil(order.length / 2)
    const [landing, woken] = [tab(), tab()]
    // A tab's first reading starts a pull of every store and waits for the lines to land (`storeset.readyOf`); the
    // pull asked after it runs once that one ends (`serial`). So neither tab has a pull still out when the box grows,
    // which would land the growth in the woken tab by a pull of its own.
    for (const t of [landing, woken]) {
      await listed(t)
      assert.equal(await t.ask({ type: "Pull" }), true)
    }
    const before = await cold()
    device.lose = () => lost
    holds = order.length
    assert.equal(await landing.ask({ type: "Pull" }), true)
    await listed(landing)
    // The box is gone, so the woken tab learns of the landing from the device's log alone.
    down = true
    try {
      const now = await cold()
      assert.notEqual(now, before, "the landing moved the conversations")
      if (!lost) {
        let read = await listed(woken)
        for (let waited = 0; read !== now && waited < 100; waited += 1) {
          await new Promise(next => setTimeout(next, 10))
          read = await listed(woken)
        }
        assert.equal(read, now, "the wake brings the other tab's landing")
      } else {
        await new Promise(next => setTimeout(next, 200))
        assert.equal(await listed(woken), before, "with every wake lost, the tab reads what it held")
        down = false
        assert.equal(await woken.ask({ type: "Pull" }), true)
        assert.equal(await listed(woken), await cold(), "and its next pull reads the log and the box")
      }
    } finally {
      down = false
      device.lose = () => false
    }
    for (const t of [landing, woken]) await t.ask({ type: "Pull" })
  }
})

test("the inbox is pulled beside the lines, so a reading waits on neither behind the other, and once more after the lines' pull ends", async () => {
  fakeIndexedDB()
  down = false
  holds = order.length
  proposals = inbox.length
  let release = (): void => {}
  skeletonHeld = new Promise(go => (release = go))
  asked = []
  try {
    const pulled = tab().ask({ type: "Pull" })
    for (let waited = 0; asked.length < 2 && waited < 100; waited += 1) await new Promise(next => setTimeout(next, 10))
    assert.deepEqual([...asked].sort(), ["inbox sent", "skeleton sent"], "the inbox is asked while the lines' skeleton is still out")
    release()
    assert.equal(await pulled, true)
    const ended = asked.lastIndexOf("skeleton answered")
    assert.ok(asked.indexOf("inbox sent", ended) > ended, `an inbox pull begins after the lines' pull ends, so it holds every proposal they name: ${asked.join(", ")}`)
  } finally {
    release()
    skeletonHeld = Promise.resolve()
    await settled()
  }
})
