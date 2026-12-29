// The Inbox's store on this device, as a page and the core's worker each open their own part of it: what it is called, what
// it signs with, and the line to it. The page's bundle holds this and nothing of the worker's (`inboxthread.ts`).

import base64 from "../algebra/base64"
import type device from "../prosopon/device"
import line from "../prosopon/line"
import seed from "../prosopon/seed"
import type sources from "../prosopon/sources"
import type { Given } from "../wire/generated/prosopon"
import signer from "./signer"

export namespace inboxstore {
  // The name of the store on this device.
  export const KEPT = "inbox"
  // The database that the library keeps it in.
  export const DB = `kept ${KEPT}`

  // What this device signs with. A browser that keeps no key only reads.
  export type Signs = { readonly type: "Signs"; readonly key: signer.Key } | { readonly type: "Reads" }
  // What a store of the Inbox does with it (`suzatary_taps::opening`).
  type Who = { readonly type: "Writes"; readonly actor: string; readonly key: string } | { readonly type: "Reads" }
  // What the box said of itself and of the person: the key it signs with, and whom a write of theirs names, null where
  // it takes none from them.
  export type Met = { readonly root: string; readonly actor: string | null }
  // What a page opens its own part of the Inbox with, beside what the device keeps.
  export type Opening = { readonly root: string; readonly store: string }

  // The line to this device of a program that opened with what it holds: the line tells it only what comes after that.
  export const own = (kept: device.T, signs: Signs): sources.Holds<readonly Given[]> => {
    const sign: device.Signer["sign"] =
      signs.type === "Signs"
        ? async ({ says, before, after }) => base64.text(new TextEncoder().encode(before + (await signer.signed(signs.key, says)) + after))
        : () => Promise.reject(new Error("this browser keeps no key, so it signs nothing"))
    const { keep, replace, hear, held } = kept
    const told: device.T["held"] = held.type === "Barred" ? held : { ...held, things: [] }
    return line.signed({ keep, replace, hear, held: told }, { type: "Signer", key: signs.type === "Signs" ? signs.key.public : "", sign })
  }

  // Each word of a line in a task of its own, so that no two readings of the store are one long task. It is also later than
  // the turn that tells it: `sources.over` sets its next asking only once the answer is told, so a program that ends the
  // source as it hears the answer would leave that asking running: the page would stay, or an ended letter go again.
  export const apart = (line: sources.Holds<readonly Given[]>): sources.Holds<readonly Given[]> => (syncing, ask, send) =>
    line(syncing, ask, input => void setTimeout(() => send(input)))

  // What a store of `actor` is opened as.
  export const who = (actor: string | null, signs: Signs): Who =>
    actor === null || signs.type === "Reads" ? { type: "Reads" } : { type: "Writes", actor, key: signs.key.public }

  export const flags = (actor: string | null, signs: Signs, { root, store }: Opening, held: device.T["held"]): string =>
    JSON.stringify({ run: seed.drawn(), who: who(actor, signs), root, store: JSON.parse(store), device: held })
}
export default inboxstore
