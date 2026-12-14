// Nothing is left out silently, and nothing left out fails a page: the page draws what could be read, and this line says what could not.

import { el } from "../view/dom"
import excluded from "../stores/excluded"
import type ui from "../app/ui"

export namespace leftout {
  // The Prodrome's words for an object the box refused (`Absent::Refused`); a refusal has one way out, to let go of it.
  const REFUSED = "was refused by the remote"

  const object = (letGo: () => void) => (x: excluded.Excluded): HTMLElement => {
    const press = el("button", { type: "button", class: "sincedismiss" }, "Let go of it, and reset this copy from the box")
    press.addEventListener("click", letGo)
    return el(
      "li",
      null,
      el("code", null, x.name),
      ` — ${x.why}`,
      x.resting.length === 0 ? "" : ` (${x.resting.length} resting on it: ${x.resting.map(n => `${n.slice(0, 12)}…`).join(", ")})`,
      ...(x.why.startsWith(REFUSED) ? [" ", press] : []),
    )
  }

  const chain = (c: excluded.Chain): HTMLElement => el("li", { "data-chain": c.chain }, el("code", null, c.chain), ` — ${c.why}`)

  // A copy whose way out is a reset offers it where it is named, in words that say it writes over that copy.
  const row = (reset: (chain: string) => void) => (r: excluded.Row): HTMLElement => {
    const press = el("button", { type: "button", class: "sincedismiss" }, "Write over this copy from the box")
    press.addEventListener("click", () => reset(r.chain))
    return el("li", { "data-row": r.chain }, el("code", null, r.chain), ` — ${r.why}`, ...(r.cure === "Reset" ? [" ", press] : []))
  }

  // A <details> drawn as `open` holds it, so a line drawn again under a reader who opened it stays open.
  export const view = (l: excluded.Left, reset: (chain: string) => void, letGo: () => void, open: ui.Cell<boolean>): HTMLElement => {
    const d = el("details", { open: open.get() }, el("summary", null, `${l.said}.`), el("ul", null, ...l.objects.map(object(letGo)), ...l.chains.map(chain), ...l.rows.map(row(reset))))
    d.addEventListener("toggle", () => (d.isConnected ? open.set(d.open) : undefined))
    return d
  }

  // Every reading may move what is left out, so the line is drawn again under a reader who opened it: it stays open.
  export const install = (bar: HTMLElement, reset: (chain: string) => void, letGo: () => void, open: ui.Cell<boolean>): ((l: excluded.Left) => void) => l => {
    bar.hidden = l.said === ""
    bar.replaceChildren(...(l.said === "" ? [] : [view(l, reset, letGo, open)]))
  }
}
export default leftout
