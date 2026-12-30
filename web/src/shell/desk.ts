// The host of the app's one application, the desk (`app/pages/src/desk.rs`): its view is one part, the `Shown` that the
// framework's tiles host (`../prosopon/tiles`) draws from its props alone.

import type { DeskFlags, DeskLeaf, DeskSaid, DeskSay, DockPress, DockSaid, Navigate, Route, ShellAsk, Shown } from "../wire/generated/pages"
import type { Desk } from "../pages/views"
import painter from "../prosopon/painter"
import type { tiles } from "../prosopon/tiles"

export namespace desk {
  // The framework's circuit, with the desk's own rules beside it.
  export type T = tiles.Circuit<DeskLeaf> & {
    // What the view carries now: the drawing, the bar and the focused leaf.
    readonly shown: () => Shown
    readonly said: (said: DeskSaid) => void
    // The rule for the secretary beside a page (`app/pages/src/dock.rs`): its say on `route`, the presses a hide of the
    // secretary about `about` from `under` leaves, and those an arrival at it leaves.
    readonly dock: (route: Route, say: DeskSay) => DockSaid
    readonly hidden: (about: string, under: Route, say: DeskSay) => Presses
    readonly went: (about: string, presses: Presses) => Presses
  }
  type Presses = Record<string, DockPress>

  export type Asks = { readonly ask: (json: string) => string; readonly running_kept: (json: string) => string }
  export type Glue = Asks & { readonly Desk: Class }

  // What the desk reads beside the address when it moves.
  export type Around = {
    // The history's entry before the reader's, told before the address moves.
    readonly behind: () => string | null
    readonly say: () => DeskSay
  }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`); serde prints the answer, so it needs
  // no decoder.
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  // `root` holds the part's place, an empty text, and the tiles the host draws around it. Each step's moves are handed
  // to `move` after its drawing is taken, so a move may step the desk again.
  type Class = new (flags: string) => Desk

  export const start = (glue: Glue, flags: DeskFlags, root: HTMLElement, move: (to: Navigate<string>) => void, around: Around): T => {
    const made = new glue.Desk(JSON.stringify(flags))
    // Set by the first step, which places the part. Serde prints it and the moves, so they need no decoder.
    let shown: Shown
    const part = (props: string): void => void (shown = JSON.parse(props))
    const dom = painter.create(
      root,
      (_kind, _key, props) => (part(props), document.createTextNode("")),
      painter.PLAIN,
      () => false,
      () => {},
      (_n, _kind, _key, props) => (part(props), true),
    )
    const step = (patches: Uint8Array | undefined): void => {
      if (patches === undefined) return
      dom.apply(patches)
      const moves: readonly Navigate<string>[] = JSON.parse(made.effects())
      moves.forEach(move)
    }
    step(made.first())
    const said = (s: DeskSaid): void => step(made.input(JSON.stringify(s)))
    const dock = (route: Route, say: DeskSay): DockSaid => ask(glue, { type: "Dock", route, say })
    return {
      changed: url => {
        said({ type: "Behind", address: around.behind() })
        step(made.changed(JSON.stringify(url)))
        said({ type: "Dock", dock: dock(shown.here.route, around.say()).dock })
      },
      room: ({ w, h }) => said({ type: "Room", w, h }),
      pulling: (before, after, by) => {
        const held: Shown = JSON.parse(made.pulling(before, after, JSON.stringify(by)))
        return held.drawing
      },
      pull: (before, after, by) => step(made.pull(before, after, JSON.stringify(by))),
      requested: (from, to) => step(made.requested(JSON.stringify({ from: from === null ? { type: "Outside" } : { type: "Tile", key: from }, to }))),
      drawing: () => shown.drawing,
      shown: () => shown,
      said,
      dock,
      hidden: (about, under, say) => ask(glue, { type: "Hidden", about, under, say }),
      went: (about, presses) => ask(glue, { type: "Went", about, presses }),
    }
  }
}
export default desk
