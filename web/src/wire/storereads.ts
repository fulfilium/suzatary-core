// The secretary's stores read from the box, by the frontier a replica holds and by name, and a tab's own objects handed
// to it: plain requests, which the core's worker makes, so this module reads no state of the page.

import type stores from "../stores/stores"
import type { ContentPayload, PostedObjects, ReceiptPayload } from "./generated/wire"
import http from "./http"
import wait from "./wait"
import payload from "./generated/payload"

export namespace storereads {
  // Bounded by silence, not length: one object may be larger than a piece, which a phone on a slow network takes longer
  // than `wait.MS` to pull.
  const BOUND: http.Bound = { type: "Silence", ms: wait.MS }
  // `path` asked from the frontier token `since` the box named; none asks for all.
  const sinceIn = (path: string, since: string): string => (since === "" ? path : `${path}?since=${encodeURIComponent(since)}`)

  // A piece of what a replica of the topics or the asks holding `since` lacks, the keys of the words it sends, and how
  // much is left, as its text, which the core reads whole.
  export const objectsText = (store: string, since: string): Promise<string> =>
    http.raw(sinceIn(`/api/stores/${encodeURIComponent(store)}/objects`, since), BOUND)

  // A piece of the lines' skeleton a replica holding `since` lacks, each object without its literal, as its text. It
  // carries the keys of the lines' words, so it is never kept beside the reads (`http.Keeping`).
  export const skeletonText = (since: string): Promise<string> => http.raw(sinceIn("/api/stores/lines/skeleton", since), BOUND, "Never")

  // A piece of the inbox's skeleton a replica holding `since` lacks, in its text. It carries no key, so the browser may
  // keep it beside the reads.
  export const inboxSkeletonText = (since: string): Promise<string> => http.raw(sinceIn("/api/stores/inbox/skeleton", since), BOUND)

  // The content of `hashes`, ascending with none twice, so one set has one URL. Never kept, by the browser or beside
  // the reads: it can hold the words of a line an erasure later lets go (then answered as its husk).
  export const content = (store: string, hashes: readonly string[]): Promise<ContentPayload> =>
    http.get(`/api/stores/${encodeURIComponent(store)}/content?hashes=${hashes.join(",")}`, payload.ContentPayload, BOUND, "Never")

  // A piece of what a replica of the todo chain `chain` holding `since` lacks, each object without its literal, as its
  // text. It carries no key, so the browser may keep it beside the reads.
  export const chainSkeletonText = (chain: string, since: string): Promise<string> => http.raw(sinceIn(`/api/${encodeURIComponent(chain)}/skeleton`, since), BOUND)

  // The content of `hashes` of the todo chain `chain`, ascending with none twice, so one set has one URL; the box answers
  // it as immutable.
  export const chainContent = (chain: string, hashes: readonly string[]): Promise<ContentPayload> =>
    http.get(`/api/${encodeURIComponent(chain)}/content?hashes=${hashes.join(",")}`, payload.ContentPayload, BOUND)

  // What a replica of the todo chain `chain` holding `since` lacks on the box, taken as the actor the request was proven
  // for.
  export const chainPost = (chain: string, objects: readonly string[], since: string): Promise<ReceiptPayload> =>
    handed(`/api/${encodeURIComponent(chain)}/objects`, objects, since, {})

  // What a replica of a store a tab writes holding the frontier `since` lacks on the box: the box takes each as the actor
  // the request was proven for. `keys` travel beside the objects, never in one: each slot's key by its line's name, the
  // lines' alone.
  export const post = (store: stores.Written, objects: readonly string[], since: string, keys: Readonly<Record<string, readonly string[]>> = {}): Promise<ReceiptPayload> =>
    handed(`/api/stores/${store}/objects`, objects, since, keys)

  const handed = (path: string, objects: readonly string[], since: string, keys: Readonly<Record<string, readonly string[]>>): Promise<ReceiptPayload> =>
    http.handOver(
      path,
      { objects: [...objects], since, keys: Object.fromEntries(Object.entries(keys).map(([name, k]) => [name, [...k]])) } satisfies PostedObjects,
      payload.ReceiptPayload,
    )
}
export default storereads
