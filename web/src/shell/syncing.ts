import { el } from "../view/dom"
import { percent } from "../view/format"
import pie from "../view/pie"
import settled from "../prosopon/settled"
import type { BarLine } from "../wire/generated/core"

export namespace syncing {
  type Syncing = Extract<BarLine, { readonly type: "Syncing" }>
  type Row =
    | { readonly type: "Syncing"; readonly node: HTMLElement; readonly pie: SVGSVGElement; readonly said: HTMLElement }
    | { readonly type: "Waiting"; readonly node: HTMLElement; readonly said: HTMLElement }

  const share = (l: Syncing): number => l.done / l.needed

  const row = (l: BarLine): Row => {
    const said = el("span", null, l.said)
    switch (l.type) {
      case "Syncing": {
        const mark = pie.view(share(l), pie.neutral, `${percent(share(l))} synced`)
        pie.watch(mark, share(l), pie.neutral)
        return { type: "Syncing", node: el("div", { class: "syncline" }, mark, said), pie: mark, said }
      }
      case "Waiting":
        return { type: "Waiting", node: el("div", { class: "syncline" }, said), said }
    }
  }

  // Whether `r` took `l` in place, as a row of its own kind does.
  const retold = (r: Row, l: BarLine): boolean => {
    if (r.type !== l.type) return false
    if (r.type === "Syncing" && l.type === "Syncing") pie.retarget(r.pie, share(l), pie.neutral, { type: "Settles" }, `${percent(share(l))} synced`)
    r.said.textContent = l.said
    return true
  }

  const gone = (r: Row): void => {
    if (r.type === "Syncing") settled.release(r.pie)
    r.node.remove()
  }

  // The first line in words, and how many stand behind it. The line keeps its pie from one update to the next, so the
  // pie settles to the new share.
  export const install = (bar: HTMLElement): ((lines: readonly BarLine[]) => void) => {
    const rest = el("span", { class: "syncrest" })
    bar.append(rest)
    let drawn: Row | undefined
    return ([first, ...others]) => {
      bar.hidden = first === undefined
      rest.textContent = others.length === 0 ? "" : ` and ${others.length} more`
      if (first !== undefined && drawn !== undefined && retold(drawn, first)) return
      if (drawn !== undefined) gone(drawn)
      drawn = first === undefined ? undefined : row(first)
      if (drawn !== undefined) rest.before(drawn.node)
    }
  }
}
export default syncing
