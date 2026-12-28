// The secretary's stores, by the name the box serves each under; each is a replica the core's worker holds
// (`storeset`). The Inbox is none of them: its part is Prosopon's (`inboxthread`).

import type { StoreName, WrittenName } from "../wire/generated/wire"

export namespace stores {
  export type Name = Exclude<StoreName, "inbox">
  export const NAMES: readonly Name[] = ["lines", "topics", "topic-aliases", "asks"]
  // The stores this tab writes: the box's rows that take a tab's post (`stores!`, its writer column).
  export type Written = Exclude<WrittenName, "inbox">
}
export default stores
