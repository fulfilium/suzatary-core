// A topic write a page asks for, and the events the core's reading plans for it, for the store it goes to.

import type { TopicReading } from "./core"
import type stores from "./stores"
import d from "../wire/decoder"

export namespace topics {
  export type Write =
    | { readonly type: "Add"; readonly target: string; readonly topic: string }
    | { readonly type: "Remove"; readonly target: string; readonly topic: string }
    | { readonly type: "Rename"; readonly from: string; readonly to: string }

  export type Store = Exclude<stores.Written, "lines" | "inbox" | "asks">

  export const store = (w: Write): Store => (w.type === "Rename" ? "topic-aliases" : "topics")

  // Each event's print, none where the reading already holds what `w` asks.
  export const plan = (r: TopicReading, w: Write, at: string, actor: string): readonly string[] => d.orThrow("a topic plan", r.plan(JSON.stringify(w), at, actor), d.arr(d.str))
}
export default topics
