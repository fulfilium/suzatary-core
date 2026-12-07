// A page's program as its host holds it: drawn, hidden, or let go. A hidden program keeps running so its page is
// current when drawn again, its screen asks wait, and a move of the address is dropped, since the person is reading
// another page; a program let go keeps running until each write has answered and each Undo has expired, because a write
// in flight is the person's, and a refusal is then a toast whatever page is on screen.

import type { Verdict, Verdicts } from "../wire/generated/viewtree"

export namespace drain {
  // Writes not yet answered, and Undo offers not yet expired.
  export type Owed = { readonly writes: number; readonly offers: number }

  export type State =
    | { readonly type: "Drawn"; readonly owed: Owed }
    | { readonly type: "Hidden"; readonly owed: Owed }
    | { readonly type: "Leaving"; readonly owed: Owed }
    | { readonly type: "Gone" }

  export type Event = "Wrote" | "Answered" | "Offered" | "Expired" | "Hid" | "Showed" | "Left"

  const NONE: Owed = { writes: 0, offers: 0 }
  export const DRAWN: State = { type: "Drawn", owed: NONE }
  export const HIDDEN: State = { type: "Hidden", owed: NONE }

  // Each effect's verdicts, which the program declares on the effect (`Kind::verdicts`, generated as `VERDICTS`).
  export type Table<K extends string> = { readonly [N in K]: Verdicts }

  // Whether the effect's answer is owed to a page that has been let go.
  export const writes = <K extends string>(table: Table<K>, kind: K): boolean => table[kind].owing === "Answer"

  // A program keeps its subscriptions while it is drawn or hidden; one let go keeps none, though it runs on for its writes.
  export const listens = (s: State): boolean => s.type === "Drawn" || s.type === "Hidden"

  export const verdict = <K extends string>(table: Table<K>, s: State, kind: K): Verdict => {
    switch (s.type) {
      case "Drawn":
        return "Performs"
      case "Hidden":
        return table[kind].hidden
      case "Leaving":
        return table[kind].leaving
      case "Gone":
        return "Drops"
    }
  }

  const by = (o: Owed, e: Event): Owed => {
    switch (e) {
      case "Wrote":
        return { ...o, writes: o.writes + 1 }
      case "Answered":
        return { ...o, writes: o.writes - 1 }
      case "Offered":
        return { ...o, offers: o.offers + 1 }
      case "Expired":
        return { ...o, offers: o.offers - 1 }
      case "Hid":
      case "Showed":
      case "Left":
        return o
    }
  }

  const settled = (o: Owed): boolean => o.writes === 0 && o.offers === 0

  export const step = (s: State, e: Event): State => {
    switch (s.type) {
      case "Drawn":
      case "Hidden": {
        const owed = by(s.owed, e)
        if (e === "Left") return settled(owed) ? { type: "Gone" } : { type: "Leaving", owed }
        const type = e === "Hid" ? "Hidden" : e === "Showed" ? "Drawn" : s.type
        return { type, owed }
      }
      case "Leaving": {
        const owed = by(s.owed, e)
        return settled(owed) ? { type: "Gone" } : { type: "Leaving", owed }
      }
      case "Gone":
        return s
    }
  }
}
export default drain
