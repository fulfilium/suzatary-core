// The app's desktop of windows (`app/pages/src/desk.rs`), as the framework's host (`../prosopon/tiles`) steps it, and the
// shell's other questions of the views module. Serde prints every answer, so none needs a decoder.

import type { DeskAsked, DeskIndex, DeskLeaf, DeskPosted, DeskShown, ShellAsk } from "../wire/generated/pages"
import type { Followed, Question } from "../wire/generated/tileshost"
import type { Desk } from "../pages/views"
import type { tiles } from "../prosopon/tiles"

export namespace desk {
  // The framework's circuit, with what the shell reads beside its drawing.
  export type T = tiles.Circuit<DeskLeaf> & {
    readonly shown: () => DeskShown
    readonly name: (page: string) => string
    // How the page at `page` is read.
    readonly asked: (page: string) => DeskAsked
    // What the device keeps of it.
    readonly kept: () => string | null
    // What the bar draws of it (`tileshost::Beside`).
    readonly beside: () => unknown
    readonly knows: (index: DeskIndex) => void
  }

  export type Asks = { readonly ask: (json: string) => string; readonly running_kept: (json: string) => string }
  export type Glue = Asks & { readonly Desk: new (kept: string | undefined, address: string) => Desk }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`).
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  export const start = (glue: Glue, kept: string | null, at: string): T => {
    const made = new glue.Desk(kept ?? undefined, at)
    const asks = <A>(question: Question<never, DeskPosted>): A => JSON.parse(made.ask(JSON.stringify(question)))
    const told = (posted: DeskPosted): void => asks({ type: "Posted", posted })
    return {
      arrives: (address, before, front) => {
        const entry = asks<string>({ type: "Arrives", address, before, front })
        told({ type: "Arrived", address })
        return entry
      },
      room: ({ w, h, home }) => asks({ type: "Room", w, h, home }),
      pressed: press => {
        const step = asks<ReturnType<T["pressed"]>>({ type: "Pressed", press })
        told({ type: "Pressed", press })
        return step
      },
      // A new tab has only the address, so a link's also says how its page is read.
      followed: (from, written) => {
        const leads = asks<Followed>({ type: "Followed", from, written })
        return leads.type === "Leads" && leads.press.type === "Link" ? { ...leads, address: leads.press.link } : leads
      },
      touched: touch => asks({ type: "Touched", touch }),
      drawing: () => asks({ type: "Drawing" }),
      shown: () => JSON.parse(made.shown()),
      name: address => asks({ type: "Name", address }),
      asked: address => asks({ type: "Told", address }),
      kept: () => asks({ type: "Kept" }),
      beside: () => asks({ type: "Beside" }),
      knows: index => told({ type: "Knows", index }),
    }
  }
}
export default desk
