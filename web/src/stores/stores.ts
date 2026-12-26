// The secretary's stores, by the name the box serves each under; each is a replica the core's worker holds
// (`storeset`).

import type { StoreName, WrittenName } from "../wire/generated/wire"

export namespace stores {
  export type Name = StoreName
  export const NAMES: readonly Name[] = ["inbox", "lines", "topics", "topic-aliases", "asks"]
  // The stores this tab writes: the box's rows that take a tab's post (`stores!`, its writer column).
  export type Written = WrittenName
}
export default stores
