import { el } from "../view/dom"
import { percent } from "../view/format"
import pie from "../view/pie"
import type { BarLine } from "../stores/core"

export namespace syncing {
  const line = (l: BarLine): Node => {
    const share = l.done / l.needed
    return el("div", { class: "syncline" }, pie.view(share, pie.neutral, `${percent(share)} synced`), el("span", null, l.said))
  }

  export const install = (bar: HTMLElement): ((lines: readonly BarLine[]) => void) => lines => {
    bar.hidden = lines.length === 0
    bar.replaceChildren(...lines.map(line))
  }
}
export default syncing
