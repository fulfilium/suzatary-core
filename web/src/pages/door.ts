// What this application gives the painter for a block and for the addresses a view may name.

import type painter from "../prosopon/painter"
import blocks from "../app/blocks"
import { richOrText } from "../rich"

// A block is typst's HTML, placed only through `rich.ts`, the one door from a string to markup.
export const door: painter.Door = {
  plain: text => richOrText(null, text, { class: "block" }),
  held: key => blocks.held(key).then(html => (html === null ? null : fallback => richOrText(html, fallback, { class: "block" }))),
  owns: path => path.startsWith("/api/") && !path.startsWith("//"),
}
export default door
