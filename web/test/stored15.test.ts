// The taps a device kept as v2.2.47 stored them, one device for each state a tap could stop in: that build's worker
// answered a tap over the fake database, against a box that took it, refused it, began its inbox over or was away, and
// `v15/inbox.json` holds every row it left. The rows many devices share stand once. Each is read here, so a build that stores a tap another way has the old ones to move. Not here: an answer stored as
// `Taken`, which that build read and never wrote, and a row or a part of a log that reads in no build.

import { mock, test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

import { fakeIndexedDB, type Fake } from "./fakeidb"
import { hex } from "../src/prodrome/hash"
import idb from "../src/app/idb"
import decisions from "../src/stores/decisions"
import { REPLICA } from "../src/stores/objects"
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

// A device holding the rows recorded of `name`.
const held = async (name: string): Promise<Fake> => {
  const device = fakeIndexedDB()
  const c = recorded.cases[name]
  assert.ok(c)
  for (const [database, store, key, value] of [...c.shares.map(n => recorded.rows[n]!), ...c.rows]) {
    const db = database === REPLICA.name ? REPLICA : decisions.DATABASE
    await idb.within({ ...db, store }, "readwrite", async s => void s.put(decoded(value), key))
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
  const [row] = [...device.rows(decisions.DATABASE.name, decisions.DATABASE.store).values()] as readonly { readonly spelled: readonly unknown[] }[]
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
