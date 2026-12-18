// Nothing is left out silently, and nothing left out fails a page: the page draws what could be read, and this line says what could not.

import { el, type Child } from "../view/dom"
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

  // Where a copy's reset stands: asked whether to, or running and not to be pressed again. A copy in neither is idle.
  export type Standing = "asking" | "running"
  type Standings = ReadonlyMap<string, Standing>
  type Stand = (chain: string, to: Standing | null) => void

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

  // A copy whose way out is a reset offers it where it is named, asks first what it drops, and is busy until it ends.
  const row = (standing: Standings, stand: Stand, reset: (chain: string) => void, refusals: Refusals) => (r: excluded.Row): HTMLElement => {
    const control = (): Child[] => {
      switch (standing.get(r.chain)) {
        case "running":
          return [el("button", { type: "button", class: "sincedismiss", disabled: true }, "Resetting this copy…")]
        case "asking": {
          const lost = refusals.loses(r.chain)
          const drops = lost === null ? "Every change not yet at the box" : `${lost} ${lost === 1 ? "change" : "changes"} not yet at the box`
          return [
            el("div", { class: "proposalconfirm" }, `Reset this copy from the box? ${drops} will be lost.`),
            el(
              "div",
              null,
              el("button", { type: "button", class: "act act-erase confirming", onclick: () => reset(r.chain) }, "Reset this copy"),
              " ",
              el("button", { type: "button", class: "act act-keep", onclick: () => stand(r.chain, null) }, "Keep this copy"),
            ),
          ]
        }
        case undefined:
          return [el("button", { type: "button", class: "sincedismiss", onclick: () => stand(r.chain, "asking") }, "Reset this copy from the box")]
      }
    }
    return el("li", { "data-row": r.chain }, el("code", null, r.chain), ` — ${r.why}`, ...(r.cure === "Reset" ? [" ", ...control()] : []))
  }

  export const view = (l: excluded.Left, standing: Standings, stand: Stand, reset: (chain: string) => void, refusals: Refusals, open: boolean): HTMLElement =>
    el("details", { open }, el("summary", null, `${l.said}.`), el("ul", null, ...l.objects.map(object(refusals)), ...l.chains.map(chain), ...l.rows.map(row(standing, stand, reset, refusals))))

  // Every reading may move what is left out, so the line is drawn again under a reader who opened it: it stays open.
  // The open state is the drawn <details> itself; a draw copies it into `open` before it replaces the line, so the
  // reader's tap needs no event to have run first. `open` keeps it while the line is not drawn.
  // `again` draws the last line anew, for what names its objects moved (`Refusals.named`).
  // A reset that fails is the caller's to say; the copy is idle again either way, and a press while one runs does nothing.
  export const install = (bar: HTMLElement, reset: (chain: string) => Promise<void>, refusals: Refusals, open: ui.Cell<boolean>): { readonly draw: (l: excluded.Left) => void; readonly again: () => void } => {
    let last = excluded.UNTOLD
    const standing = new Map<string, Standing>()
    const stand: Stand = (copy, to) => {
      if (to === null) standing.delete(copy)
      else standing.set(copy, to)
      draw(last)
    }
    const run = (copy: string): void => {
      if (standing.get(copy) === "running") return
      stand(copy, "running")
      void reset(copy).finally(() => stand(copy, null))
    }
    const draw = (l: excluded.Left): void => {
      last = l
      const drawn = bar.querySelector("details")
      if (drawn !== null) open.set(drawn.open)
      bar.hidden = l.said === ""
      bar.replaceChildren(...(l.said === "" ? [] : [view(l, standing, stand, run, refusals, open.get())]))
    }
    return { draw, again: () => draw(last) }
  }
}
export default leftout
