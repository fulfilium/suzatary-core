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

  // Each word of a line in a task of its own, so that no two readings of the store are one long task.
  export const apart = (line: sources.Holds<readonly Given[]>): sources.Holds<readonly Given[]> => (syncing, ask, send) =>
    line(syncing, ask, input => void setTimeout(() => send(input)))

  // A line that asks (`sources.over`), whose words are `apart` and which asks nothing after its source ends. It sets its
  // next asking only once it told an answer, also when the source ended while that answer was read. So a word that comes
  // after the end ends the line again: else it would ask for as long as the page lives, and hold its program.
  export const asked = (line: sources.Holds<readonly Given[]>): sources.Holds<readonly Given[]> => (syncing, ask, send) => {
    let ended = false
    const stop = apart(line)(syncing, ask, input => (ended ? stop() : send(input)))
    return () => {
      ended = true
      stop()
    }
  }

  // A line whose other end holds a letter until it has news: it asks again as soon as its program took an answer and
  // still has it stand. `sources.over` rests five seconds there, in which the line would hear no news.
  export const listening = (line: sources.Holds<readonly Given[]>): sources.Holds<readonly Given[]> => (syncing, ask, send) => {
    let ended = false
    let stop = (): void => {}
    const again = (): void => {
      stop = asked(line)(syncing, ask, input => {
        send(input)
        if (ended || input.type !== "Stored") return
        stop()
        again()
      })
    }
    again()
    return () => {
      ended = true
      stop()
    }
  }

  // What a store of `actor` is opened as.
  export const who = (actor: string | null, signs: Signs): Who =>
    actor === null || signs.type === "Reads" ? { type: "Reads" } : { type: "Writes", actor, key: signs.key.public }

  export const flags = (actor: string | null, signs: Signs, { root, store }: Opening, held: device.T["held"]): string =>
    JSON.stringify({ run: seed.drawn(), who: who(actor, signs), root, store: JSON.parse(store), device: held })
}
export default inboxstore
