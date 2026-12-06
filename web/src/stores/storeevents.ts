// The box's stream of the stores' heads, read in the worker: a frame names a store and the heads the box holds of it.

import heads from "../prodrome/heads"
import type stores from "./stores"
import d from "../wire/decoder"
import payload from "../wire/generated/payload"

export namespace storeevents {
  export const PATH = "/api/stores/events"

  // `box` says whether the store's heads are others than its last frame named.
  export type Frame = { readonly store: stores.Name; readonly heads: heads.Heads; readonly box: "Same" | "Moved" }

  const frame = d.json(payload.StoreFrame)

  // Reads the frames of one tab's stream, in order; a frame this build cannot read is none.
  export const reader = (): ((data: string) => Frame | null) => {
    const said = new Map<stores.Name, string>()
    return data => {
      const f = frame(data)
      if (f.type !== "Val") return null
      const [was, now] = [said.get(f.v.store), JSON.stringify(f.v.heads)]
      said.set(f.v.store, now)
      return { store: f.v.store, heads: heads.of(f.v.heads), box: was !== undefined && was !== now ? "Moved" : "Same" }
    }
  }
}
export default storeevents
