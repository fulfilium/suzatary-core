// A fulfillment in [0, 1] as a colour. The pie that draws it is `view/pie.ts`.

import tokens from "../view/tokens"

export namespace fulfillment {
  // The owner's scale as Typst samples it: linear in each OKLCH channel between the two stops either side of `v`,
  // and the end stop's colour at or past either end.
  export const lch = (v: number): tokens.Oklch => {
    const stops = tokens.fulfillment
    const past = stops.findIndex(s => s.at > v)
    if (past === -1) return (stops[stops.length - 1] ?? stops[0]).colour
    const [a, b] = [stops[past - 1], stops[past]]
    if (a === undefined || b === undefined) return stops[0].colour
    const t = (v - a.at) / (b.at - a.at)
    const at = (k: keyof tokens.Oklch) => a.colour[k] + (b.colour[k] - a.colour[k]) * t
    return { l: at("l"), c: at("c"), h: at("h") }
  }

  export const colour = (v: number): string => {
    const { l, c, h } = lch(v)
    return `oklch(${l.toFixed(3)}% ${c.toFixed(4)} ${h.toFixed(3)})`
  }
}
export default fulfillment
