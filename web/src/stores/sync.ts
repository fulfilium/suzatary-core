/**
 * The page's side of the chains, which the core's worker holds (`chainsync`): the fold on screen read from the worker's
 * answer, the box's fold beside it, and every act and exchange asked of the worker. The page holds no copy of a chain:
 * what it shows of one is an answer, and what it knows of the box's heads is what the worker last said.
 */

import type { Entry, FoldPayload, Order } from "../wire/generated/wire"
import type { Held, Pricing, UnsentRead } from "../wire/generated/pages"
import type { At } from "../wire/generated/viewtree"
import primed from "../app/primed"
import lease from "../app/lease"
import { UNPRICED, cacheKey, fits, keptAt, parseFold, printFold } from "../app/cache"
import app from "../app/app"
import remote from "./remote"
import type questions from "./questions"
import lanes from "../prodrome/lanes"
import signer from "./signer"
import type device from "../app/device"
import richkeep from "../app/richkeep"
import data from "../algebra/data"
import kv from "../app/kv"
import heads from "../prodrome/heads"
import excluded from "./excluded"
import { told } from "./said"
import time from "../app/time"
import onscreen, { store } from "../app/store"
import loaded from "../pages/loaded"
import serial from "../algebra/serial"
import folds from "./folds"
import once from "../algebra/once"
import sources from "../algebra/source"
import { fragments } from "../wire/api"

const pricings = new Map<string, Pricing>()

/** What the open chain's rows are priced at: what was last heard from the list page or read with the copy's rows. */
export function pricing(): Pricing {
  const chain = app.now().chain
  const known = pricings.get(chain) ?? parseFold(kv.local.get(cacheKey()))?.pricing ?? UNPRICED
  pricings.set(chain, known)
  return known
}

/** The list page heard the box's prices: they are kept with the rows on screen, where those are current. */
export function priced(chain: string, heard: Pricing): void {
  if (chain !== app.now().chain || data.same(pricing(), heard)) return
  pricings.set(chain, heard)
  const shown = store.state()
  if (shown.type === "Shown") keep(shown)
}

/**
 * The fold the page took from a reading about now, kept on the device and dated, for the first paint of the next visit:
 * the person's own acts are in it, so no line they finished comes back and none they added is missing.
 */
function keep({ at, by, entries }: Extract<onscreen.Fold, { type: "Shown" }>): void {
  if (by.type !== "Now") return
  // A device reading of an unheard box is no newer than the copy it replaces, so it keeps that copy's date.
  const heard = by.fresh === "Stale" ? keptAt(kv.local.get(cacheKey())) : undefined
  const fetchedAt = by.reader.type === "Box" ? by.reader.fetchedAt : (heard ?? time.now())
  const printed = printFold({ at, fetchedAt, entries, pricing: pricing() })
  // Dropped first, so a fold too big, or one the storage refuses, leaves no older list to draw.
  kv.local.drop(cacheKey())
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
async function stood<K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<remote.Stood<questions.Answer<K>>> {
  await turnOf(lane)
  const names = served()
  const key = JSON.stringify(names)
  // In the first lane, so the worker takes it before any question asked after it.
  if (key !== toldServed) {
    toldServed = key
    void remote.ask({ type: "Served", chains: names }, lanes.FIRST)
  }
  return remote.stood(q, lane)
}

export async function ask<K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> {
  return (await stood(q, lane)).v
}

type Heard = { readonly chain: string; readonly box: ReadonlyMap<string, heads.Heads | null> }
const heard = sources.create<Heard, { readonly chain: string; readonly box: readonly string[] | null }>(
  { chain: "", box: new Map() },
  (h, e) => ({ chain: e.chain, box: new Map([...h.box, [e.chain, e.box === null ? null : heads.of(e.box)]]) }),
)

/** Said by the worker: a reading of `chain` moved, and the heads the box last said of it. Whether they are others than
 * the box said before. */
export function heardChain(chain: string, box: readonly string[] | null): "Same" | "Moved" {
  const was = heard.state().box.get(chain) ?? null
  heard.dispatch({ chain, box })
  return was !== null && box !== null && !heads.same(was, heads.of(box)) ? "Moved" : "Same"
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

const NONE: UnsentRead = { todos: {}, acts: [], refused: [], stranded: 0, losses: [], waiting: 0, held: {} }

type UnsentAt = { readonly read: UnsentRead; readonly writes: At }
const NOTHING: UnsentAt = { read: NONE, writes: remote.writesAt([], [], []) }
const unsentNow = sources.newest<UnsentAt>(NOTHING)

/** The open chain's unsent writes as the worker last read them. */
export const unsent = (): UnsentRead => unsentNow.state().read
export const unsentAt = (): At => unsentNow.state().writes
export const watchUnsent = (listener: () => void): (() => void) => unsentNow.subscribe(() => listener())

/** The fold on its way to the screen, or the last one that was. */
let landing: Promise<unknown> = Promise.resolve()

export const readUnsent = serial.of(async (): Promise<void> => {
  const chain = app.now().chain
  const { v: u, at } = await stood({ type: "Unsent", chain }, "Shell")
  const put = unsentNow.arrived()
  // A fold asked before a refusal and shown after it would take away again the row the refusal brought back.
  await landing
  if (app.now().chain !== chain) return
  put({ read: u, writes: remote.readAt(at, u) })
  void ask({
    type: "Told",
    reader: `stranded/${chain}`,
    left: excluded.told(excluded.NONE, [], u.stranded === 0 ? [] : [{
      type: "Stranded",
      chain,
      acts: u.stranded,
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

const heldNow = sources.create<readonly Held[], readonly Held[]>([], (_, h) => h)

/** Every write the device holds that the box has not taken or has refused, in every replica, as the worker last read them. */
export const heldWrites = (): readonly Held[] => heldNow.state()
export const watchHeld = (listener: () => void): (() => void) => heldNow.subscribe(() => listener())

/** Reads the held set again: after any move of a chain or a store. */
export const readHeld = serial.of(async (): Promise<void> => {
  heldNow.dispatch(await ask({ type: "Held" }, "Shell"))
})

/** A switch of chain: what was read of the previous one is dropped; the fold resets to an unloaded page. */
export function forgetChainReplica(): void {
  unsentNow.arrived()(NOTHING)
  store.dispatch({ type: "Reset" })
}

/**
 * Each chain the box serves, with its heads as this tab last heard them from the box, `null` for never: the open chain's
 * from its stream, which hears a move before any pull does, and each other's as the worker last said.
 */
function boxHeads(): folds.Known {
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
export const boxFolds: folds.Cache = folds.cache(boxHeads, () => heard.state().box, folds.keyOf, folds.untilOf, fetchFold, time.now)

/** Whether a fold that read `mine` holds what the box last named, `named`. */
async function covers(chain: string, mine: heads.Heads, named: heads.Heads | null): Promise<boolean> {
  const order: Order = named === null ? "Same" : await ask({ type: "Order", chain, a: mine, b: named }, "Page")
  return order === "Same" || order === "Above"
}

/** The chains this page has read whole off the device: a later move of one brings few objects, soon pulled. */
const heldWhole = new Set<string>()

/**
 * A chain's fold as the device reads it, once it holds the heads the box last said; `null` where it does not. Only a
 * chain held whole before is pulled, so no reader waits for a first copy, nor in the `Shell` lane behind one.
 */
async function ownFold(chain: string): Promise<FoldPayload | null> {
  const named = boxHeads().get(chain) ?? null
  // The open chain's heads are the stream's, and its first frame wakes no reader: until one came, the box's fold is read.
  if (named === null && chain === app.now().chain) return null
  const read = async (): Promise<{ fold: FoldPayload; current: boolean } | null> => {
    const listed = await ask({ type: "List", chain, at: time.moment(), here: true }, "Page")
    if (listed.type === "Unheld") return null
    heldWhole.add(chain)
    const said = heard.state().box
    const known = new Map([...boxHeads()].map(([name, h]) => [name, h ?? said.get(name) ?? null]))
    const fold = { ...listed.fold, read: folds.withUnnamed(listed.fold.read, listed.named, known) }
    return { fold, current: await covers(chain, ownHeads(fold, chain), named) }
  }
  try {
    let got = await read()
    if (got?.current !== true && heldWhole.has(chain)) {
      await ask({ type: "Exchange", chain }, "Page")
      got = await read()
    }
    return got?.current ? got.fold : null
  } catch {
    return null
  }
}

/** A chain's decisions for a reader that shows no list, from the device's own fold, else the box's whole one. */
export const decisionFolds: folds.Cache = folds.cache(boxHeads, () => heard.state().box, folds.keyOf, folds.untilOf, async chain => {
  const own = await ownFold(chain)
  return own === null ? boxFolds.of(chain) : { ...own, entries: await drawn(chain, own.entries.filter(e => e.authored?.block.kind === "decision")) }
}, time.now)

/** One ask for a set of names while it is on its way: the list and the decisions can lack the same texts at once. */
const asking = once.sharedEach<boolean>()

/** The names the box answered without, each under the heads it was asked at: none is asked again until they move. */
const declined = new Set<string>()

/** `entries` of `chain` with the typst HTML this device has, what it lacks asked of the box once, by name. */
async function drawn(chain: string, entries: readonly Entry[]): Promise<Entry[]> {
  // The box's fold, while on its way, brings the same HTML.
  await arriving.get(chain)?.catch(() => {})
  const at = `${chain} ${boxHeads().get(chain) ?? ""}`
  const held = await richkeep.fill(entries)
  const need = richkeep.lacking(held).filter(name => !declined.has(`${at} ${name}`))
  if (need.length === 0) return held
  const came = await asking(`${chain} ${need.join(" ")}`, () => fragments(chain, need).then(richkeep.keepPairs).then(() => true, () => false))
  if (!came) return held
  const filled = await richkeep.fill(entries)
  const still = new Set(richkeep.lacking(filled))
  need.filter(name => still.has(name)).forEach(name => declined.add(`${at} ${name}`))
  return filled
}

/** The ask for the box's fold of a chain, while it is on its way. */
const arriving = new Map<string, Promise<void>>()

/** The texts of the rows on screen that have not come, fetched and kept: the blocks placed under their names fill. */
export const drawMissing: () => Promise<void> = serial.of(async (): Promise<void> => {
  // A reading of the device's fold on its way can bring rows that lack a text.
  await landing
  const chain = app.now().chain
  const shown = store.state()
  if (shown.type !== "Shown") return
  const lacked = new Set(richkeep.lacking(shown.entries))
  if (lacked.size === 0) return
  const got = richkeep.given(await drawn(chain, shown.entries)).filter(w => lacked.has(w.k))
  // Joined even where the device held it already: another tab may have kept it, and only a join wakes a waiting block.
  await richkeep.keepPairs(got.map(w => [w.k, w.html]))
})

/**
 * The open chain after the box moved and a pull ran: the device's own fold where it holds what the box named, so only
 * the texts it lacks cross the network; else the box's.
 */
export async function followFold(): Promise<void> {
  const chain = app.now().chain
  const named = boxHeads().get(chain) ?? null
  const holds = async (): Promise<boolean> => {
    const on = store.state()
    return app.now().chain === chain && on.type === "Shown" && on.by.type === "Now" && (await covers(chain, on.by.heads, named))
  }
  // The pull moved the chain, which already has a reading of the device's fold on its way.
  await landing
  const held = (await holds()) || ((await foldHeld()) && (await holds()))
  if (app.now().chain !== chain) return
  if (!held) return refetchFold()
  await drawMissing()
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

/**
 * `chain` reset from the box: the one escape from a refusal, which lets go of the refused acts and all sealed on them,
 * after the reader was shown each (`shown`). A reset that finds another unsent act refuses, and says so. The unsent
 * reading is taken again, so a page waiting on the reset sees its end.
 */
export async function resetChain(chain: string, shown: ReadonlySet<string>): Promise<void> {
  try {
    const failed = await ask({ type: "ResetChain", chain, shown: [...shown] }, "Page")
    failed.forEach(told)
    if (failed.length > 0 || chain !== app.now().chain) return
    heldWhole.delete(chain)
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
  const actor = app.actor(app.now())
  if (actor === null) return { type: "Reads" }
  const held = await signer.held()
  if (held.type !== "Held") return held
  const said = await ask({ type: "Standing", chain, actor, key: held.key.public }, lane)
  return said.type === "Unheard" ? { type: "Unheard" } : { type: "Keyed", key: held.key.public, standing: said.standing }
}

/** The lane the fold on screen is read in: the page's on a route that shows it, the shell's on any other. */
let folding = (): lanes.Lane => "Page"

/** Said once by the shell, which knows the route on screen. */
export function foldWhere(where: () => lanes.Lane): void {
  folding = where
}

/**
 * The open chain's fold as the worker reads what stands of it, under the policy the box last said; false where it holds
 * nothing a pull landed, the worker could not read it, or the box's newer fold stays on screen. One at a time and one
 * queued.
 */
export const foldHeld: () => Promise<boolean> = serial.of(() => {
  const shown = shownHeld()
  landing = shown
  return shown
})

async function shownHeld(): Promise<boolean> {
  const chain = app.now().chain
  try {
    const { v: listed, at } = await stood({ type: "List", chain, at: time.moment() }, folding())
    const put = unsentNow.arrived()
    if (listed.type === "Unheld") return false
    // The fold the loader asked the box for is read from what the device holds instead, so its answer goes unread.
    primed.cancel(primed.fold(chain))
    heldWhole.add(chain)
    return await showFold(listed, chain, at, put)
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
    const took = store.state()
    // A reading the fold refused, or one of a chain since left, changes no copy.
    if (took !== shown && took.type === "Shown" && app.now().chain === chain) keep(took)
    return
  }
}

async function showFold(listed: Extract<questions.Listed, { type: "Read" }>, chain: string, at: At, put: (u: UnsentAt) => void): Promise<boolean> {
  // The core has no typst: what the box once rendered for the same source is read back from this device.
  const entries = await richkeep.fill(listed.fold.entries)
  if (app.now().chain !== chain) return false
  const mine = ownHeads(listed.fold, chain)
  const state = remote.readAt(at, listed.unsent)
  // Before the fold: a row it closes is never shown beside a list from before the write.
  put({ read: listed.unsent, writes: state })
  // Fresh only with everything taken, the box's heads ours, and the live stream up: only the stream says the last contact is now.
  const fresh = listed.settled && app.live(app.now()) === "on"
  await ordered(chain, mine, order => ({ type: "Local", entries, at: listed.fold.at, next: listed.fold.next, heads: [...mine], fresh: fresh ? "Fresh" : "Stale", order, writes: state }))
  const on = store.state()
  return on.type === "Shown" && on.by.type === "Now" && on.by.reader.type === "Local"
}

// The fold on screen follows the chain: every move of it is folded again.
watchReplica(() => {
  void foldHeld()
  void readUnsent()
  void readHeld().catch(() => {})
})

/** Before the first route and after a switch: the open chain read from what the worker restored. */
export const restoreChain = (): Promise<void> => Promise.all([foldHeld(), readUnsent(), readHeld()]).then(() => undefined)

/**
 * The box's fold of the open chain, asked through `boxFolds` (so one ask serves every reader), then shown. Rejects so
 * the page shows the failure where the list would be; a fold landing after a chain switch is dropped.
 */
export function refetchFold(): Promise<void> {
  const on = app.now().chain
  const coming = boxFolds
    .again(on)
    .then(async payload => {
      if (app.now().chain !== on) return
      const fetchedAt = time.now()
      // The key is the views module's, so the fold is kept once that has loaded.
      await loaded.ready
      await ordered(on, ownHeads(payload, on), order => ({ type: "Box", chain: on, payload, fetchedAt, order }))
      // The box names the chains its fold was priced without; the tab's own readings say theirs through the set.
      void ask({ type: "Told", reader: `box/${on}`, left: excluded.told(excluded.NONE, payload.failed) }, "Shell")
      boxRead = true
      await richkeep.keep(payload.entries).catch(() => {})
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
  arriving.set(on, coming)
  const landed = (): void => void (arriving.get(on) === coming && arriving.delete(on))
  coming.then(landed, landed)
  return coming
}

/** Whether this tab has read the box's fold, which carries what the box rendered. */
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
  // A copy of another shape is nobody's: the next fold is kept in its place.
  if (cached === null) return kv.local.drop(cacheKey())
  // The rows are drawn with the prices read beside them, whatever this tab heard before.
  pricings.set(app.now().chain, cached.pricing)
  store.dispatch({ type: "Cached", fold: cached })
}

export default { ask, stood }
