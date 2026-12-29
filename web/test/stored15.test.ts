// The taps a device kept as v2.2.47 stored them, one device for each state a tap could stop in: that build's worker
// answered a tap over the fake database, against a box that took it, refused it, began its inbox over or was away, and
// `v15/inbox.json` holds every row it left. The rows many devices share stand once. Each is read here, and then moved by
// the build of now. Not here: an answer stored as `Taken`, which that build read and never wrote, and a row or a part of a
// log that reads in no build.

import { mock, test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import { core } from "./core"
import { fakeIndexedDB, type Fake } from "./fakeidb"
import { hex } from "../src/prodrome/hash"
import idb from "../src/app/idb"
import decisions from "../src/stores/decisions"
import type device from "../src/prosopon/device"
import inboxmoves from "../src/stores/inboxmoves"
import inboxthread from "../src/stores/inboxthread"
import { REPLICA } from "../src/stores/objects"
import type { OwnTap, TapStanding } from "../src/wire/generated/core"
import type { Root, Thing } from "../src/wire/generated/prosopon"
import { OPENING } from "./held"
import { decoded, encoded } from "./rows"

type Row = readonly [database: string, store: string, key: string, value: unknown]
const recorded = JSON.parse(readFileSync("web/test/v15/inbox.json", "utf8")) as {
  readonly rows: readonly Row[]
  readonly cases: Record<string, { readonly shares: readonly number[]; readonly rows: readonly Row[] }>
}

// The clock that build answered at, which stands still: a retry of an absent box would keep the process alive.
const AT = Date.parse("2026-09-03T08:00:00Z")
Date.now = () => AT
mock.timers.enable({ apis: ["setTimeout"] })

// The box is away, so a device says what it holds and nothing it is told.
Object.assign(globalThis, { fetch: async (): Promise<Response> => new Response("", { status: 503 }) })

const JOURNAL: idb.Db = { ...decisions.DATABASE, store: decisions.ANSWERS }

// A device holding the rows recorded of `name`.
const held = async (name: string): Promise<Fake> => {
  const device = fakeIndexedDB()
  const c = recorded.cases[name]
  assert.ok(c)
  for (const [database, store, key, value] of [...c.shares.map(n => recorded.rows[n]!), ...c.rows]) {
    // The journal's answers stand where its last upgrade put them.
    const at = database === REPLICA.name ? { ...REPLICA, store } : JOURNAL
    await idb.within(at, "readwrite", async s => void s.put(decoded(value), key))
  }
  return device
}

// What the device stored of the tap, oldest first: how many objects the journal's row names, or that the row is gone; and
// each answer its replica holds, read off the bytes beside the tap's signature, or beside its name where its words are gone.
const ANSWERS = ["Unsent", "Refused", "Taken", "LetGo", "TakenAt", "Over", "Again"] as const
type Stored = { readonly made: number | "Gone"; readonly answers: readonly string[] }
const inHex = (text: string): string => hex(new TextEncoder().encode(text))
const NAME = "4d66322c41f4acc6b024e7c6c97d3d4a32bfb05bcf6513928b75136b581258b4"
const ANSWERED = new RegExp(`(?:${inHex("Signed(")}(?:..)*?${inHex("')")}|${NAME}000000)(..)`, "g")
const STARTED_OVER = '{"$bytes":"0400000003'
const stored = (device: Fake): Stored => {
  const [row] = [...device.rows(JOURNAL.name, JOURNAL.store).values()] as readonly { readonly spelled: readonly unknown[] }[]
  const parts = [...device.rows(REPLICA.name, REPLICA.store)].filter(([key]) => key.startsWith("inbox/")).sort(([a], [b]) => (a < b ? -1 : 1))
  return {
    made: row?.spelled.length ?? "Gone",
    answers: parts.flatMap(([, value]) => {
      const print = JSON.stringify(encoded(value))
      return [...print.matchAll(ANSWERED)].map(m => (print.startsWith(STARTED_OVER) ? "over with " : "") + ANSWERS[parseInt(m[1]!, 16)])
    }),
  }
}

const kept = (made: Stored["made"], ...answers: readonly string[]): Stored => ({ made, answers })

const CASES: Readonly<Record<string, Stored>> = {
  // An answer with no object yet: the inbox was not here, its content was not, its Undo runs, or the box has not named the
  // chains a vouch speaks of.
  unspelled: kept(0),
  "unspelled-tried": kept(0),
  held: kept(0),
  vouch: kept(0),
  // An object the journal names and the store does not hold, since the disk was full: it is made again.
  lost: kept(1),
  // An object made, which the box has not answered: a yes, a no, and one in a whole snapshot.
  unsent: kept(1, "Unsent"),
  "unsent-no": kept(1, "Unsent"),
  "unsent-whole": kept(1, "Unsent"),
  // The box began its inbox again: without the card; with the card and without the tap; after a pull had brought a tap whose
  // own answer was lost; after the box had answered; and that one in a whole snapshot. Of the last three that build says
  // nothing: the device holds the tap as one the box took, and the box draws the card open.
  "let-go": kept(1, "Unsent", "LetGo", "Unsent"),
  "started-over": kept(1, "Unsent"),
  "started-over-proven": kept("Gone", "Unsent", "over with TakenAt"),
  "started-over-taken": kept("Gone", "Unsent", "TakenAt"),
  over: kept("Gone", "Over"),
  taken: kept("Gone", "Unsent", "TakenAt"),
  // Refused for good, and given again within the second, which is the same object in its second turn.
  again: kept(1, "Unsent", "Refused", "Again"),
  "refused-final": kept(1, "Unsent", "Refused"),
  "refused-trust": kept(1, "Unsent", "Refused"),
  "refused-later": kept(1, "Unsent", "Refused"),
  "refused-outdated": kept(1, "Unsent", "Refused"),
}

test("every device recorded is read", () => assert.deepEqual(Object.keys(recorded.cases).sort(), Object.keys(CASES).sort()))

for (const [name, c] of Object.entries(CASES))
  test(`a tap that v2.2.47 kept is read as it was stored: ${name}`, async () => assert.deepEqual(stored(await held(name)), c))

// What becomes of the answer once the new build opened: where it stands in the store of now, what the person is told of it,
// and how many answers the journal still keeps.
type Outcome = { readonly stands: readonly TapStanding[]; readonly said: readonly string[]; readonly waits: number }
const stands = (...stands: readonly TapStanding[]): Outcome => ({ stands, said: [], waits: 0 })
const SENDING = stands({ type: "Sending" })
const REFUSED = (why: string): Outcome => stands({ type: "Refused", why })

const OUTCOMES: Readonly<Record<string, Outcome>> = {
  unspelled: SENDING,
  "unspelled-tried": SENDING,
  held: stands({ type: "Kept" }),
  vouch: SENDING,
  lost: SENDING,
  unsent: SENDING,
  "unsent-no": SENDING,
  "unsent-whole": SENDING,
  "let-go": SENDING,
  "started-over": SENDING,
  again: SENDING,
  "refused-later": SENDING,
  // The device asks the box again, so its trust is asked for again.
  "refused-trust": SENDING,
  "refused-final": REFUSED("the card is settled"),
  "refused-outdated": REFUSED("it is written by an older page"),
  // The box says that it has it, once it is given it again.
  taken: SENDING,
  // The box says that the card is open, and it is the one that performs.
  "started-over-proven": stands(),
  "started-over-taken": stands(),
  over: stands(),
}

const MAIL = "pe0202384e0620cf052da2283f47c43c8"
const PUBLIC = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
type Signs = Parameters<typeof inboxthread.flags>[1]
// The shelf is told the name of the key alone.
const SIGNS = { type: "Signs", key: { public: PUBLIC } } as Signs

// A store of the device that keeps in memory.
const memory = () => {
  const things: Thing[] = []
  const keep = async (roots: readonly Root[]): Promise<"Kept"> => {
    things.push(...roots.flatMap(({ thing, rests }) => [thing, ...rests]).map(one => one.thing))
    return "Kept"
  }
  return { things, kept: { keep } as Parameters<typeof inboxmoves.answers>[1] }
}

// What the box brings of the card, where the device had it not.
const card = async (): Promise<readonly Thing[]> => {
  const { things, kept } = memory()
  await held("held")
  await inboxmoves.log(core, kept, assert.fail)
  return things
}

// Opens the build of now on the device beside what the box brings, and gives what it then keeps.
const opened = async (box: readonly Thing[], vouch: inboxmoves.Vouch): Promise<Outcome & { readonly things: readonly Thing[] }> => {
  const { things, kept } = memory()
  const said: string[] = []
  const say = (why: string): void => void said.push(why)
  const program = () => {
    const has = { type: "Lasting", things: [...new Set([...box, ...things])] } satisfies device.T["held"]
    const store = core.inbox_kept(JSON.stringify(has)) ?? OPENING.store
    return new core.InboxThread(inboxthread.flags("ada", SIGNS, { root: OPENING.root, store }, has))
  }
  await inboxmoves.log(core, kept, say)
  const before = program()
  const moves = await inboxmoves.answers(before, kept, vouch, say)
  moves.level()
  await moves.over
  before.free()
  const after = program()
  const taps = JSON.parse(after.taps()) as readonly OwnTap[]
  after.free()
  const waits = await idb.within(JOURNAL, "readonly", s => idb.done(s.count()))
  return { stands: taps.map(tap => tap.standing), said, waits, things }
}

const vouches: inboxmoves.Vouch = async () => ({ key: OPENING.root, signature: "ab".repeat(64) })

test("every device recorded is moved", () => assert.deepEqual(Object.keys(OUTCOMES).sort(), Object.keys(CASES).sort()))

for (const [name, outcome] of Object.entries(OUTCOMES))
  test(`a tap that v2.2.47 kept is moved once and for all: ${name}`, async () => {
    const box = await card()
    const device = await held(name)
    const { things, ...was } = await opened(box, vouches)
    assert.deepEqual(was, outcome)
    assert.deepEqual([...device.rows(REPLICA.name, REPLICA.store).keys()].filter(key => key.includes("inbox")), [])
    const { things: more, ...again } = await opened([...box, ...things], vouches)
    assert.deepEqual([more, again], [[], outcome])
  })

test("an answer to a card that the box no longer has is told of and let go", async () => {
  await held("unspelled")
  const gone = "p" + "0".repeat(32)
  await idb.within(JOURNAL, "readwrite", async s => {
    const [[key], [row]] = await Promise.all([idb.done(s.getAllKeys()), idb.done(s.getAll())])
    s.put({ ...row, decision: row.decision.replace(MAIL, gone) }, key!)
  })
  const { things: _, ...outcome } = await opened([], vouches)
  assert.deepEqual(outcome, { stands: [], said: ["this phone kept an answer to a card that is gone"], waits: 0 })
})

test("an answer that no key here can vouch for waits, and says so", async () => {
  const box = await card()
  await held("vouch")
  const { things: _, ...outcome } = await opened(box, () => Promise.reject(new Error("no chain is here")))
  assert.deepEqual(outcome, { stands: [], said: ["Your answers move to the new version when the box is in reach."], waits: 1 })
})
