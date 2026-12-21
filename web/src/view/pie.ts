// A fraction in [0, 1] as the app's one mark: typst-design's `pie`, drawn in SVG to its geometry, so a pie here and
// one in a Typst page are the same mark. Its colour says what kind of fraction it is, and nothing else does.

import { svg } from "./dom"
import fulfillment from "../todo/fulfillment"
import loaded from "../pages/loaded"
import settled from "../prosopon/settled"
import type { PieKind, PieMotion } from "../wire/generated/pages"

export namespace pie {
  // A judgement (a todo's fulfillment, an allowance left) wears the fulfillment scale at its own value; anything else
  // (a sync's progress, a share of a whole) wears the one neutral accent, so a pull at 10% never looks urgent.
  export type Kind = PieKind

  export const judgement: Kind = { type: "Judgement" }
  export const neutral: Kind = { type: "Neutral" }

  export const SIZE = 14

  // The package's outline, as a share of the size.
  const EDGE = 0.067

  // Filled clockwise from twelve o'clock on a faint disc of its own colour, outlined thin in it: the wedge is a dash of
  // length `share` on a circle of path length 1.
  export const view = (share: number, kind: Kind, said: string | null, size: number = SIZE): SVGSVGElement => {
    const c = size / 2
    const edge = size * EDGE
    const ink = kind.type === "Judgement" ? { class: "pie", style: `color:${fulfillment.colour(share)}` } : { class: "pie pieneutral", style: null }
    return svg(
      "svg",
      { ...ink, viewBox: `0 0 ${size} ${size}`, width: size, height: size, ...(said === null ? { "aria-hidden": "true" } : { role: "img", "aria-label": said }) },
      svg("circle", { class: "pietrack", cx: c, cy: c, r: c }),
      svg("circle", {
        class: "piefill",
        cx: c,
        cy: c,
        r: c / 2,
        pathLength: 1,
        "stroke-width": c,
        "stroke-dasharray": `${share} 1`,
        transform: `rotate(-90 ${c} ${c})`,
      }),
      svg("circle", { class: "pieline", cx: c, cy: c, r: c - edge / 2, "stroke-width": edge }),
    )
  }

  // The same pie at another share, in place.
  export const set = (el: SVGSVGElement, share: number): void => {
    el.querySelector(".piefill")?.setAttribute("stroke-dasharray", `${share} 1`)
    if (!el.classList.contains("pieneutral")) el.style.color = fulfillment.colour(share)
  }

  const mark = (kind: Kind): settled.Mark => ({ kind: kind.type, paint: (el, share) => void (el instanceof SVGSVGElement && set(el, share)) })

  // A pie that settles to a new share (`prosopon/settled.ts`) instead of jumping, once the views module is here.
  export const watch = (el: SVGSVGElement, share: number, kind: Kind): void => settled.watch(el, share, mark(kind))

  // Whether the node is a pie of this kind that is watched, now drawn at `share` and read as `said`; else the page draws it again.
  export const retarget = (el: Node, share: number, kind: Kind, motion: PieMotion, said: string): boolean => {
    const glue = loaded.peek()
    const how: settled.Motion = glue === null || motion.type === "Follows" ? { type: "Follows" } : { type: "Settles", make: () => new glue.Settling() }
    const moved = settled.retarget(el, share, kind.type, how)
    if (moved && el instanceof Element) el.setAttribute("aria-label", said)
    return moved
  }

  // The loading mark is this pie, in the accent since a wait judges nothing: it fills and fades again and again, and
  // with reduced motion stands half full (`.piewait` in style.css).
  export const waiting = (): SVGSVGElement => {
    const p = view(0.5, neutral, null)
    p.classList.add("piewait")
    return p
  }
}
export default pie
