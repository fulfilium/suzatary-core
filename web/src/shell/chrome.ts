import type { Door, LiveLine, NavView, StaleBanner } from "../wire/generated/pages"
import data from "../algebra/data"
import type excluded from "../stores/excluded"
import type shell from "../app/shell"

export namespace chrome {
  // The header's rules are the views module's (`app/pages/src/header.rs`, `stale.rs`); the rest is what the tab holds.
  // `beside` is none where the drawing on screen draws the secretary.
  export type Chrome = {
    nav: NavView
    beside: Door
    live: LiveLine
    stale: StaleBanner
    excluded: excluded.Left
    signing: Signing
    build: shell.Line
  }
  // What the page says of this browser's key: nothing, or why it only reads.
  export type Signing = { said: string | null }
  export type Paint = { [K in keyof Chrome]: (now: Chrome[K], was: Chrome[K] | null) => void }

  // A part is painted only when its value moved, so a tip heard never rebuilds the nav under a finger.
  export const painter = (paint: Paint): ((c: Chrome) => void) => {
    let was: Chrome | null = null
    const part = <K extends keyof Chrome>(k: K, now: Chrome): void => {
      const w = was === null ? null : was[k]
      if (w === null || !data.same(w, now[k])) paint[k](now[k], w)
    }
    return now => {
      part("nav", now)
      part("beside", now)
      part("live", now)
      part("stale", now)
      part("excluded", now)
      part("signing", now)
      part("build", now)
      was = now
    }
  }
}
export default chrome
