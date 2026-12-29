// The page's half of the Inbox: what this tab opened of it, once, and the lines that its pages speak over. Each page holds
// its own part of the store; the worker's thread is the one that speaks to the box (`inboxthread.ts`).

import type { Given } from "../wire/generated/prosopon"
import type { Holder } from "../wire/generated/viewtree"
import once from "../algebra/once"
import device from "../prosopon/device"
import type sources from "../prosopon/sources"
import lanes from "../prodrome/lanes"
import inboxthread from "./inboxthread"
import remote from "./remote"
import signer from "./signer"

export namespace inboxpage {
  export type Lines = (holder: Holder) => sources.Holds<readonly Given[]>
  type Here = { readonly signs: inboxthread.Signs; readonly kept: device.T; readonly box: sources.Holds<readonly Given[]> }

  // Set by `open`, which every opening a page is given waited for: no page has a line before it.
  let here = (): Here => {
    throw new Error("a page speaks of the Inbox before this tab opened it")
  }

  // Starts the worker's thread too, so what it feeds, the badge and the lists, is there without a page of cards.
  export const open = once.of(async (): Promise<Here> => {
    const held = await signer.held()
    const signs: inboxthread.Signs = held.type === "Held" ? { type: "Signs", key: held.key } : { type: "Reads" }
    const box = apart(remote.inbox(signs))
    const kept = await device.open(inboxthread.KEPT)
    const opened = { signs, kept, box }
    here = () => opened
    return opened
  }).get

  // What a page opens its part with, writing as `actor`: null while who the person is has not been heard, and for one who
  // only reads.
  export const flags = async (actor: string | null): Promise<string> => {
    const { signs, kept } = await open()
    const opening = await remote.ask({ type: "Opening" }, lanes.FIRST)
    return inboxthread.flags(actor, signs, opening, kept.held)
  }

  // Each word of a line in a task of its own, so that no two readings of the store are one long task. It is also later than
  // the turn that tells it: `sources.over` sets its next asking only once the answer is told, so a page that ends the
  // source as it hears the answer would leave that asking running, and with it the page.
  const apart = (line: sources.Holds<readonly Given[]>): sources.Holds<readonly Given[]> => (syncing, ask, send) =>
    line(syncing, ask, input => void setTimeout(() => send(input)))

  // The lines of one page. The one to the device says what one page holds, so each has its own.
  export const lines = (): Lines => {
    let own: sources.Holds<readonly Given[]> | null = null
    return holder => (holder === "Device" ? (own ??= apart(inboxthread.own(here().kept, here().signs))) : here().box)
  }
}
export default inboxpage
