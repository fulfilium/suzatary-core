/**
 * The conversations are read in a tab from `secretary-lines`, whose objects hold their words locked, with the keys the
 * pull hands over kept beside them (decision `lockedwords`). The device holds no word in the clear but its rendered
 * blocks, and an erasure leaves no key or block of it on the device, in a snapshot, a frame or a closed tab's late write.
 */

import assert from "node:assert/strict"

import { join } from "node:path"

import type { Recorded } from "./harness"
import { held, linesHeld, linesOf, rowsOf } from "./heldlines"
import { LANDED_ROW, PHONE, REPLICA_ROWS, SETTLED, openInbox, WORKER_MARKS, WORKER_QUESTIONS, WRITE_BASE, snapshotKept, streamAnswered, suite, converse, opened, PICTURES } from "./harness"

const app = await suite("lines")

// The browser lets go of every object it holds, once the last page's worker has closed the database: it waits where
// another page holds it.
const FORGOTTEN = `new Promise((ok, no) => { const r = indexedDB.deleteDatabase("suzatary"); r.onsuccess = () => ok(null); r.onerror = () => no(String(r.error)) })`

const pictureAway = (state: string): Promise<void> => app.page.screenshot(join(PICTURES, `phone-light-away-${state}.png`))

// The app opens its database as it starts, and a scene may be ready to write before it has: the write waits for the
// store, then writes, each within the wait budget.
const write = async (name: string, store: string, w: string): Promise<void> => {
  await app.page.waitFor(made(name, store))
  await app.page.evaluate(put(name, store, w))
}

/** The lines' skeleton as the box answers this login: its nodes' names and the keys they name, `{<name>: <hex>}`. */
const boxLines = `fetch("/api/stores/lines/skeleton").then((r) => r.json()).then((a) => ({ names: a.nodes.map((n) => n.hash), keys: a.keys }))`
type BoxLines = { readonly names: readonly string[]; readonly keys: Readonly<Record<string, string>> }

/** It never makes a database (the open's upgrade is aborted) and fails on a missing store, a blocked open or a throw, so a
 * scene never waits on a promise that cannot settle. */
const put = (name: string, store: string, write: string): string => `new Promise((done, fail) => {
  const r = indexedDB.open(${JSON.stringify(name)})
  r.onupgradeneeded = () => (r.transaction.abort(), fail("the database ${name} is not made yet"))
  r.onblocked = () => fail("opening the database ${name} is blocked")
  r.onerror = () => fail(String(r.error))
  r.onsuccess = () => {
    try {
      const tx = r.result.transaction(${JSON.stringify(store)}, "readwrite")
      tx.oncomplete = () => (r.result.close(), done(true))
      tx.onerror = () => fail(String(tx.error))
      tx.onabort = () => (r.result.close(), fail(String(tx.error)))
      ;(${write})(tx.objectStore(${JSON.stringify(store)}))
    } catch (e) {
      r.result.close()
      fail(String(e))
    }
  }
})`

/** Whether the app has made the store `store` of its database `name`: asked without making either. */
const made = (name: string, store: string): string =>
  `indexedDB.databases().then((all) => all.some((d) => d.name === ${JSON.stringify(name)}) && new Promise((ok) => {
    const r = indexedDB.open(${JSON.stringify(name)})
    r.onsuccess = () => { const has = r.result.objectStoreNames.contains(${JSON.stringify(store)}); r.result.close(); ok(has) }
    r.onerror = () => ok(false)
  }))`


/** Whether the device keeps a snapshot of the lines, and which of `hexes`, each bytes in hex, its snapshot or a frame holds. */
const replicaHolds = (hexes: readonly string[]): string =>
  `${REPLICA_ROWS}.then((rows) => ({ kept: rows.some(([k]) => k === "lines/snapshot"), holds: ${JSON.stringify(hexes)}.filter((h) => rows.some(([, v]) => v.includes(h))) }))`
type Holds = { readonly kept: boolean; readonly holds: readonly string[] }
// The bytes of the keys `names` name: what the device must not hold once a key is let go.
const keyBytes = (keys: Readonly<Record<string, string>>, names: readonly string[]): string[] => names.flatMap((name) => keys[name] ?? [])

const said = (who: string): string =>
  `[...document.querySelectorAll(".turns .turn-${who} .turntext")].map((t) => t.textContent).join("\\n")`

app.scene("a conversation is read from the lines, its keys held beside its objects", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "give me a rendered answer")
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  const lines = await app.page.evaluate<BoxLines>(boxLines)
  assert.ok(Object.values(lines.keys).every((hex) => /^[0-9a-f]{64}$/.test(hex)), "each key its 32 bytes")
  // The core's frames hold the skeleton and the keys, each key's bytes among them.
  await app.page.waitFor(`${replicaHolds(Object.values(lines.keys))}.then((s) => s.holds.length === ${Object.keys(lines.keys).length})`, { timeout: 15000 })
  // The content the page read is kept by name beside the skeleton, each literal its words sealed.
  const kept = await app.page.evaluate<[string, string][]>(rowsOf("suzatary", "content"))
  // The inbox's content is kept in the same rows, by the names of its own skeleton.
  const inbox = await app.page.evaluate<string[]>(`fetch("/api/stores/inbox/skeleton").then((r) => r.json()).then((a) => a.nodes.map((n) => n.hash))`)
  // And each chain's, by the names of its own.
  const chains = await app.page.evaluate<string[]>(
    `Promise.all(["life", "suzatary", "roadmap"].map((c) => fetch("/api/" + c + "/skeleton").then((r) => (r.ok ? r.json() : { nodes: [] })))).then((as) => as.flatMap((a) => a.nodes.map((n) => n.hash)))`,
  )
  assert.ok(kept.length > 0 && kept.every(([name]) => lines.names.includes(name) || inbox.includes(name) || chains.includes(name)), "the content of nodes a skeleton names")
  assert.ok(kept.some(([name]) => lines.names.includes(name)), "the lines' content is among it")
  // Rendered blocks are the words by design; every other store holds them sealed.
  const device = await app.page.evaluate<string>(held("suzatary", ["blocks"]))
  assert.ok(!device.includes("compiled to HTML"), "nothing the device keeps but the rendered blocks holds the words in the clear")
  assert.ok(!device.includes("give me a rendered answer"))
  assert.equal(await app.page.evaluate<string>(held("suzatary")).then((all) => all.includes("objects:store/conversations")), false, "no row of the old store")
})

app.scene("Erase draws a turn by its shape and the device forgets the blocks its words rendered", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  // Words said nowhere else: a block is kept while any held key opens the words it renders.
  await converse(app.page, WRITE_BASE, "give me an answer to erase")
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  await app.page.waitFor(`${held("suzatary")}.then((all) => all.includes("then erased"))`, { timeout: 15000 })
  const keys = (await app.page.evaluate<BoxLines>(boxLines)).keys
  await app.page.waitFor(`${replicaHolds(keyBytes(keys, Object.keys(keys)))}.then((s) => s.holds.length > 0)`, { timeout: 15000 })
  await app.page.click(".turn-model .turnmore > .prosopon-fold")
  await app.page.click(".turn-model .turnerase .act-erase")
  await app.page.waitFor(`document.querySelector(".turn-model .turnerase .act-erase.confirming") !== null`, { timeout: 5000 })
  // The list opens below the two buttons, so neither moves under a finger.
  const buttons = `JSON.stringify([...document.querySelectorAll(".turn-model .turnerase .act")].map((b) => { const r = b.getBoundingClientRect(); return [r.x + window.scrollX, r.y + window.scrollY, r.width, r.height]; }))`
  const before = await app.page.evaluate<string>(buttons)
  await app.page.click(".turn-model .eraselist > .prosopon-fold")
  await app.page.waitFor(`document.querySelector(".turn-model .eraselist .erasepart") !== null`, { timeout: 5000 })
  assert.equal(await app.page.evaluate<string>(buttons), before, "Erase and Keep stay where they were")
  assert.match(await app.page.evaluate<string>(`document.querySelector(".turn-model .eraselist").textContent`), /what they referred to stay/)
  await app.page.click(".turn-model .turnerase .act-erase.confirming")
  await app.page.waitFor(`document.querySelector(".turn-model.gone .turngone") !== null`, { timeout: 20000 })
  assert.match(await app.page.evaluate<string>(`document.querySelector(".turn-model.gone .turngone").textContent`), /^\[.+ erased these words\]$/)
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".turn-model.gone .answerblock, .turn-model.gone .turnreply, .turn-model.gone .act-erase") === null`), true, "no words, no Reply, no Erase")
  assert.ok(!(await app.page.evaluate<string>(said("model"))).includes("then erased"))
  await app.page.waitFor(`${held("suzatary")}.then((all) => !all.includes("then erased"))`, { timeout: 15000 })
  assert.ok(!(await app.page.evaluate<string>(held("suzatary"))).includes("then erased"), "nothing the device holds says it")
  const now = (await app.page.evaluate<BoxLines>(boxLines)).keys
  const erased = Object.keys(keys).filter((k) => !(k in now))
  assert.ok(erased.length > 0, "the erased answer's key went")
  // The purge compacts the log, so no snapshot or frame holds the key's bytes.
  await app.page.waitFor(`${replicaHolds(keyBytes(keys, erased))}.then((s) => s.holds.length === 0)`, { timeout: 15000 })
})

app.scene("a warm load answers the stream from the core's snapshot and the frames after it, and reads no row; a snapshot of another form is passed over", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "give me a rendered answer")
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  // Compacted once the lines are quiet (`linesync.QUIET_MS`).
  await app.page.waitFor(snapshotKept("lines"), { timeout: 60000 })
  const unrecord = await app.page.beforeEveryWorker(WORKER_QUESTIONS)
  const load = async (n: string): Promise<{ readonly answered: number; readonly marks: Readonly<Record<string, number>> }> => {
    await app.page.navigate(`${WRITE_BASE}/?${n}#/secretary`)
    await app.page.waitFor(`document.querySelector(".streamround") !== null`, { timeout: 20000 })
    const seen = await app.page.inWorker<Recorded[]>("prodromework", "self.__questions")
    return { answered: streamAnswered(seen), marks: await app.page.inWorker<Readonly<Record<string, number>>>("prodromework", WORKER_MARKS) }
  }
  try {
    const warm = await load("warm")
    const restored = warm.marks["lines restored"]
    assert.ok(restored !== undefined && restored < warm.answered, `the core was loaded before the stream was answered: ${JSON.stringify(warm.marks)}`)
    assert.equal(warm.marks["lines rows read"], undefined, "no row of the lines is read")
    assert.equal(await app.page.evaluate<boolean>(`${held("suzatary")}.then((all) => "lines" in JSON.parse(all) || "snapshots" in JSON.parse(all))`), false, "the device keeps no rows of the lines")
    // A snapshot of a form this build does not read: the log is dropped and the lines are taken again from the box.
    await write("suzatary", "replica", `(s) => s.put({ through: 0, bytes: new Uint8Array([9, 0, 0, 0]) }, "lines/snapshot")`)
    await load("other-form")
    await app.page.waitFor(`${REPLICA_ROWS}.then((rows) => !rows.some(([k, v]) => k === "lines/snapshot" && v === "09000000"))`, { timeout: 15000 })
  } finally {
    await unrecord()
  }
})

app.scene("a conversation the box opened after the device kept its snapshot draws on a warm load, across a build update too", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "give me a rendered answer")
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  // A conversation the box opens once the device kept its snapshot of the lines (`linesync.QUIET_MS`), while no page
  // of this device reads them: the Inbox pulls the inbox alone.
  const openedSince = async (n: string): Promise<string> => {
    await app.page.waitFor(snapshotKept("lines"), { timeout: 60000 })
    await app.page.navigate(`${WRITE_BASE}/?away${n}#/inbox`)
    await app.page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 })
    return app.page.evaluate<string>(opened(`Opened since ${n}`))
  }
  const drawn = async (id: string): Promise<void> => {
    await app.page.waitFor(`document.querySelector("#compose") !== null && document.querySelector(".pagetitle")?.textContent.includes("Opened since")`, { timeout: 20000 })
    assert.equal(await app.page.evaluate<boolean>(`document.body.textContent.includes("no conversation named")`), false, `${id} is drawn`)
  }
  const first = await openedSince("1")
  await app.page.navigate(`${WRITE_BASE}/?warm1#/secretary/${first}`)
  await drawn(first)
  const second = await openedSince("2")
  await app.page.navigate(`${WRITE_BASE}/?warm2#/secretary`)
  await app.page.waitFor(`document.querySelector(".streamround") !== null`, { timeout: 20000 })
  await app.page.evaluate(`void (location.hash = "#/secretary/${second}")`)
  await drawn(second)
  // Across a build update: a load the browser cannot answer from what it holds.
  const third = await openedSince("3")
  await app.page.navigate(`${WRITE_BASE}/?upgraded=1#/secretary/${third}`)
  await drawn(third)
})

app.scene("a conversation another tab landed draws from the device, with the box's lines held", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "give me a rendered answer")
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  const other = await app.tab()
  try {
    await other.navigate(`${WRITE_BASE}/?other#/secretary`)
    await other.waitFor(`document.querySelector(".streamround") !== null`, { timeout: 20000 })
    // This tab runs no app now, so only the other tab's worker can land what the box opens next.
    await app.page.navigate(`${WRITE_BASE}/api/about`)
    const held = await other.evaluate<number>(`${LANDED_ROW}.then((row) => row.nodes.length)`)
    const id = await other.evaluate<string>(opened("Opened in the other tab"))
    // A tab in the background draws nothing, so its worker's landing is waited for; a piece's frame alone lands nothing.
    await other.waitFor(`${LANDED_ROW}.then((row) => row.nodes.length > ${held})`, { timeout: 20000 })
    // This tab loads with the box's lines held, so it reads the conversation from what the other tab kept.
    const release = await app.page.holdRequests(["/api/stores/lines/skeleton"])
    try {
      await app.page.navigate(`${WRITE_BASE}/?mine#/secretary/${id}`)
      await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent.includes("Opened in the other tab") || document.body.textContent.includes("no conversation named")`, { timeout: 20000 })
      assert.equal(await app.page.evaluate<boolean>(`document.body.textContent.includes("no conversation named")`), false, "the conversation the other tab landed is drawn")
    } finally {
      await release()
    }
  } finally {
    await other.close()
  }
})

app.scene("forgetting a fact erases what it caused, and the tab's tap erases what it offers", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "remember that I take calls after ten")
  await app.page.waitFor(`document.querySelector(".receipt .act.forget") !== null`, { timeout: 20000 })
  await app.page.click(".receipt .act.forget")
  await app.page.waitFor(`document.querySelector(".receipt")?.dataset.state === "forgotten"`, { timeout: 20000 })
  await app.page.waitFor(`document.querySelector(".proposal-act-erase .act-erase") !== null`, { timeout: 20000 })
  await app.page.click(".proposal-act-erase .act-erase")
  await app.page.waitFor(`document.querySelector(".proposal-act-erase .act-erase.confirming") !== null`, { timeout: 5000 })
  const asked = await app.page.evaluate<string>(`document.querySelector(".proposal-act-erase .proposalconfirm").textContent`)
  assert.match(asked, /The box deletes the words/)
  await app.page.click(".proposal-act-erase .eraselist > .prosopon-fold")
  await app.page.waitFor(`document.querySelector(".proposal-act-erase .erasepart") !== null`, { timeout: 5000 })
  const listed = await app.page.evaluate<string>(`document.querySelector(".proposal-act-erase .eraselist").textContent`)
  assert.match(listed, /These stay:/)
  await app.page.click(".proposal-act-erase .act-erase.confirming")
  await app.page.waitFor(`document.querySelector(".turn-person.gone .turngone") !== null`, { timeout: 20000 })
  assert.ok(!(await app.page.evaluate<string>(said("person"))).includes("calls after ten"), "the turn that said it is erased")
  assert.ok(!(await app.page.evaluate<string>(said("model"))).includes("Noted."), "and the round's prose")
  await app.page.waitFor(`${held("suzatary")}.then((all) => !all.includes("calls after ten"))`, { timeout: 15000 })
})

app.scene("a key a closed tab left on the device is forgotten with the blocks it fed, by the next tab that reads the row", async () => {
  await app.resize(PHONE)
  await app.open(WRITE_BASE)
  await converse(app.page, WRITE_BASE, "give me a rendered answer")
  // This scene's own answer: a block an earlier scene's answer of the same words left on the device says nothing of it.
  await app.page.waitFor(`document.querySelector(".turn-model .answerblock") !== null`, { timeout: 20000 })
  await app.page.waitFor(`${held("suzatary")}.then((all) => all.includes("compiled to HTML"))`, { timeout: 20000 })
  // What a tab that is then closed keeps: its frames, the answer's key among them, and the blocks it rendered.
  const keys = (await app.page.evaluate<BoxLines>(boxLines)).keys
  await app.page.waitFor(`${replicaHolds(keyBytes(keys, Object.keys(keys)))}.then((s) => s.holds.length === ${Object.keys(keys).length})`, { timeout: 15000 })
  const frames = await app.page.evaluate<[string, string][]>(`${REPLICA_ROWS}.then((rows) => rows.filter(([k]) => k.startsWith("lines/log/")))`)
  const blocks = await app.page.evaluate<[string, unknown][]>(`${rowsOf("suzatary", "blocks")}.then((rows) => rows.filter(([, v]) => v.html.includes("compiled to HTML")))`)
  await app.page.click(".turn-model .turnmore > .prosopon-fold")
  await app.page.click(".turn-model .turnerase .act-erase")
  await app.page.click(".turn-model .turnerase .act-erase.confirming")
  await app.page.waitFor(`document.querySelector(".turn-model.gone .turngone") !== null`, { timeout: 20000 })
  await app.page.waitFor(`${held("suzatary")}.then((all) => !all.includes("compiled to HTML"))`, { timeout: 15000 })
  const now = (await app.page.evaluate<BoxLines>(boxLines)).keys
  const erased = Object.keys(keys).filter((k) => !(k in now))
  assert.ok(erased.length > 0, "the erased answer's key went")
  await app.page.waitFor(`${replicaHolds(keyBytes(keys, erased))}.then((s) => s.holds.length === 0)`, { timeout: 15000 })
  // The closed tab's late write lands, each block also under the name an older build gave it, which no purge here computes.
  assert.ok(frames.length > 0, "the closed tab had frames")
  await write("suzatary", "replica", `(s) => ${JSON.stringify(frames)}.forEach(([, hex], i) => s.put(new Uint8Array(hex.match(/../g).map((b) => parseInt(b, 16))), "lines/log/" + String(900000000000 + i)))`)
  assert.ok((await app.page.evaluate<Holds>(replicaHolds(keyBytes(keys, erased)))).holds.length > 0, "the key is back on the device")
  await write("suzatary", "blocks", `(s) => ${JSON.stringify(blocks)}.forEach(([, v]) => (s.put(v), s.put({ ...v, key: "older-answer " + v.key.split(" ")[1] })))`)
  assert.ok((await app.page.evaluate<string>(held("suzatary"))).includes("compiled to HTML"), "the blocks are back on the device")
  await app.page.navigate(`${WRITE_BASE}/?closed=1#/secretary/default`)
  await app.page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 })
  await app.page.waitFor(`${held("suzatary")}.then((all) => !all.includes("compiled to HTML"))`, { timeout: 20000 })
  await app.page.waitFor(`${replicaHolds(keyBytes(keys, erased))}.then((s) => s.holds.length === 0)`, { timeout: 20000 })
})

app.scene("the list draws and the badge is counted with no request for the lines, which are pulled when the secretary opens", async () => {
  // The popup reads the proposals from the inbox, which the boot may pull; the lines wait for a page that reads them.
  await app.resize(PHONE)
  // The lines' pulls, never their stream, which a capture would wait on forever.
  const LINES = ["/api/stores/lines/skeleton", "/api/stores/lines/content"]
  const ofLines = (url: string): boolean => LINES.some(l => url.includes(l))
  // From a blank page, so no request the last scene's page left in flight is counted.
  await app.page.navigate("about:blank")
  // A document of the origin that runs no app, so no connection of its own holds the device's database: its deletion
  // settles once the last page's worker has closed its, after the writes it had issued, and never before. The device
  // key lives in another database and stays, so the scenes after this one still sign as a trusted device.
  await app.page.navigate(`${WRITE_BASE}/api/waiting`)
  await app.page.evaluate(FORGOTTEN)
  // And with no HTTP cache, so no earlier scene's answer comes back as a 304 the capture cannot read.
  await app.page.cold(true)
  const booting = await app.page.captureNetwork([...LINES, "/api/stores/inbox/skeleton", "/api/waiting"])
  await app.open(WRITE_BASE)
  await app.page.waitFor(`performance.getEntriesByType("resource").some((e) => e.name.includes("/api/waiting"))`, { timeout: 15000 })
  const boot = await booting()
  assert.deepEqual(boot.filter(r => ofLines(r.url)).map(r => r.url), [], "the boot never pulls the lines' skeleton or content")
  // The lines are pulled by the core's worker, whose requests the page's own entries do not list: what it landed is read
  // from the device instead.
  assert.deepEqual(await app.page.evaluate<unknown[]>(REPLICA_ROWS), [], "and lands nothing of them")
  // The badge's count is the box's; an answer the tab already holds comes back as a 304, with no body.
  const counted = boot.filter(r => r.url.includes("/api/waiting"))
  assert.ok(counted.length > 0, "the badge is asked of the box")
  for (const r of counted.filter(r => r.responseBody !== "")) assert.equal(typeof (JSON.parse(r.responseBody) as { count: unknown }).count, "number")
  await app.page.evaluate(`void (location.hash = "#/secretary/default")`)
  await app.page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 })
  await app.page.waitFor(`${REPLICA_ROWS}.then((rows) => rows.length > 0)`, { timeout: 20000 })
  await app.page.waitFor(`document.querySelector(".chats .placeholder") === null`, { timeout: 15000 })
  await app.page.waitFor(`${rowsOf("suzatary", "content")}.then((rows) => rows.length > 0)`, { timeout: 15000 })
  await app.page.cold(false)
})

app.scene("a conversation the device prefetched reads with no network, and one it lacks says so", async () => {
  await app.resize(PHONE)
  // The core's worker prefetches and reads the lines, so it is attached as the page is.
  await app.page.attachWorkers()
  await app.open(WRITE_BASE)
  const kept = await converse(app.page, WRITE_BASE, "the prefetched one")
  const lacked = await converse(app.page, WRITE_BASE, "the one this device lacks")
  await app.page.waitFor(`document.querySelector(".turns .turn-person") !== null`, { timeout: 15000 })
  // No content on the device, and a new load that opens the second conversation alone: the first's lines come by
  // prefetch or not at all.
  await write("suzatary", "content", `(s) => s.clear()`)
  await app.page.navigate(`${WRITE_BASE}/?prefetch=1#/secretary/${lacked}`)
  await app.page.waitFor(`document.querySelector(".turns .turn-person") !== null`, { timeout: 15000 })
  // Every line of both conversations on the device: the content store holds each node the skeleton names for them.
  await app.page.waitFor(linesHeld([kept, lacked]), { timeout: 20000 })
  // The device keeps each line it wrote as content alone once the box took it and its keys landed: its own record of
  // one is let go then, so content is what a device that did not prefetch the second lacks.
  await app.page.waitFor(
    `${rowsOf("suzatary", "chain")}.then((rows) => (rows.find(([k]) => k === "objects:own/lines")?.[1].records ?? []).every((r) => r.answer?.TakenAt === undefined))`,
    { timeout: 20000 },
  )
  // A device that did not prefetch the second: its lines' content gone, its skeleton kept.
  const dropped = await app.page.evaluate<string[]>(linesOf([lacked]))
  await write("suzatary", "content", `(s) => ${JSON.stringify(dropped)}.forEach((h) => s.delete(h))`)
  await app.page.failRequests(["/api/", "/events"])
  try {
    await app.page.navigate(`${WRITE_BASE}/?offline=1#/secretary/${kept}`)
    await app.page.waitFor(`[...document.querySelectorAll(".turns .turn-person .turntext")].some((t) => t.textContent.includes("the prefetched one"))`, { timeout: 15000 })
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".transcriptcontent .nothere").hidden`), true, "the prefetched conversation reads whole")
    await app.page.evaluate(`void (location.hash = "#/secretary/${lacked}")`)
    await app.page.waitFor(`document.querySelector(".transcriptcontent .nothere")?.hidden === false`, { timeout: 15000 })
    assert.match(
      await app.page.evaluate<string>(`document.querySelector(".transcriptcontent .nothere").textContent`),
      new RegExp(`^Not on this device yet: ${dropped.length} lines? of this conversation \\(`),
    )
    await pictureAway("4-lacking")
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".turns .turn-person") === null`), true, "never an empty conversation drawn as read")
  } finally {
    await app.page.resumeRequests()
  }
})

const NOTHERE = `document.querySelector(".transcriptcontent .nothere")`
const ASKED = `[...document.querySelectorAll(".turns .turn-person .turntext")].map((t) => t.textContent)`

app.scene("a conversation this device does not hold says so with no box, and shows its lines when the box is back", async () => {
  await app.resize(PHONE)
  await app.page.attachWorkers()
  await app.open(WRITE_BASE)
  const id = await converse(app.page, WRITE_BASE, "the one that stays on the box")
  await app.page.waitFor(`document.querySelector(".turns .turn-model") !== null`, { timeout: 20000 })
  // A device that holds nothing of it: its database is deleted from a document that runs no app.
  await app.page.navigate(`${WRITE_BASE}/api/waiting`)
  await app.page.evaluate(FORGOTTEN)
  await app.page.failRequests(["/api/", "/events"])
  try {
    await app.page.navigate(`${WRITE_BASE}/?away=1#/secretary/${id}`)
    // The placeholder fades in after a delay: pictured once it is drawn.
    await app.page.waitFor(`[...document.querySelectorAll(".transcriptcontent .placeholder")].some((p) => getComputedStyle(p).opacity === "1")`, { timeout: 15000 })
    await pictureAway("1-on-its-way")
    await app.page.waitFor(`${NOTHERE}?.hidden === false`, { timeout: 30000 })
    assert.equal(await app.page.evaluate<string>(`${NOTHERE}.textContent`), "This conversation is not on this device. It comes when the box is back.")
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".transcriptcontent .placeholder") === null`), true, "nothing is drawn as on its way")
    await pictureAway("2-offline")
    await app.page.evaluate(`void (window.stayed = true)`)
  } finally {
    await app.page.resumeRequests()
  }
  await app.page.evaluate(`void window.dispatchEvent(new Event("online"))`)
  await app.page.waitFor(`${ASKED}.includes("the one that stays on the box")`, { timeout: 60000 })
  assert.equal(await app.page.evaluate<boolean>(`window.stayed === true && ${NOTHERE}.hidden`), true, "with no reload")
  await pictureAway("3-back")
})

// The lines' content is held at the box, so the sync line stands while it is read.
app.scene("a store's sync is drawn as a neutral pie, named in words", async () => {
  await app.open(WRITE_BASE)
  await write("suzatary", "replica", `(s) => s.clear()`)
  await write("suzatary", "content", `(s) => s.clear()`)
  await app.page.cold(true)
  await app.page.navigate("about:blank")
  const release = await app.page.holdRequests(["/api/stores/lines/content"])
  try {
    await app.open(WRITE_BASE)
    await app.page.evaluate(`void (location.hash = "#/secretary/default")`)
    await app.page.untilHeld()
    // Another store may be the one said first; this one is said once it is alone.
    const line = `[...document.querySelectorAll("#syncing .syncline")].find((l) => l.textContent.startsWith("Syncing conversations"))`
    await app.page.waitFor(`${line}?.querySelector("svg.pie") != null`, { timeout: 15000 })
    const [role, name, kind, words, bars] = await app.page.evaluate<[string, string, string, string, number]>(
      `(() => {
         const l = ${line}
         const p = l.querySelector("svg.pie")
         return [p.getAttribute("role"), p.getAttribute("aria-label"), p.getAttribute("class"), l.textContent, document.querySelectorAll("progress").length]
       })()`,
    )
    assert.equal(role, "img")
    assert.match(name, /^\d+% synced$/, "the pie is named by its fraction in words")
    assert.equal(kind, "pie pieneutral", "progress wears the neutral accent, never the fulfillment scale")
    assert.match(words, /^Syncing conversations · /)
    assert.equal(bars, 0, "no fraction is drawn as a bar")
  } finally {
    await release()
    await app.page.cold(false)
  }
  await app.page.waitFor(`document.getElementById("syncing").hidden`, { timeout: 15000 })
})

// A todo store is held until a card is drawn, then its content, so each part of its sync is looked at.
app.scene("a sync that begins under a drawn page moves nothing on it", async () => {
  await app.open(WRITE_BASE)
  await write("suzatary", "replica", `(s) => s.clear()`)
  await write("suzatary", "content", `(s) => s.clear()`)
  await app.page.cold(true)
  await app.page.navigate("about:blank")
  const release = await app.page.holdRequests(["/api/suzatary/skeleton"])
  const says = (hidden: boolean): string => `document.getElementById("syncing").hidden === ${String(hidden)}`
  const top = async (): Promise<number> => {
    await app.page.evaluate(SETTLED)
    return app.page.evaluate<number>(`document.querySelector(".inboxpage .proposal").getBoundingClientRect().top`)
  }
  try {
    await openInbox(app.page, WRITE_BASE)
    await app.page.waitFor(`document.querySelector(".inboxpage .proposal") !== null && ${says(true)}`, { timeout: 15000 })
    const before = await top()
    await release(["/api/suzatary/content"])
    await app.page.waitFor(says(false), { timeout: 15000 })
    assert.equal(await top(), before, "the first card stands where it stood while the sync is said")
    await release()
    await app.page.waitFor(says(true), { timeout: 15000 })
    assert.equal(await top(), before, "and once it is done")
  } finally {
    await release()
    await app.page.cold(false)
  }
})
