// A chain as the core's worker holds it (`chainsync`), against a fake box that takes what a tab posts and the fake
// IndexedDB. Every act a tab seals, online or not, reaches the box once and is never sealed twice, through any
// interleaving of two tabs' acts, exchanges, hides and reloads, offline and on; once both have exchanged online, each
// reads what a cold core reads of the box. A reset lets go only what the reader was shown, and
// a pull asked before it adds nothing to it. A device whose log was emptied under a running tab reads the box whole
// again.

import { test } from "node:test"
import assert from "node:assert/strict"

import { objectsOf } from "../src/stores/core"
import questions from "../src/stores/questions"
import decisions from "../src/stores/decisions"
import remote from "../src/stores/remote"
import type { PostedObjects, ReceiptPayload, StoredObject } from "../src/wire/generated/wire"
import type { TodoWrite } from "../src/wire/generated/pages"
import { core, spelled, wrote } from "./core"
import { fakeIndexedDB } from "./fakeidb"
import { forAllAsync } from "./gen"
import writes from "../src/prosopon/writes"
import toast from "../src/prosopon/toast"
import heads from "../src/prodrome/heads"
import { chainContentOf, chainSkeletonOf, entriesOf, headsOf, heldChain, holdAll } from "./held"
import { named, sha256 } from "./print"

const chain = { untrusted: ["triage"] }
// The box's chain holds its genesis and the todos the acts are of.
const genesis = `Genesis(label='life', nonce='${"0".repeat(32)}')`
const TODOS = ["bookflight", "emailharrow", "filepermit", "packbags", "renewcard", "waterplants"]
const AT = "2026-11-20T09:00:00"
const start: readonly StoredObject[] = wrote(
  [named(genesis)],
  TODOS.map(id => ({ type: "Add", todo: { id, body: id, category: "", rationale: "" } })),
  "2026-11-01T09:00:00",
  "owner",
)

const json = (v: unknown): Response => new Response(JSON.stringify(v), { status: 200, headers: { "content-type": "application/json" } })

// The box's chain `life`, which takes what a tab posts and refuses an act whose note says so, under `root`; or no box at
// all. Each request it answered is in `asked`. A read answers what lies after the frontier it was asked from, as the
// box does, and waits on `gate`, calling `atGate` once it does; a post waits on `postGate`.
let held: StoredObject[] = [...start]
let down = false
let root: string | null = null
let asked: string[] = []
let gate: Promise<void> = Promise.resolve()
let atGate = (): void => {}
let postGate: Promise<void> = Promise.resolve()
let atPost = (): void => {}
// A content request waits on `contentGate`, calling `atContent` first.
let contentGate: Promise<void> = Promise.resolve()
let atContent = (): void => {}
// Once the box took a post, before its receipt goes: what the box's stream names then, while `takenGate` holds the receipt.
let atTaken = (): void => {}
let takenGate: Promise<void> = Promise.resolve()
// How many objects the box's frontier counts beyond what it serves: a box whose own copy is not closed.
let lacking = 0
// How many reads asked from nothing: a whole pull.
let wholes = 0
// The box's objects are in the order they were taken, so a frontier is how many it held.
const frontier = (): { digest: string; count: number } => ({ digest: String(held.length).padStart(64, "f"), count: held.length + lacking })
const after = (since: string | null): number | null => {
  const n = since === null ? NaN : Number(since.replace(/^f+/, ""))
  return Number.isInteger(n) && n <= held.length ? n : null
}
Object.assign(globalThis, {
  fetch: async (input: string | URL, init?: RequestInit): Promise<Response> => {
    if (down) return new Response("", { status: 503 })
    const url = new URL(String(input), "http://box")
    if (url.pathname === "/api/life/content") {
      atContent()
      await contentGate
      return json(chainContentOf(url.searchParams.get("hashes") ?? "", held))
    }
    if (url.pathname !== "/api/life/objects" && url.pathname !== "/api/life/skeleton") return new Response("", { status: 404 })
    const method = init?.method ?? "GET"
    asked.push(method)
    if (method === "POST") {
      atPost()
      await postGate
      const posted = JSON.parse(String(init?.body)) as PostedObjects
      const refused = posted.objects.filter(l => l.includes("note='refuse me'"))
      const adopted = posted.objects.filter(l => !refused.includes(l)).map(named).filter(o => !held.some(h => h.hash === o.hash))
      held = [...held, ...adopted]
      atTaken()
      await takenGate
      return json({
        heads: headsOf(held),
        adopted: adopted.map(o => o.hash),
        already: posted.objects.filter(l => !refused.includes(l)).map(sha256).filter(h => !adopted.some(o => o.hash === h)),
        refused: refused.map(l => ({ hash: sha256(l), reason: "not this one", kind: "final" as const })),
        since: "Known",
        frontier: frontier(),
        epoch: 1,
      } satisfies ReceiptPayload)
    }
    const since = url.searchParams.get("since")
    if (since === null || since === "") wholes += 1
    atGate()
    await gate
    const from = after(since)
    return json({ ...chainSkeletonOf(from === null ? held : held.slice(from), chain.untrusted, root, held), frontier: frontier() })
  },
})

// A tab's worker over the device. Every tab made is kept until `settled`, since its timers outlive the run that made it.
type Tab = { readonly ask: <K extends questions.Kind>(q: questions.Of<K>) => Promise<questions.Answer<K>> }
let live: Tab[] = []
const tab = async (say: (s: questions.Said) => void = () => {}): Promise<Tab> => {
  const serve = questions.serve(core, say)
  const t: Tab = { ask: async q => (await serve(q, () => Promise.resolve())) as never }
  live.push(t)
  await t.ask({ type: "Served", chains: ["life"] })
  return t
}
const settled = async (): Promise<void> => {
  down = false
  for (const t of live) await t.ask({ type: "Exchange", chain: "life" })
  for (const t of live) await t.ask({ type: "Shown", on: false })
  live = []
}

// A completion whose note names it, so the box's objects say how many times each act was sealed.
const lifecycle = (n: number): TodoWrite => ({ type: "Lifecycle", todo: TODOS[n % TODOS.length]!, kind: "Completed", note: `act ${n}` })
const act = (t: Tab, n: number): Promise<questions.Answer<"Decide">> =>
  t.ask({
    type: "Decide",
    chosen: { type: "Write", to: { chain: "life", zone: "UTC" }, write: lifecycle(n) },
    at: AT,
    actor: "owner",
    holdMs: 0,
  })
const sealings = (n: number): number => held.filter(o => o.literal.includes(`note='act ${n}'`)).length

// The fold a cold core reads of the box.
const cold = (): string => {
  const set = holdAll(new core.Chains(), [heldChain(core, "life", held, chain.untrusted)])
  try {
    return JSON.stringify(entriesOf(core, held, AT, chain.untrusted, "life", set))
  } finally {
    set.free()
  }
}
const read = async (t: Tab): Promise<string> => {
  const listed = await t.ask({ type: "List", chain: "life", at: AT })
  return listed.type === "Read" ? JSON.stringify(listed.fold) : "unheld"
}

test("law: every act two tabs seal reaches the box once, through any acts, exchanges and reloads, online or not", async () => {
  let n = 0
  await forAllAsync(300, async r => {
    fakeIndexedDB()
    held = [...start]
    down = false
    const tabs = [await tab(), await tab()]
    for (const t of tabs) assert.equal(await t.ask({ type: "Exchange", chain: "life" }), true)
    const sealed: number[] = []
    for (let step = 0; step < 10; step += 1) {
      const i = r.int(tabs.length)
      const op = r.pick(["Act", "Act", "Exchange", "Read", "Offline", "Online", "Hide", "Reload"] as const)
      switch (op) {
        case "Act":
          n += 1
          await act(tabs[i]!, n)
          sealed.push(n)
          break
        case "Exchange":
          await tabs[i]!.ask({ type: "Exchange", chain: "life" })
          break
        case "Read": {
          // A list asked while the other tab writes: with the box reached, it is never short of what the act added.
          n += 1
          const [, ...lists] = await Promise.all([act(tabs[1 - i]!, n), ...[1, 2, 3].map(() => read(tabs[i]!)), tabs[i]!.ask({ type: "Exchange", chain: "life" }).then(() => read(tabs[i]!))])
          sealed.push(n)
          if (!down) assert.ok(!lists.includes("unheld"))
          break
        }
        case "Offline":
          down = true
          break
        case "Online":
          down = false
          break
        case "Hide":
          await tabs[i]!.ask({ type: "Shown", on: false })
          break
        case "Reload":
          tabs[i] = await tab()
          break
      }
    }
    down = false
    for (const t of tabs) await t.ask({ type: "Exchange", chain: "life" })
    for (const t of tabs) await t.ask({ type: "Exchange", chain: "life" })
    for (const k of sealed) assert.equal(sealings(k), 1, `act ${k} sealed once and taken`)
    for (const t of tabs) {
      assert.equal(await read(t), cold(), "a tab reads what a cold core reads of the box")
      const unsent = await t.ask({ type: "Unsent", chain: "life" })
      assert.deepEqual(unsent.losses, [], "nothing left unsent")
    }
    await settled()
  })
})

test("a list whose held acts are being read when another tab's object enters reads the chain once it has the object, never as unheld", async () => {
  const device = fakeIndexedDB()
  held = [...start]
  down = false
  const [one, other] = [await tab(), await tab()]
  await one.ask({ type: "Exchange", chain: "life" })
  await other.ask({ type: "Exchange", chain: "life" })
  // The box takes the other tab's object before `one` hears of it.
  await act(other, 9700)
  await other.ask({ type: "Exchange", chain: "life" })
  let answer = (): void => {}
  const slow = new Promise<void>(go => (answer = go))
  const reading = new Promise<void>(go => {
    device.slow = name => {
      if (name !== decisions.DB) return null
      device.slow = () => null
      go()
      return slow
    }
  })
  const listed = read(one)
  await reading
  let serve = (): void => {}
  contentGate = new Promise(go => (serve = go))
  const asking = new Promise<void>(go => (atContent = go))
  const exchanged = one.ask({ type: "Exchange", chain: "life" })
  // `one` names the object and lacks its literal.
  await asking
  answer()
  // Time for the list to answer before the literal does.
  await Promise.race([listed, new Promise(go => setTimeout(go, 200))])
  serve()
  assert.equal(await listed, cold())
  await exchanged
  await settled()
})

// The orders of `tokens` in which each pair `[a, b]` of `after` has `a` first.
const orders = <T>(tokens: readonly T[], after: readonly (readonly [T, T])[]): T[][] => {
  const all = (left: readonly T[]): T[][] =>
    left.length === 0 ? [[]] : left.flatMap((t, i) => all([...left.slice(0, i), ...left.slice(i + 1)]).map(rest => [t, ...rest]))
  return all(tokens).filter(o => after.every(([a, b]) => !o.includes(a) || !o.includes(b) || o.indexOf(a) < o.indexOf(b)))
}

const DWELL_MS = 5000 // the library's --m-toast, five seconds
// The page of tab `one`, as `main.ts` hears the box's stream and the act's answer: a tip is judged by `Elsewhere`, and
// what the page shows is `toast.step` over what it was offered, one millisecond a step, all within one dwell.
test("law: a tab's own write is never announced back to it and another's is announced once, whatever order the act's answer, the box's word and a second tab's write come in", async () => {
  type Token = "Answer" | "Tip" | "Other" | "OtherTip"
  const cases = [
    ...orders<Token>(["Answer", "Tip"], []).map(o => ({ o, coalesced: false })),
    ...orders<Token>(["Answer", "Tip", "Other", "OtherTip"], [["Other", "OtherTip"], ["Tip", "OtherTip"]]).map(o => ({ o, coalesced: false })),
    // The box's word of the first write is lost: the page hears both writes in one move.
    ...orders<Token>(["Answer", "Other", "OtherTip"], [["Other", "OtherTip"]]).map(o => ({ o, coalesced: true })),
  ]
  let n = 9700
  for (const { o, coalesced } of cases)
    for (const receiptFirst of [false, true]) {
      fakeIndexedDB()
      held = [...start]
      down = false
      const [one, other] = [await tab(), await tab()]
      for (const t of [one, other]) await t.ask({ type: "Exchange", chain: "life" })
      let was = heads.of(headsOf(held))
      const before = new Set(held.map(h => h.hash))
      // One's post is held at the box once taken, so its stream speaks before one's worker has the receipt.
      let release = (): void => {}
      takenGate = new Promise(go => (release = go))
      const taken = new Promise<void>(go => (atTaken = go))
      n += 1
      await act(one, n)
      await taken
      atTaken = () => {}
      takenGate = Promise.resolve()
      const ours = held.filter(h => !before.has(h.hash)).map(h => h.hash)
      const tip = heads.of(headsOf(held))
      if (receiptFirst) release()
      let theirs: string[] = []
      let otherTip = heads.NONE
      let shown: toast.T = toast.HIDDEN
      const announced: string[][] = []
      let at = 0
      const heard = async (now: heads.Heads): Promise<void> => {
        if (heads.same(now, was)) return
        const news = await one.ask({ type: "Elsewhere", chain: "life", was, now })
        was = now
        if (news.length === 0) return
        announced.push([...news])
        shown = toast.step(shown, { type: "Offered", notice: { type: "Aside", message: "updated with changes made elsewhere" }, at: (at += 1) }, DWELL_MS)
      }
      for (const token of o)
        switch (token) {
          case "Answer":
            shown = toast.step(shown, { type: "Offered", notice: { type: "Act", message: "added a" }, at: (at += 1) }, DWELL_MS)
            break
          case "Tip":
            if (!coalesced) await heard(tip)
            break
          case "Other": {
            const mid = new Set(held.map(h => h.hash))
            n += 1
            await act(other, n)
            await other.ask({ type: "Exchange", chain: "life" })
            theirs = held.filter(h => !mid.has(h.hash)).map(h => h.hash)
            otherTip = heads.of(headsOf(held))
            break
          }
          case "OtherTip":
            await heard(otherTip)
            break
        }
      release()
      const where = `${o.join(", ")}${coalesced ? " (one word for both)" : ""}${receiptFirst ? ", the receipt first" : ""}`
      assert.equal(ours.length > 0, true)
      assert.deepEqual(announced.flat().filter(h => ours.includes(h)), [], `one's own write is not announced: ${where}`)
      assert.deepEqual(announced, o.includes("Other") ? [theirs] : [], `the other tab's write is announced once: ${where}`)
      if (o.includes("Answer"))
        assert.deepEqual(toast.shown(shown), { type: "Act", message: "added a" }, `the act's own notice stands through its dwell: ${where}`)
      await settled()
    }
})

test("a reset lets go only what the reader was shown: an act sealed since stops it, and once shown both are let go everywhere", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  const [one, other] = [await tab(), await tab()]
  await one.ask({ type: "Exchange", chain: "life" })
  down = true
  await act(one, 9_001)
  // Offline, the exchange reads what the other tab kept and posts nothing.
  await other.ask({ type: "Exchange", chain: "life" })
  const shown = (await other.ask({ type: "Unsent", chain: "life" })).losses
  assert.equal(shown.length, 1, "the other tab's act is shown")
  await act(one, 9_002)
  await one.ask({ type: "Exchange", chain: "life" })
  const refused = await other.ask({ type: "ResetChain", chain: "life", shown })
  assert.equal(refused.length, 1, "refused, saying why")
  // Shown both, the other tab lets them go: the tab that sealed them reads that before it posts anything.
  await other.ask({ type: "Exchange", chain: "life" })
  const both = (await other.ask({ type: "Unsent", chain: "life" })).losses
  assert.deepEqual(await other.ask({ type: "ResetChain", chain: "life", shown: both }), [])
  down = false
  await one.ask({ type: "Exchange", chain: "life" })
  await other.ask({ type: "Exchange", chain: "life" })
  assert.deepEqual([sealings(9_001), sealings(9_002)], [0, 0], "an act let go in another tab is never posted")
  await settled()
})

test("a pull asked before a reset adds nothing to it: an answer that comes after the reset is passed over, and the chain holds the box whole", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  let moved = (): void => {}
  const t = await tab(s => {
    if (s.type === "Chain") moved()
  })
  await t.ask({ type: "Exchange", chain: "life" })
  await act(t, 9200)
  await t.ask({ type: "Exchange", chain: "life" })
  // The pull's read is held at the box until the reset has run; meanwhile another device's act reaches the box, so the
  // answer is a piece resting on what the reset emptied.
  let open = (): void => {}
  gate = new Promise(go => (open = go))
  const reached = new Promise<void>(go => (atGate = go))
  const pulling = t.ask({ type: "Exchange", chain: "life" })
  await reached
  atGate = () => {}
  const other = core.Todos.fromKeeper(objectsOf(held))
  const written = JSON.parse(other.append(spelled(other, lifecycle(9201), AT, "owner").event, null)) as { objects: { hash: string; text: string }[] }
  other.free()
  held = [...held, ...written.objects.map(o => ({ hash: o.hash, literal: o.text }))]
  // The reset's own turn runs while the read is held, its start-over the next move of the chain; its pull waits behind
  // the one held.
  const startedOver = new Promise<void>(go => (moved = go))
  const resetting = t.ask({ type: "ResetChain", chain: "life", shown: [] })
  await startedOver
  open()
  gate = Promise.resolve()
  await Promise.all([pulling, resetting])
  await t.ask({ type: "Exchange", chain: "life" })
  assert.equal(sealings(9201), 1)
  assert.equal(await read(t), cold(), "the chain the reset started holds what the box holds, with every object under its heads")
  await settled()
})

test("an act is sealed, kept and drawn while a post is held open at the box", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  const t = await tab()
  await t.ask({ type: "Exchange", chain: "life" })
  let open = (): void => {}
  postGate = new Promise(go => (open = go))
  const posting = new Promise<void>(go => (atPost = go))
  await act(t, 9600)
  // The first act's post reaches the box and is held open there; the second act neither waits for it nor is lost.
  await posting
  atPost = () => {}
  const second = await Promise.race([
    act(t, 9601).then(() => "answered"),
    new Promise<string>(go => setTimeout(() => go("waited on the post"), 2000)),
  ])
  assert.equal(second, "answered", "the second act is answered while the first post is open")
  const unsent = async (): Promise<number> => (await t.ask({ type: "Unsent", chain: "life" })).losses.length
  for (let waited = 0; waited < 100 && (await unsent()) < 2; waited += 1) await new Promise(go => setTimeout(go, 20))
  assert.equal(await unsent(), 2, "both acts are kept, unsent")
  open()
  postGate = Promise.resolve()
  await t.ask({ type: "Exchange", chain: "life" })
  assert.deepEqual([sealings(9600), sealings(9601)], [1, 1])
  assert.equal(await read(t), cold())
  await settled()
})

test("an act sealed after another tab's reset, before this tab read it, is sealed onto the reset chain and posted once", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  const [one, other] = [await tab(), await tab()]
  await one.ask({ type: "Exchange", chain: "life" })
  await other.ask({ type: "Exchange", chain: "life" })
  down = true
  await act(one, 9500)
  await other.ask({ type: "Exchange", chain: "life" })
  const shown = (await other.ask({ type: "Unsent", chain: "life" })).losses
  assert.equal(shown.length, 1)
  assert.deepEqual(await other.ask({ type: "ResetChain", chain: "life", shown }), [])
  down = false
  // `one` has not read the log since the reset when it seals.
  await act(one, 9501)
  await one.ask({ type: "Exchange", chain: "life" })
  await other.ask({ type: "Exchange", chain: "life" })
  assert.deepEqual([sealings(9500), sealings(9501)], [0, 1], "the act let go is never posted; the act sealed after it is, once")
  assert.equal(await read(one), cold())
  assert.equal(await read(other), cold())
  await settled()
})

test("a device whose log was emptied under a running tab reads the box whole again, and the act sealed after it is not lost", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  const t = await tab()
  await t.ask({ type: "Exchange", chain: "life" })
  await act(t, 9300)
  await t.ask({ type: "Exchange", chain: "life" })
  // The browser clears the device's data while the tab runs.
  await new Promise<void>((done, failed) => {
    const open = indexedDB.open("suzatary")
    open.onsuccess = () => {
      const clear = open.result.transaction("replica", "readwrite").objectStore("replica").clear()
      clear.onsuccess = () => done()
      clear.onerror = () => failed(new Error("not cleared"))
    }
    open.onerror = () => failed(new Error("not opened"))
  })
  down = true
  await act(t, 9301)
  down = false
  const reloaded = await tab()
  await reloaded.ask({ type: "Exchange", chain: "life" })
  await t.ask({ type: "Exchange", chain: "life" })
  assert.deepEqual([sealings(9300), sealings(9301)], [1, 1])
  assert.equal(await read(reloaded), cold(), "the reload reads what a cold core reads of the box")
  await settled()
})

// The page drops a write from what its readings may still say once one of them holds it, or refuses it, and does not list it
// as waiting. A refusal the box sends later is then news to the page, which holds it back, and the person is not told.
test("a reading made after an act's object is named and before the device keeps it says that the act waits, until the box takes it", async () => {
  const device = fakeIndexedDB()
  held = [...start]
  down = false
  const { port1, port2 } = new MessageChannel()
  const said: string[] = []
  const serve = questions.serve(core, s => {
    if (s.type !== "Wrote") return
    said.push(...s.names)
    s.names.forEach(writes.wrote)
  })
  questions.listen(port1, Promise.resolve(serve))
  const page = remote.over(port2)
  port1.start()
  port2.start()
  try {
    await page.ask({ type: "Served", chains: ["life"] }, "Page")
    await page.ask({ type: "Exchange", chain: "life" }, "Page")
    // What each of the page's two readings says of the names said so far: those it was read with, and those it lists as waiting.
    const readings = async (): Promise<readonly { readonly read: readonly string[]; readonly waiting: readonly string[] }[]> => {
      const unsent = await page.stood({ type: "Unsent", chain: "life" }, "Shell")
      const list = await page.stood({ type: "List", chain: "life", at: AT }, "Page")
      assert.ok(list.v.type === "Read")
      const of = (names: readonly string[]): readonly string[] => said.filter(n => names.includes(n))
      return [remote.readAt(unsent.at, unsent.v), remote.readAt(list.at, list.v.unsent)].map(at => ({ read: of(at.read["tab"] ?? []), waiting: of(at.waiting) }))
    }
    device.failing = key => key.startsWith("chain/life/")
    const write = lifecycle(9450)
    await page.ask({ type: "Decide", chosen: { type: "Write", to: { chain: "life", zone: "UTC" }, write }, at: AT, actor: "owner", holdMs: 0 }, "Page")
    await page.ask({ type: "Exchange", chain: "life" }, "Page")
    assert.equal(sealings(9450), 0, "the device kept no object of the act")
    const unkept = await readings()
    assert.ok(said.length > 0, "the act's object is named")
    for (const r of unkept) assert.deepEqual(r, { read: said, waiting: said })
    device.failing = () => false
    await page.ask({ type: "Exchange", chain: "life" }, "Page")
    await page.ask({ type: "Exchange", chain: "life" }, "Page")
    assert.equal(sealings(9450), 1)
    for (const r of await readings()) assert.deepEqual(r, { read: said, waiting: [] })
  } finally {
    await page.ask({ type: "Shown", on: false }, "Page")
    port1.close()
    port2.close()
  }
})

test("an act whose object the device cannot keep stays kept as decided, and is posted once when it can", async () => {
  const device = fakeIndexedDB()
  held = [...start]
  down = false
  const t = await tab()
  await t.ask({ type: "Exchange", chain: "life" })
  device.failing = key => key.startsWith("chain/life/")
  await act(t, 9400)
  await t.ask({ type: "Exchange", chain: "life" })
  assert.equal(sealings(9400), 0, "not posted while no object of it is kept")
  device.failing = () => false
  await t.ask({ type: "Exchange", chain: "life" })
  const reloaded = await tab()
  await reloaded.ask({ type: "Exchange", chain: "life" })
  assert.equal(sealings(9400), 1, "posted once")
  assert.deepEqual((await reloaded.ask({ type: "Unsent", chain: "life" })).losses, [], "and nothing waits")
  assert.equal(await read(t), cold(), "the tab reads the box, which holds the act")
  await settled()
})

test("acts made before the first copy are held as waiting for it; then one lands once and the one the list refuses gives back its words", async () => {
  fakeIndexedDB()
  held = [...start]
  down = true
  const t = await tab()
  await act(t, 9500)
  await t.ask({
    type: "Decide",
    chosen: { type: "Write", to: { chain: "life", zone: "UTC" }, write: { type: "Update", update: { todo: "nosuchtodo", detail_append: "Two of them" } } },
    at: AT,
    actor: "owner",
    holdMs: 0,
  })
  const standings = async (o: Tab): Promise<readonly unknown[]> => (await o.ask({ type: "Held" })).map(h => ({ store: h.store, standing: h.standing }))
  const [done, missing] = [0, 1].map(k => ({ type: "Chain", chain: "life", todo: k === 0 ? TODOS[9500 % TODOS.length]! : "nosuchtodo" }))
  const waits = { type: "AwaitingCopy" }
  assert.deepEqual(await standings(t), [{ store: done, standing: waits }, { store: missing, standing: waits }])
  const reloaded = await tab()
  assert.deepEqual(await standings(reloaded), [{ store: done, standing: waits }, { store: missing, standing: waits }], "a reload keeps both")
  down = false
  await reloaded.ask({ type: "Exchange", chain: "life" })
  await reloaded.ask({ type: "Exchange", chain: "life" })
  assert.equal(sealings(9500), 1, "posted once")
  const left = await reloaded.ask({ type: "Held" })
  assert.deepEqual(
    left.map(h => [h.store, h.standing.type, h.standing.type === "Unwritable" ? h.standing.typed : []]),
    [[missing, "Unwritable", ["Two of them"]]],
  )
  await settled()
})

test("a chain the box has not yet said whom it believes is not held and names no failure; once it has, it is read under that", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  const said: { type: string; left?: { notices: unknown[] } }[] = []
  const serve = questions.serve(core, s => said.push(s as never))
  const ask = <K extends questions.Kind>(q: questions.Of<K>): Promise<questions.Answer<K>> => serve(q, () => Promise.resolve()) as never
  await ask({ type: "Served", chains: ["life"] })
  assert.equal((await ask({ type: "List", chain: "life", at: null })).type, "Unheld", "not read before the box speaks")
  await ask({ type: "Exchange", chain: "life" })
  assert.equal((await ask({ type: "List", chain: "life", at: null })).type, "Read")
  assert.deepEqual(said.filter(s => s.type === "Left" && (s.left?.notices.length ?? 0) > 0), [], "no chain is said not to read")
  await ask({ type: "Shown", on: false })
})

test("a box whose own copy is not closed is held as it came, said once, and never started over for that again", async () => {
  fakeIndexedDB()
  held = [...start]
  down = false
  lacking = 3
  asked = []
  wholes = 0
  // Each tab's word on its copy of the chain, counted as it comes.
  const told: string[] = []
  const say = (): ((s: questions.Said) => void) => {
    let was = false
    return s => {
      if (s.type !== "Left") return
      const has = s.left.details.some(r => r.name === "store/chain/life")
      if (has && !was) told.push(s.type)
      was = has
    }
  }
  const [one, other] = [await tab(say()), await tab(say())]
  for (let round = 0; round < 3; round += 1) {
    await act(one, 9700 + round).catch(() => undefined)
    await one.ask({ type: "Exchange", chain: "life" })
    await other.ask({ type: "Exchange", chain: "life" })
  }
  // A first pull from nothing in each tab, and at most one start-over each once the other's frames are read: never a
  // whole pull a round.
  assert.ok(wholes <= 4, `the start-over is bounded (${wholes} whole pulls in three rounds of two tabs)`)
  assert.ok(told.length >= 1 && told.length <= 2, `said once a tab (${told.length})`)
  assert.equal((await one.ask({ type: "List", chain: "life", at: null })).type, "Read", "and read as it came")
  lacking = 0
  await settled()
})
