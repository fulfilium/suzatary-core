// The window's chrome, as the wide rules of `style.css` read it (`Chrome` in `app/pages/src/dock.rs`): an input of the
// pages, never a rule that hides a door.

import tokens from "../view/tokens"
import type { Chrome } from "../wire/generated/pages"

export namespace width {
  const wide = window.matchMedia(`(min-width: ${tokens.measure.wide / 16}rem)`)

  export const now = (): Chrome => (wide.matches ? "Wide" : "Phone")

  export const hear = (heard: () => void): (() => void) => {
    wide.addEventListener("change", heard)
    return () => wide.removeEventListener("change", heard)
  }
}
export default width
