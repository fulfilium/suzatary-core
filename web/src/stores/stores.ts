// The secretary's stores, by the name the box serves each under; each is a replica the core's worker holds
// (`storeset`).

import type { StoreName, WrittenName } from "../wire/generated/wire"

export namespace stores {
  export type Name = StoreName
  export const NAMES: readonly Name[] = ["inbox", "lines", "topics", "topic-aliases", "asks"]
  // What happened to a store's sync, as `suzatary_store::replica::progress::Event` spells it: a pull's piece and end, and a
  // fetch's bytes asked, come and lost.
  export type Sync =
    | { readonly type: "Piece"; readonly size: number; readonly weight: number }
    | { readonly type: "Pulled" }
    | { readonly type: "Asked" | "Came" | "Lost"; readonly bytes: number }
  // The stores a tab writes, as the box's rows say (`stores!`, its writer column); the box alone writes the rest.
  export type Written = WrittenName
}
export default stores
