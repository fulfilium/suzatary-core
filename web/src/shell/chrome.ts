import type { NavView, StaleBanner } from "../wire/generated/pages"
import data from "../algebra/data"

export namespace chrome {
  // What the shell itself paints round the pages: the sections' bar and the line that dates a stale list, each a rule of
  // the views module (`app/pages/src/shell.rs`, `stale.rs`).
  export type Chrome = {
    nav: NavView
    stale: StaleBanner
  }
  type Paint = { [K in keyof Chrome]: (now: Chrome[K], was: Chrome[K] | null) => void }

  // A part is painted only when its value moved, so a tip heard never rebuilds the nav under a finger.
  export const painter = (paint: Paint): ((c: Chrome) => void) => {
    let was: Chrome | null = null
    const part = <K extends keyof Chrome>(k: K, now: Chrome): void => {
      const w = was === null ? null : was[k]
      if (w === null || !data.same(w, now[k])) paint[k](now[k], w)
    }
    return now => {
      part("nav", now)
      part("stale", now)
      was = now
    }
  }
}
export default chrome
