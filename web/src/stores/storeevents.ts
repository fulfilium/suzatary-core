// A frame of the box's stream of the stores' heads: a store and the heads the box holds of it.

import heads from "../prodrome/heads"
import type { StoreName } from "../wire/generated/wire"
import d from "../wire/decoder"
import payload from "../wire/generated/payload"

export namespace storeevents {
  export const PATH = "/api/stores/events"

  // `box`: whether the heads are others than that store's last frame named.
  export type Frame = { readonly store: StoreName; readonly heads: heads.Heads; readonly box: "Same" | "Moved" }

  const frame = d.json(payload.StoreFrame)

  // A frame this build cannot read is none.
  export const reader = (): ((data: string) => Frame | null) => {
    const said = new Map<StoreName, heads.Heads>()
    return data => {
      const f = frame(data)
      if (f.type !== "Val") return null
      const [was, now] = [said.get(f.v.store), heads.of(f.v.heads)]
      said.set(f.v.store, now)
      return { store: f.v.store, heads: now, box: was !== undefined && !heads.same(was, now) ? "Moved" : "Same" }
    }
  }
}
export default storeevents
