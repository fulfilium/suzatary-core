// A QR code the Rust page encoded (`part::Part::Qr`), drawn as one SVG path of its dark modules.

import { svg } from "./dom"

export namespace qr {
  // A scanner needs a light margin of four modules on every side.
  const QUIET = 4

  export const view = (dark: readonly boolean[]): SVGSVGElement => {
    const width = Math.round(Math.sqrt(dark.length))
    const modules = dark.flatMap((d, i) => (d ? [`M${QUIET + (i % width)} ${QUIET + Math.floor(i / width)}h1v1h-1z`] : []))
    const side = width + 2 * QUIET
    return svg(
      "svg",
      { class: "pairqr", viewBox: `0 0 ${side} ${side}`, role: "img", "aria-label": "Pairing code for the Suzatary app", "shape-rendering": "crispEdges" },
      svg("path", { d: modules.join(""), fill: "currentColor" }),
    )
  }
}
export default qr
