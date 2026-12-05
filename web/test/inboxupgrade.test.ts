// A device that kept the inbox as whole objects (the form before the skeleton) loses nothing to this build: its copy is
// kept aside, whole, with any write in it the box has not taken, and the inbox is pulled as a skeleton from nothing.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { createRequire } from "node:module"

import { fakeIndexedDB } from "./fakeidb"
import idb from "../src/app/idb"
import { REPLICA } from "../src/stores/objects"
import type { Core, ObjectStore } from "../src/stores/core"
import inboxsync from "../src/stores/inboxsync"
import replicalog from "../src/prodrome/replicalog"
import { storeOf } from "./held"

const built = process.env["SUZATARY_PRODROME_WASM"]
if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
const core = createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core

const genesis = (label: string): { hash: string; literal: string } => {
  const literal = `Genesis(label='${label}', nonce='${"0".repeat(32)}')`
  return { hash: createHash("sha256").update(literal, "utf8").digest("hex"), literal }
}

// A store of the form the inbox had, holding one write of this tab that the box has not taken: what an earlier build
// kept of its own writes. Its snapshot, and the name of the write.
const withUnsent = (): { readonly snapshot: Uint8Array; readonly unsent: string } => {
  const members: ObjectStore = storeOf(new core.Memberships(), [genesis("topics")])
  const aliases = storeOf(new core.TopicAliases(), [genesis("topic-aliases")])
  const reading = new core.TopicReading(members, aliases)
  const [event] = JSON.parse(reading.plan(JSON.stringify({ type: "Add", target: "round:c0/0", topic: "travel" }), "2026-11-14T08:00:00", "ada")) as string[]
  const made = JSON.parse(members.append(JSON.stringify([event]))) as { hash: string; literal: string }[]
  members.apply(members.writing(JSON.stringify(made.map(o => o.literal))))
  const unsent = (JSON.parse(members.unsent()) as { hash: string }[][]).flat()
  assert.equal(unsent.length, 1, "the earlier form holds one write the box has not taken")
  return { snapshot: members.snapshot(), unsent: unsent[0]!.hash }
}

const silent = new Response(JSON.stringify({ heads: { are: "held" }, geneses: [], epoch: 1, nodes: [], since: "Known", frontier: { digest: "0".repeat(64), count: 0 }, rest: 0, size: 0, weight: 0 }), {
  status: 200,
  headers: { "content-type": "application/json" },
})
Object.assign(globalThis, {
  fetch: async (input: string | URL): Promise<Response> => {
    const url = new URL(String(input), "http://box")
    return url.pathname === "/api/stores/inbox/skeleton" ? silent.clone() : new Response("", { status: 503 })
  },
})

test("the inbox kept as whole objects is set aside whole, with its unsent write, and the skeleton is pulled from nothing", async () => {
  const fake = fakeIndexedDB()
  await idb.within(REPLICA, "readonly", () => Promise.resolve())
  const earlier = withUnsent()
  await idb.within(REPLICA, "readwrite", s => idb.done(s.put({ through: 1, bytes: earlier.snapshot }, "inbox/snapshot")))
  assert.equal(core.inbox_form(earlier.snapshot), "Other", "the earlier form is another build's")

  const told: string[] = []
  const inbox = inboxsync.of(
    new core.Proposals(),
    { told: (reader, left) => void told.push(`${reader} ${JSON.stringify(left)}`), bars: () => {}, moved: () => {}, replaced: () => {}, sweep: () => Promise.resolve({ type: "Val", v: null }) },
    bytes => replicalog.formOf(core.inbox_form(bytes)),
    new core.Fetches(),
  )
  assert.equal(await inbox.engine.want(), true, "the pull ends whole")

  const rows = fake.rows("suzatary", "replica")
  const aside = [...rows.entries()].filter(([k]) => k.startsWith("aside/inbox/earlier/"))
  assert.equal(aside.length, 1, "one copy is set aside")
  const copy = (aside[0]![1] as { bytes: Uint8Array }).bytes
  assert.deepEqual(copy, earlier.snapshot, "the copy is the device's own, byte for byte")
  const back = new core.Memberships()
  back.load(copy, new Uint8Array())
  assert.deepEqual((JSON.parse(back.unsent()) as { hash: string }[][]).flat().map(o => o.hash), [earlier.unsent], "the write the box has not taken is in it")
  assert.equal(core.inbox_form((rows.get("inbox/snapshot") as { bytes: Uint8Array } | undefined)?.bytes ?? new Uint8Array()), "None", "no row of the earlier form stays where the inbox is read")
})
