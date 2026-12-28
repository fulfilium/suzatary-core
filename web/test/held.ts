// Stores and chains the core holds, filled the one way one is: the box's answer holding the objects, taken as a piece
// and landed. The test's own reading of an object's parents and prodrome only names what a box serving it would say.

import { readFileSync } from "node:fs"
import type { ChainNode, ChainSkeleton, FoldPayload, StorePayload, StoredObject } from "../src/wire/generated/wire"
import type { ChainStore, Chains, Core, InboxThread, Named, ObjectStore } from "../src/stores/core"
import { holdIn, listOf, objectsOf } from "../src/stores/core"
import inboxthread from "../src/stores/inboxthread"
import type questions from "../src/stores/questions"

const NAME = /[0-9a-f]{64}/g
const GENESIS = /^Change\(genesis='([0-9a-f]{64})', /

// The prodrome an object is in: a change's genesis, or a `Genesis`'s own name.
const prodromeOf = (o: StoredObject): string | null => (o.literal.startsWith("Genesis(") ? o.hash : (GENESIS.exec(o.literal)?.[1] ?? null))

// What an object names before its event: its parents and its prodrome's genesis.
export const restsOn = (o: StoredObject): string[] => {
  const cut = o.literal.indexOf("event=")
  return [...(cut === -1 ? o.literal : o.literal.slice(0, cut)).matchAll(NAME)].map(m => m[0])
}

// The prodromes `objects` are in, as a box serving them names them.
export const held = (objects: readonly StoredObject[]): string[] => [...new Set(objects.flatMap(o => prodromeOf(o) ?? []))].sort()

// The objects no other of them rests on, as a box holding them names its heads.
export const headsOf = (objects: readonly StoredObject[]): string[] => {
  const named = new Set(objects.flatMap(restsOn))
  return objects.map(o => o.hash).filter(h => !named.has(h))
}

export const answerOf = (objects: readonly StoredObject[]): Pick<StorePayload, "objects" | "heads" | "geneses" | "epoch" | "since" | "frontier"> => ({
  objects: [...objects],
  heads: headsOf(objects),
  geneses: held(objects),
  epoch: 1,
  since: "Known",
  frontier: { digest: "0".repeat(64), count: objects.length },
})

export const storeOf = <S extends ObjectStore>(store: S, objects: readonly StoredObject[]): S => {
  const answer: StorePayload = { ...answerOf(objects), rest: 0, size: 0, weight: 0 }
  store.piece(JSON.stringify(answer), 1)
  store.land().free()
  return store
}

// What the box tells a device that holds no Inbox yet, and the key that signs for it.
const told = JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as { readonly inbox_opening: unknown; readonly root: string }
export const OPENING: inboxthread.Opening = { root: told.root, store: JSON.stringify(told.inbox_opening) }

/** The Inbox of the fixture as the worker holds it once it opened. The caller frees it. */
export const inboxHeld = (core: Core): InboxThread => new core.InboxThread(inboxthread.flags({ type: "Reads" }, OPENING, { type: "Lasting", things: [] }))

// What the box answers for the Inbox at `path`: its first letter, and a chain that names the key it signs with.
export const inboxAnswered = (path: string): Response | null => {
  if (path === inboxthread.LETTERS) return new Response(OPENING.store)
  if (path === "/api/life/skeleton") return new Response(JSON.stringify(chainSkeletonOf([], [], OPENING.root)), { headers: { "content-type": "application/json" } })
  return null
}

// The page is served over plain http, so the Inbox keeps nothing on the device: these tests read the stores beside it.
// What a worker's global has and node's has not. A fault of the thread fails the test it falls in.
Object.assign(globalThis, {
  isSecureContext: false,
  addEventListener: () => {},
  removeEventListener: () => {},
  reportError: (fault: unknown) => {
    throw fault
  },
})

/** A worker whose Inbox opens as a page that only reads opens it. */
export const openInbox = <W extends ReturnType<typeof questions.serve>>(serve: W): W => {
  void serve({ type: "Served", chains: ["life"] }, () => Promise.resolve())
  void serve({ type: "Exchange", chain: "life" }, () => Promise.resolve())
  const { port1 } = new MessageChannel()
  serve.inbox({ inbox: port1, signs: { type: "Reads" } })
  return serve
}

// What the box serves of the life chain of the fixture, by skeleton: each node with its header.
export const BOX_CHAIN_NODES: readonly ChainNode[] = (JSON.parse(readFileSync("app/api/tests/web/replicas.json", "utf8")) as { chain_skeleton: { nodes: ChainNode[] } }).chain_skeleton.nodes

// The node of `o` for a test whose reading does not read headers: its parents, and a header that names only whether it
// is a genesis. A node the box served is taken from `nodes` instead.
const plainNode = (o: StoredObject): ChainNode => ({
  hash: o.hash,
  parents: restsOn(o),
  size: o.literal.length,
  header: { node: "structure", kind: o.literal.startsWith("Genesis(") ? "Genesis" : "Change" },
})

// What the box serves of a chain by skeleton: the nodes of `objects` (those of `all`, which holds every object the chain
// holds, where `objects` is the part a pull brings), under the policy `untrusted`.
export const chainSkeletonOf = (
  objects: readonly StoredObject[],
  untrusted: readonly string[],
  root: string | null = null,
  all: readonly StoredObject[] = objects,
  nodes: readonly ChainNode[] = BOX_CHAIN_NODES,
): ChainSkeleton => {
  const served = new Map(nodes.map(n => [n.hash, n]))
  const here = objects.map(o => served.get(o.hash) ?? plainNode(o))
  return {
    heads: { are: "these", heads: headsOf(all) },
    geneses: held(all),
    epoch: 1,
    nodes: here,
    since: "Known",
    frontier: { digest: "0".repeat(64), count: all.length },
    untrusted: [...untrusted],
    root,
    rest: 0,
    size: 0,
    weight: 0,
  }
}

// The box's answer to a GET of the content of a chain holding `all`: each object `hashes` names, in the order asked.
export const chainContentOf = (hashes: string, all: readonly StoredObject[]): { readonly objects: readonly { readonly held: "literal"; readonly hash: string; readonly literal: string }[] } => {
  const by = new Map(all.map(o => [o.hash, o]))
  return { objects: hashes.split(",").flatMap(h => (by.has(h) ? [{ held: "literal" as const, hash: h, literal: by.get(h)?.literal ?? "" }] : [])) }
}

// A chain held as a tab holds it once a pull landed and its content came: the skeleton of `objects`, under the policy
// `untrusted`, and each object's literal.
export type HeldChain = { readonly name: string; readonly store: ChainStore }
export const heldChain = (
  core: Core,
  name: string,
  objects: readonly StoredObject[],
  untrusted: readonly string[],
  root: string | null = null,
  nodes: readonly ChainNode[] = BOX_CHAIN_NODES,
): HeldChain => {
  const store = new core.Chain()
  store.piece(JSON.stringify(chainSkeletonOf(objects, untrusted, root, objects, nodes)), 1)
  store.land().free()
  store.hold(JSON.stringify(objects.map(o => ({ hash: o.hash, text: o.literal }))), "[]")
  return { name, store }
}

// Each of `chains` held in `set` as the core's worker holds it: a chain held again replaces its last holding.
export const holdAll = (set: Chains, chains: readonly HeldChain[]): Chains => {
  for (const c of chains) holdIn(set, c.name, c.store)
  return set
}

// The box's own `GET …/fold` of `chain` made of `links`, as the tab asks it: the chain held in `others` beside the rest.
export const entriesOf = (
  core: Core,
  links: readonly Named[],
  at: string | null,
  untrusted: readonly string[],
  chain: string,
  others: Chains,
): FoldPayload => {
  holdIn(others, chain, heldChain(core, chain, links, untrusted).store)
  const todos = core.Todos.fromKeeper(objectsOf(links))
  try {
    return listOf(todos, at, untrusted, chain, others)
  } finally {
    todos.free()
  }
}
