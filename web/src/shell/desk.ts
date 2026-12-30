// The host of the app's one application, the desk (`app/pages/src/desk.rs`): its view is one part, the `Shown` that the
// framework's tiles host (`../prosopon/tiles`) draws from its props alone.

import type { DeskFlags, DeskLeaf, DeskSaid, Navigate, ShellAsk, Shown } from "../wire/generated/pages"
import type { Desk } from "../pages/views"
import painter from "../prosopon/painter"
import type { tiles } from "../prosopon/tiles"

export namespace desk {
  // The framework's circuit, with what stands around the drawing.
  export type T = tiles.Circuit<DeskLeaf> & {
    // What the view carries now.
    readonly shown: () => Shown
    // Closes the pane of the application whose first page is at `app`.
    readonly close: (app: string) => void
    // The reference the secretary beside a page is about: `named` is the one a page says for itself.
    readonly subject: (chain: string, named: string | null) => string | null
  }

  export type Asks = { readonly ask: (json: string) => string; readonly running_kept: (json: string) => string }
  export type Glue = Asks & { readonly Desk: Class }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`); serde prints the answer, so it needs
  // no decoder.
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  // `root` holds the part's place, an empty text, and the tiles the host draws around it. Each step's moves are handed
  // to `move` after its drawing is taken, so a move may step the desk again.
  type Class = new (flags: string) => Desk

  export const start = (glue: Glue, flags: DeskFlags, root: HTMLElement, move: (to: Navigate<string>) => void): T => {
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
    return {
      changed: url => step(made.changed(JSON.stringify(url))),
      room: ({ w, h }) => said({ type: "Room", w, h }),
      close: app => said({ type: "Close", app }),
      pulling: (before, after, by) => JSON.parse(made.pulling(before, after, JSON.stringify(by))),
      pull: (before, after, by) => step(made.pull(before, after, JSON.stringify(by))),
      requested: (from, to) => step(made.requested(JSON.stringify({ from: from === null ? { type: "Outside" } : { type: "Tile", key: from }, to }))),
      drawing: () => shown.drawing,
      shown: () => shown,
      subject: (chain, named) => ask(glue, { type: "Subject", route: shown.about.route, chain, named }),
    }
  }
}
export default desk
