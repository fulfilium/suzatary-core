// The secretary's stores, by the name the box serves each under; each is a replica the core's worker holds
// (`storeset`). The Inbox is none of them: its part is Prosopon's (`inboxthread`).

import type { StoreName, WrittenName } from "../wire/generated/wire"

export namespace stores {
  export type Name = Exclude<StoreName, "inbox">
  export const NAMES: readonly Name[] = ["lines", "topics", "topic-aliases", "asks"]
  // The stores this tab writes by handing over their objects.
  export type Written = WrittenName
}
export default stores
