// The secretary's stores, by the name the box serves each under; each is a replica the core's worker holds
// (`storeset`).

import type { StoreName, WrittenName } from "../wire/generated/wire"

export namespace stores {
  export type Name = StoreName
  export const NAMES: readonly Name[] = ["inbox", "lines", "topics", "topic-aliases", "asks"]
  // What happened to a store's sync, as `app/wasm/src/progress.rs`'s `Event` spells it: a pull's piece and end, and a
  // fetch's bytes asked, come and lost.
  export type Sync =
    | { readonly type: "Piece"; readonly size: number; readonly weight: number }
    | { readonly type: "Pulled" }
    | { readonly type: "Asked" | "Came" | "Lost"; readonly bytes: number }
  // The stores this tab writes: the box's rows that take a tab's post (`stores!`, its writer column), less the inbox, whose
  // taps the tab seals from stage 3 of docs/LOCALTAPS-PLAN-2026-11-23.md on.
  export type Written = Exclude<WrittenName, "inbox">
}
export default stores
