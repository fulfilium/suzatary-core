// The system's marks: the outline of capsules and the diamond.

import { el, svg } from "./dom"

export namespace marks {
  const capsule = { fill: "none", "stroke-width": 4, "stroke-linecap": "round", "stroke-dasharray": "4 8" }

  export const outline = (): SVGSVGElement =>
    svg("svg", { class: "outline", "aria-hidden": "true" }, svg("rect", { width: "100%", height: "100%", rx: 14, ...capsule }))

  export const diamond = (): HTMLElement => el("span", { class: "diamond", "aria-hidden": "true" })
}
export default marks
