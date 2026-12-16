// Nothing is left out silently, and nothing left out fails a page: the page draws what could be read, and this line says what could not.

import { el } from "../view/dom"
import excluded from "../stores/excluded"
import type ui from "../app/ui"

export namespace leftout {
  // What the line needs to name a refusal by what the person did, and to say what its way out costs.
  export type Refusals = {
    // What the person did, as the core spells it, for an object the box refused.
    readonly named: (name: string) => string | null
    // How many unsent changes a reset of `copy` drops, where that is known.
    readonly loses: (copy: string) => number | null
    // Reset `copy` from the box, letting go of the refused write.
    readonly letGo: (copy: string) => void
  }

  const object = (refusals: Refusals) => (x: excluded.Left1): HTMLElement => {
    const copy = x.cure?.copy
    const lost = copy === undefined ? null : refusals.loses(copy)
    const press = el(
      "button",
      { type: "button", class: "sincedismiss" },
      `Let go of it, and reset this copy from the box (drops ${lost === null ? "every change not yet at the box" : `${lost} unsent ${lost === 1 ? "change" : "changes"}`})`,
    )
    press.addEventListener("click", () => (copy === undefined ? undefined : refusals.letGo(copy)))
    const said = refusals.named(x.name)
    return el(
      "li",
      null,
      said === null ? el("code", null, x.name) : el("strong", null, said),
      ` — ${x.why}`,
      x.resting.length === 0 ? "" : ` (${x.resting.length} resting on it: ${x.resting.map(n => `${n.slice(0, 12)}…`).join(", ")})`,
      ...(x.cure === null ? [] : [" ", press]),
    )
  }

  const chain = (c: excluded.Chain): HTMLElement => el("li", { "data-chain": c.chain }, el("code", null, c.chain), ` — ${c.why}`)

  // A copy whose way out is a reset offers it where it is named, in words that say it writes over that copy.
  const row = (reset: (chain: string) => void) => (r: excluded.Row): HTMLElement => {
    const press = el("button", { type: "button", class: "sincedismiss" }, "Write over this copy from the box")
    press.addEventListener("click", () => reset(r.chain))
    return el("li", { "data-row": r.chain }, el("code", null, r.chain), ` — ${r.why}`, ...(r.cure === "Reset" ? [" ", press] : []))
  }

  export const view = (l: excluded.Left, reset: (chain: string) => void, refusals: Refusals, open: boolean): HTMLElement =>
    el("details", { open }, el("summary", null, `${l.said}.`), el("ul", null, ...l.objects.map(object(refusals)), ...l.chains.map(chain), ...l.rows.map(row(reset))))

  // Every reading may move what is left out, so the line is drawn again under a reader who opened it: it stays open.
  // The open state is the drawn <details> itself; a draw copies it into `open` before it replaces the line, so the
  // reader's tap needs no event to have run first. `open` keeps it while the line is not drawn.
  // `again` draws the last line anew, for what names its objects moved (`Refusals.named`).
  export const install = (bar: HTMLElement, reset: (chain: string) => void, refusals: Refusals, open: ui.Cell<boolean>): { readonly draw: (l: excluded.Left) => void; readonly again: () => void } => {
    let last = excluded.UNTOLD
    const draw = (l: excluded.Left): void => {
      last = l
      const drawn = bar.querySelector("details")
      if (drawn !== null) open.set(drawn.open)
      bar.hidden = l.said === ""
      bar.replaceChildren(...(l.said === "" ? [] : [view(l, reset, refusals, open.get())]))
    }
    return { draw, again: () => draw(last) }
  }
}
export default leftout
