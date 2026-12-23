/**
 * The page's side of the chains, which the core's worker holds (`chainsync`): the fold on screen read from the worker's
 * answer, the box's fold beside it, and every act and exchange asked of the worker. The page holds no copy of a chain:
 * what it shows of one is an answer, and what it knows of the box's heads is what the worker last said.
 */

import type { FoldPayload, Order } from "../wire/generated/wire"
import type { Held, Revision, UnsentRead } from "../wire/generated/pages"
import type { At } from "../wire/generated/viewtree"
import writes from "../prosopon/writes"
import primed from "../app/primed"
import lease from "../app/lease"
import { cacheKey, fits, parseFold, printFold } from "../app/cache"
import app from "../app/app"
import type { Standing } from "./core"
import remote from "./remote"
import type questions from "./questions"
import lanes from "../prodrome/lanes"
import signer from "./signer"
import type device from "../app/device"
import richkeep from "../app/richkeep"
import kv from "../app/kv"
import heads from "../prodrome/heads"
import excluded from "./excluded"
import { told } from "./said"
import time from "../app/time"
import onscreen, { store } from "../app/store"
import loaded from "../pages/loaded"
import serial from "../algebra/serial"
import folds from "./folds"
import sources from "../algebra/source"

/** The box's last fold, kept on the device and dated, for the first paint of the next visit. */
function keep(payload: FoldPayload, fetchedAt: number): void {
  const printed = printFold({ at: payload.at, fetchedAt, entries: payload.entries })
  // A fold too big is not kept, rather than evicting the reader's remembered filter for it.
  if (fits(printed)) kv.local.set(cacheKey(), printed)
}

/** What a question of the shell's lane about the chains waits for before it is sent. */
let shellAfter: Promise<void> = Promise.resolve()

/** Said once by the shell: its questions about the chains wait until the first page has drawn. */
export function shellAsksAfter(after: Promise<void>): void {
  shellAfter = after
}

const turnOf = (lane: lanes.Lane): Promise<void> => (lane === "Shell" ? shellAfter : Promise.resolve())

/** The chains the box serves, the open one first where it serves it not: what the worker holds. */
const served = (): readonly string[] => {
  const { chain, served } = app.now()
  return served.includes(chain) ? served : [chain, ...served]
}

let toldServed = ""

/** `q` asked of the worker in `lane`, behind the chains served as the tab knows them now. */
export async function ask<K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> {
  await turnOf(lane)
  const names = served()
  const key = JSON.stringify(names)
  // In the first lane, so the worker takes it before any question asked after it.
  if (key !== toldServed) {
    toldServed = key
    void remote.ask({ type: "Served", chains: names }, lanes.FIRST)
  }
  return remote.ask(q, lane)
}

type Heard = { readonly chain: string; readonly box: ReadonlyMap<string, heads.Heads | null> }
const heard = sources.create<Heard, { readonly chain: string; readonly box: readonly string[] | null }>(
  { chain: "", box: new Map() },
  (h, e) => ({ chain: e.chain, box: new Map([...h.box, [e.chain, e.box === null ? null : heads.of(e.box)]]) }),
)

/** Said by the worker: a reading of `chain` moved, and the heads the box last said of it. */
export function heardChain(chain: string, box: readonly string[] | null): void {
  heard.dispatch({ chain, box })
}

/** Wakes when a reading of the open chain moves. */
export function watchReplica(listener: () => void): () => void {
  return heard.subscribe(h => {
    if (h.chain === app.now().chain) listener()
  })
}

/** Wakes when a reading of another chain moves, so a reading that links into it reprices. */
export function watchOthers(listener: () => void): () => void {
  return heard.subscribe(h => {
    if (h.chain !== app.now().chain) listener()
  })
}

const NONE: UnsentRead = { todos: {}, acts: [], refused: [], stranded: 0, losses: [], waiting: 0 }
// `named` is this tab's writes known before the store was read: it only grows, so it held them, and those it lists as waiting.
// The state a store was read at: a write that neither waits nor was refused is one the box took.
const writesAt = (named: readonly string[], waiting: string[], refused: string[]): At => ({ read: { tab: [...named, ...waiting] }, waiting, refused })
const writesIn = (named: readonly string[], u: UnsentRead): At => writesAt(named, u.acts.map(a => a.name), u.refused.map(r => r.name))

type UnsentAt = { readonly read: UnsentRead; readonly writes: At }
const NOTHING: UnsentAt = { read: NONE, writes: writesIn([], NONE) }
const unsentNow = sources.create<UnsentAt, UnsentAt>(NOTHING, (_, u) => u)

/** The open chain's unsent writes as the worker last read them. */
export const unsent = (): UnsentRead => unsentNow.state().read
export const unsentAt = (): At => unsentNow.state().writes
export const watchUnsent = (listener: () => void): (() => void) => unsentNow.subscribe(() => listener())

const readUnsent = serial.of(async (): Promise<void> => {
  const chain = app.now().chain
  const named = writes.recent()
  const u = await ask({ type: "Unsent", chain }, "Shell")
  if (app.now().chain !== chain) return
  unsentNow.dispatch({ read: u, writes: writesIn(named, u) })
  void ask({
    type: "Told",
    reader: `stranded/${chain}`,
    left: excluded.told(excluded.NONE, [], u.stranded === 0 ? [] : [{
      type: "Word",
      chain,
      why: `${u.stranded} unsent ${u.stranded === 1 ? "act was" : "acts were"} written in a store the box no longer serves; kept on this device, and sent if it serves it again, unless this replica is reset`,
    }]),
  }, "Shell")
})

/** How many acts and lines this device holds that the box has not taken, over everything it keeps. */
export const owed = (): Promise<number> => ask({ type: "Owed" }, "Shell")

const lateNow = sources.create<readonly string[], readonly string[]>([], (_, l) => l)

/** The acts and lines the shell's outbox has said are still on their way. */
export const late = (): readonly string[] => lateNow.state()
export const watchLate = (listener: () => void): (() => void) => lateNow.subscribe(() => listener())
export const saidLate = (keys: readonly string[]): void => lateNow.dispatch(keys)

// As `writesIn`, over every replica: what the box has not had its last word on waits, what it or this device refused is ended.
const heldIn = (named: readonly string[], held: readonly Held[]): At => {
  const over = (h: Held): boolean => h.standing.type === "Refused" || h.standing.type === "Unmade"
  return writesAt(named, held.filter(h => !over(h)).map(h => h.name), held.filter(over).map(h => h.name))
}

type HeldAt = { readonly held: readonly Held[]; readonly writes: At }
const heldNow = sources.create<HeldAt, HeldAt>({ held: [], writes: heldIn([], []) }, (_, h) => h)

/** Every write the device holds that the box has not taken or has refused, in every replica, as the worker last read them. */
export const heldWrites = (): readonly Held[] => heldNow.state().held
export const heldAt = (): At => heldNow.state().writes
export const watchHeld = (listener: () => void): (() => void) => heldNow.subscribe(() => listener())

/** Reads the held set again: after any move of a chain or a store. */
export const readHeld = serial.of(async (): Promise<void> => {
  const named = writes.recent()
  const held = await ask({ type: "Held" }, "Shell")
  heldNow.dispatch({ held, writes: heldIn(named, held) })
})

/** A switch of chain: what was read of the previous one is dropped; the fold resets to an unloaded page. */
export function forgetChainReplica(): void {
  unsentNow.dispatch(NOTHING)
  store.dispatch({ type: "Reset" })
}

/**
 * Each chain the box serves, with its heads as this tab last heard them from the box, `null` for never: the open chain's
 * from its stream, which hears a move before any pull does, and each other's as the worker last said.
 */
export function boxHeads(): folds.Known {
  const open = app.now().chain
  const streamed = app.now().stream.heads
  const said = heard.state().box
  return new Map(served().map(name => [name, name !== open ? (said.get(name) ?? null) : streamed.length === 0 ? null : heads.of(streamed)]))
}

/** The box's fold of `chain`, fetched and checked by the worker, which answers the box's text for the page to parse once. */
async function fetchFold(chain: string): Promise<FoldPayload> {
  const answer = await ask({ type: "Fold", chain, early: await primed.body(primed.fold(chain)) }, "Page")
  lease.heard()
  return JSON.parse(new TextDecoder().decode(answer.bytes))
}

/** The box's fold of a chain, one per chain while nothing it read has moved. */
export const boxFolds: folds.Cache = folds.cache(boxHeads, folds.keyOf, folds.untilOf, fetchFold, time.now)

async function shown(done: questions.Acted, chain: string): Promise<void> {
  done.wrote.forEach(writes.wrote)
  if (done.listed.type === "Read") await showFold(done.listed, chain, writes.recent())
}

/**
 * `event` sealed by the worker as this tab's act onto the open chain, kept, and handed over behind the answer; the fold
 * it answers is shown at once, and with no network the act simply stays unsent.
 */
export async function appendAct(event: string): Promise<void> {
  const actor = app.actor(app.now())
  if (actor === null) throw new Error("this device only reads, so it acts on nothing")
  const chain = app.now().chain
  const done = await ask({ type: "Act", chain, event, at: time.moment(), actor }, "Page")
  return shown(done, chain)
}

/** The core spells how `how` revises todo `todo` from what this tab holds of it, and the worker seals it as `appendAct` does. */
export async function reviseAct(todo: string, how: Revision): Promise<void> {
  const actor = app.actor(app.now())
  if (actor === null) throw new Error("this device only reads, so it acts on nothing")
  const chain = app.now().chain
  const done = await ask({ type: "Revise", chain, todo, how, at: time.moment(), actor }, "Page")
  return shown(done, chain)
}

/** The core spells `write` from the replica and the worker seals it; the todo it is about. */
export async function writeAct(write: questions.Writing): Promise<{ readonly todo: string }> {
  const actor = app.actor(app.now())
  if (actor === null) throw new Error("this device only reads, so it acts on nothing")
  const { chain, zone } = app.now()
  const setting = { chain, zone: zone.name }
  const done = await ask({ type: "Write", chain, write, setting, at: time.moment(), actor }, "Page")
  await shown(done, chain)
  return { todo: done.todo }
}

/** One exchange of the open chain: what the tab wrote handed over, then pulled. Never throws: the banner is the report. */
export const sync: () => Promise<void> = serial.of(() =>
  ask({ type: "Exchange", chain: app.now().chain }, "Shell").then(
    () => undefined,
    () => undefined,
  ),
)

/** Of the heads the box names for `chain` after `was`, those this tab did not make. */
export const elsewhere = (chain: string, was: heads.Heads, now: heads.Heads): Promise<readonly string[]> =>
  ask({ type: "Elsewhere", chain, was, now }, "Shell")

/** One exchange per move of the box's heads, never per fold, so an offline session holds what it folds and acts on. */
export function keepObjects(): Promise<void> {
  return sync()
}

/**
 * The one escape from a refusal, which lets go of the refused acts and all sealed on them, after the reader was shown
 * each: a reset that finds an unsent act the reader was not shown refuses, and says so.
 */
export async function resetReplica(shown: ReadonlySet<string>): Promise<void> {
  await resetChain(app.now().chain, shown)
}

/** `chain` reset from the box, letting go of the unsent acts `shown`; what it could not do is said, and the unsent reading is taken again so a page waiting on the reset sees its end. */
export async function resetChain(chain: string, shown: ReadonlySet<string>): Promise<void> {
  try {
    const failed = await ask({ type: "ResetChain", chain, shown: [...shown] }, "Page")
    failed.forEach(told)
    if (failed.length > 0 || chain !== app.now().chain) return
    store.dispatch({ type: "Reset" })
    await foldHeld()
  } catch {
    told("The reset did not finish. Try again.")
  } finally {
    await readUnsent()
  }
}

/** What this device's key is to the chain this tab holds, read by the core. */
export async function signingHere(lane: lanes.Lane): Promise<device.Signing> {
  const chain = app.now().chain
  if ((await ask({ type: "Root", chain }, lane)) === null) return { type: "Unheard" }
  const actor = app.actor(app.now())
  if (actor === null) return { type: "Reads" }
  const held = await signer.held()
  if (held.type !== "Held") return held
  const standing: Standing = (await ask({ type: "Standing", chain, actor, key: held.key.public }, lane)) ?? "untrusted"
  return { type: "Keyed", key: held.key.public, standing }
}

/** The lane the fold on screen is read in: the page's on a route that shows it, the shell's on any other. */
let folding = (): lanes.Lane => "Page"

/** Said once by the shell, which knows the route on screen. */
export function foldWhere(where: () => lanes.Lane): void {
  folding = where
}

/**
 * The open chain's fold as the worker reads what stands of it, under the policy the box last said; false where it holds
 * nothing a pull landed, or the worker could not read it.
 */
export async function foldHeld(): Promise<boolean> {
  const chain = app.now().chain
  const named = writes.recent()
  try {
    const listed = await ask({ type: "List", chain, at: time.moment() }, folding())
    if (listed.type === "Unheld") return false
    // The fold the loader asked the box for is read from what the device holds instead, so its answer goes unread.
    primed.cancel(primed.fold(chain))
    return await showFold(listed, chain, named)
  } catch {
    return false
  }
}

/** The heads of `chain` as its fold read them: a fold of a chain always read it. */
const ownHeads = (fold: FoldPayload, chain: string): heads.Heads => heads.of(fold.read[chain] ?? [])

/**
 * `next` dispatched with how the heads it names stand to those of the fold shown, asked of the worker. Asked again
 * when the fold shown moved while the worker answered, so the order read is the one between these two; and only once
 * the views module steps the fold, so the fold read is the one shown.
 */
async function ordered(chain: string, mine: heads.Heads, next: (order: Order) => onscreen.Event): Promise<void> {
  await loaded.ready
  for (;;) {
    const shown = store.state()
    const was = shown.type === "Shown" && shown.by.type === "Now" ? shown.by.heads : null
    const order: Order = was === null ? "Unknown" : await ask({ type: "Order", chain, a: mine, b: was }, "Page")
    if (store.state() !== shown) continue
    store.dispatch(next(order))
    return
  }
}

async function showFold(listed: Extract<questions.Listed, { type: "Read" }>, chain: string, named: readonly string[]): Promise<boolean> {
  // The core has no typst: what the box once rendered for the same source is read back from this device.
  const entries = await richkeep.fill(listed.fold.entries)
  if (app.now().chain !== chain) return false
  const mine = ownHeads(listed.fold, chain)
  const state = writesIn(named, listed.unsent)
  // Fresh only with everything taken, the box's heads ours, and the live stream up: only the stream says the last contact is now.
  const fresh = listed.settled && app.live(app.now()) === "on"
  await ordered(chain, mine, order => ({ type: "Local", entries, at: listed.fold.at, next: listed.fold.next, heads: [...mine], fresh: fresh ? "Fresh" : "Stale", order, writes: state }))
  return true
}

/** The fold on screen follows the chain: every move of it is folded again, one fold at a time and one queued. */
const refold = serial.of(() => foldHeld().then(() => undefined))
watchReplica(() => {
  void refold()
  void readUnsent()
  void readHeld().catch(() => {})
})

/** Before the first route and after a switch: the open chain read from what the worker restored. */
export const restoreChain = (): Promise<void> => Promise.all([refold(), readUnsent(), readHeld()]).then(() => undefined)

/**
 * The box's fold of the open chain, asked through `boxFolds` (so one ask serves every reader), then shown and kept. Rejects so
 * the page shows the failure where the list would be; a fold landing after a chain switch is dropped.
 */
export function refetchFold(): Promise<void> {
  const on = app.now().chain
  return boxFolds
    .of(on)
    .then(async payload => {
      if (app.now().chain !== on) return
      const fetchedAt = time.now()
      // The key is the views module's, so the fold is kept once that has loaded.
      await loaded.ready
      await ordered(on, ownHeads(payload, on), order => ({ type: "Box", chain: on, payload, fetchedAt, order }))
      // The box names the chains its fold was priced without; the tab's own readings say theirs through the set.
      void ask({ type: "Told", reader: `box/${on}`, left: excluded.told(excluded.NONE, payload.failed) }, "Shell")
      boxRead = true
      keep(payload, fetchedAt)
      void richkeep.keep(payload.entries)
      // A fetch that worked means the network is back, so whatever is still held goes now.
      void sync()
    })
    .catch(async (error: unknown) => {
      if (app.now().chain !== on) return
      // What is on screen stays, dated, unless the held objects can be folded now instead.
      store.dispatch({ type: "Stale" })
      await foldHeld()
      throw error
    })
}

/** Whether this tab has read the box's fold: only it carries what the box rendered and is kept as the dated copy. */
let boxRead = false

/**
 * A restored cache still asks, because a cache is not an answer about now; and the box is asked once per tab even when
 * the tab's own fold is fresh, since a page mounted once its module loads would otherwise never read it.
 */
export function ensureFold(): Promise<void> {
  return onscreen.fresh(store.state()) && boxRead ? Promise.resolve() : refetchFold()
}

/** Before the first route, so the first paint is not a spinner. */
export function restoreFold(): void {
  const cached = parseFold(kv.local.get(cacheKey()))
  if (cached !== null) store.dispatch({ type: "Cached", fold: cached })
}

export default { ask }
