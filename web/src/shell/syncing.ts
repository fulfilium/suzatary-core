import { el } from "../view/dom"
import { percent } from "../view/format"
import pie from "../view/pie"
import settled from "../view/settled"
import type { BarLine } from "../stores/core"

export namespace syncing {
  type Row = { readonly node: HTMLElement; readonly pie: SVGSVGElement; readonly said: HTMLElement }

  const share = (l: BarLine): number => l.done / l.needed

  const row = (l: BarLine): Row => {
    const mark = pie.view(share(l), pie.neutral, `${percent(share(l))} synced`)
    settled.watch(mark, share(l), pie.neutral)
    const said = el("span", null, l.said)
    return { node: el("div", { class: "syncline" }, mark, said), pie: mark, said }
  }

  // Each line keeps its pie from one update to the next, so the pie settles to the new share.
  export const install = (bar: HTMLElement): ((lines: readonly BarLine[]) => void) => {
    const rows: Row[] = []
    return lines => {
      bar.hidden = lines.length === 0
      lines.forEach((l, i) => {
        const r = rows[i]
        if (r === undefined) {
          const made = row(l)
          rows.push(made)
          bar.append(made.node)
          return
        }
        settled.retarget(r.pie, share(l), pie.neutral, { type: "Settles" }, `${percent(share(l))} synced`)
        r.said.textContent = l.said
      })
      rows.splice(lines.length).forEach(r => (settled.release(r.pie), r.node.remove()))
    }
  }
}
export default syncing
