// The host of the app's one application, the desk (`app/pages/src/desk.rs`): its view is one part, the drawing that
// `tiles.ts` draws from its props alone.

import type { DeskFlags, DeskOrigin, DeskSaid, DeskSay, DockPress, DockSaid, Drawing, Navigate, Route, ShellAsk } from "../wire/generated/pages"
import type { Desk } from "../pages/views"
import painter from "../painter/painter"

export namespace desk {
  export type T = {
    readonly changed: (url: string) => void
    readonly requested: (from: DeskOrigin, to: Navigate<string>) => void
    readonly said: (said: DeskSaid) => void
    readonly drawing: () => Drawing
    // The rule for the secretary beside a page (`app/pages/src/dock.rs`): its say on `route`, the presses a hide of the
    // secretary about `about` from `under` leaves, and those an arrival at it leaves.
    readonly dock: (route: Route, say: DeskSay) => DockSaid
    readonly hidden: (about: string, under: Route, say: DeskSay) => Presses
    readonly went: (about: string, presses: Presses) => Presses
  }
  export type Presses = Record<string, DockPress>

  export type Asks = { readonly ask: (json: string) => string }
  export type Glue = Asks & { readonly Desk: Class }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`); serde prints the answer, so it needs
  // no decoder.
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  // `root` holds the part's place, an empty text, and the tiles `tiles.ts` draws around it. Each step's moves are handed
  // to `move` after its drawing is taken, so a move may step the desk again.
  export type Class = new (flags: string) => Desk

  export const start = (glue: Glue, flags: DeskFlags, root: HTMLElement, move: (to: Navigate<string>) => void): T => {
    const made = new glue.Desk(JSON.stringify(flags))
    // Set by the first step, which places the part. Serde prints it and the moves, so they need no decoder.
    let drawn: Drawing
    const part = (props: string): void => void (drawn = JSON.parse(props))
    const dom = painter.create(
      root,
      (_kind, _key, props) => (part(props), document.createTextNode("")),
      () => Promise.resolve(null),
      () => false,
      () => {},
      (_n, _kind, _key, props) => (part(props), true),
    )
    const step = (patches: Uint8Array): void => {
      dom.apply(patches)
      const moves: readonly Navigate<string>[] = JSON.parse(made.effects())
      moves.forEach(move)
    }
    step(made.first())
    return {
      changed: url => step(made.changed(JSON.stringify(url))),
      requested: (from, to) => step(made.requested(JSON.stringify({ from, to }))),
      said: said => step(made.input(JSON.stringify(said))),
      drawing: () => drawn,
      dock: (route, say) => ask(glue, { type: "Dock", route, say }),
      hidden: (about, under, say) => ask(glue, { type: "Hidden", about, under, say }),
      went: (about, presses) => ask(glue, { type: "Went", about, presses }),
    }
  }
}
export default desk
