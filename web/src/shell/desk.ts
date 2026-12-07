// The host of the app's one application, the desk (`app/pages/src/desk.rs`): its view is one part, the drawing that
// `tiles.ts` draws from its props alone.

import type { DeskFlags, DeskOrigin, DeskSaid, DeskSay, DockPress, DockSaid, Drawing, Drawn, Navigate, Route, ShellAsk, Undrawn } from "../wire/generated/pages"
import type { Desk } from "../pages/views"
import painter from "../prosopon/painter"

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
    // Which of the running pages `at` keeps (`tiles::kept`): each it draws and the `keep` drawn last of those behind,
    // under the leaf each takes; the rest are let go.
    readonly kept: <T>(running: readonly T[], of: (t: T) => Running, at: Drawing) => Kept<T>
  }
  export type Presses = Record<string, DockPress>

  // `seen` counts the host's drawings when the page was last drawn; `key` is the leaf it drew last.
  export type Running = { readonly type: "Waiting" } | { readonly type: "Mounted"; readonly key: number; readonly page: string; readonly seen: number }
  type Fate = { readonly type: "Drawn" | "Hidden"; readonly at: number } | { readonly type: "Gone" }
  type Held<T, L> = ReadonlyMap<number, { readonly tile: T; readonly leaf: L }>
  export type Kept<T> = { readonly drawn: Held<T, Drawn>; readonly hidden: Held<T, Undrawn>; readonly gone: readonly T[] }

  export type Asks = { readonly ask: (json: string) => string; readonly running_kept: (json: string) => string }
  export type Glue = Asks & { readonly Desk: Class }

  // A question of the views module beside its programs (`app/pages/src/shell.rs`); serde prints the answer, so it needs
  // no decoder.
  export const ask = <A>(glue: Asks, q: ShellAsk): A => JSON.parse(glue.ask(JSON.stringify(q)))

  // `root` holds the part's place, an empty text, and the tiles `tiles.ts` draws around it. Each step's moves are handed
  // to `move` after its drawing is taken, so a move may step the desk again.
  export type Class = new (flags: string) => Desk

  const leafOf = (w: Drawn | Undrawn) => ({ key: w.key, page: w.page })

  const kept = <T>(glue: Asks, running: readonly T[], of: (t: T) => Running, at: Drawing): Kept<T> => {
    const fates: readonly Fate[] = JSON.parse(
      glue.running_kept(JSON.stringify({ running: running.map(of), tiles: at.tiles.map(leafOf), behind: at.behind.map(leafOf), keep: at.keep })),
    )
    const drawn = new Map<number, { tile: T; leaf: Drawn }>()
    const hidden = new Map<number, { tile: T; leaf: Undrawn }>()
    const gone: T[] = []
    running.forEach((tile, i) => {
      const f = fates[i]
      const w = f?.type === "Drawn" ? at.tiles[f.at] : undefined
      const b = f?.type === "Hidden" ? at.behind[f.at] : undefined
      if (w !== undefined) drawn.set(w.key, { tile, leaf: w })
      else if (b !== undefined) hidden.set(b.key, { tile, leaf: b })
      else gone.push(tile)
    })
    return { drawn, hidden, gone }
  }

  export const start = (glue: Glue, flags: DeskFlags, root: HTMLElement, move: (to: Navigate<string>) => void): T => {
    const made = new glue.Desk(JSON.stringify(flags))
    // Set by the first step, which places the part. Serde prints it and the moves, so they need no decoder.
    let drawn: Drawing
    const part = (props: string): void => void (drawn = JSON.parse(props))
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
    return {
      changed: url => step(made.changed(JSON.stringify(url))),
      requested: (from, to) => step(made.requested(JSON.stringify({ from, to }))),
      said: said => step(made.input(JSON.stringify(said))),
      drawing: () => drawn,
      dock: (route, say) => ask(glue, { type: "Dock", route, say }),
      hidden: (about, under, say) => ask(glue, { type: "Hidden", about, under, say }),
      went: (about, presses) => ask(glue, { type: "Went", about, presses }),
      kept: (running, of, at) => kept(glue, running, of, at),
    }
  }
}
export default desk
