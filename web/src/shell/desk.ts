// The app's desktop of windows (`app/pages/src/desk.rs`), as the framework's host (`../prosopon/tiles`) steps it, and the
// shell's other questions of the views module. Serde prints every answer, so none needs a decoder.

import type { DeskAsked, DeskIndex, DeskLeaf, DeskShown, ShellAsk } from "../wire/generated/pages"
import type { Desk } from "../pages/views"
import type { tiles } from "../prosopon/tiles"

export namespace desk {
  // The framework's circuit, with what the shell reads beside its drawing.
  export type T = tiles.Circuit<DeskLeaf> & {
    readonly shown: () => DeskShown
    // How the page at `page` is read.
    readonly asked: (page: string) => DeskAsked
    // What the device keeps of it.
    readonly kept: () => string
    // What the bar draws of it (`desk::Beside`).
    readonly beside: () => unknown
    readonly knows: (index: DeskIndex) => void
  }

  export type Asks = { readonly ask: (json: string) => string; readonly running_kept: (json: string) => string }
  export type Glue = Asks & { readonly Desk: new (kept?: string) => Desk }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`).
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  export const start = (glue: Glue, kept: string | null): T => {
    const made = new glue.Desk(kept ?? undefined)
    return {
      arrives: (address, before, front) => made.arrives(address, before ?? undefined, JSON.stringify(front)),
      room: ({ w, h, home }) => made.room(w, h, JSON.stringify(home)),
      pressed: press => JSON.parse(made.pressed(JSON.stringify(press))),
      followed: (from, written) => JSON.parse(made.followed(from, written)),
      touched: touch => JSON.parse(made.touched(JSON.stringify(touch))),
      drawing: () => JSON.parse(made.drawing()),
      shown: () => JSON.parse(made.shown()),
      asked: page => JSON.parse(made.asked(page)),
      kept: () => made.kept(),
      beside: () => JSON.parse(made.beside()),
      knows: index => made.knows(JSON.stringify(index)),
    }
  }
}
export default desk
