// What the box last said of this login, so a device that cannot reach the box still knows who it is, which chains it
// has and which zone its days are in. Each fresh answer replaces it.

import kv from "./kv"
import time from "./time"
import payload from "../wire/generated/payload"
import type { MePayload } from "../wire/generated/wire"
import d from "../wire/decoder"
import lo from "../algebra/lo"

export namespace ownerme {
  const KEY = "suzatary.me"

  // A stored zone name is input from outside the program: a zone only where this browser's Intl reads it as one.
  export const parse = (name: string | null): time.Zone | null => (name === null || name === "" ? null : time.zoneOf(name))

  /** The last answer, or null where the box has not answered on this device or what is stored is not an answer. */
  export const recall = (): MePayload | null => {
    return lo.withDefault(d.json(payload.MePayload)(kv.local.get(KEY)), null)
  }

  export const remember = (me: MePayload): void => kv.local.set(KEY, JSON.stringify(me))

  /** The zone a cold start reads days in: the last the box named, or UTC until it names one. */
  export const zone = (): time.Zone => parse(recall()?.zone ?? null) ?? time.UTC
}
export default ownerme
