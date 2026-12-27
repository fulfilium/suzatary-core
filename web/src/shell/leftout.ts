// What a person must know or can act on of what this device could not read or send, in their words. The names of what was
// left out are in Settings (`device` in `app/pages/src/settings.rs`).

import { el, type Child } from "../view/dom"
import excluded from "../stores/excluded"
import type { Left, Notice } from "../wire/generated/core"
import type ui from "../app/ui"

export namespace leftout {
  // What the line needs to name a refusal by what the person did, and to say what its way out costs.
  type Refusals = {
    // What the person did, as the core spells it, for an object the box refused.
    readonly named: (name: string) => string | null
    // How many unsent changes a reset of `copy` drops, where that is known.
    readonly loses: (copy: string) => number | null
    // Reset `copy` from the box, letting go of the refused write.
    readonly letGo: (copy: string) => void
  }

  // Where a copy's reset stands: asked whether to, or running and not to be pressed again. A copy in neither is idle.
  type Standing = "asking" | "running"
  type Standings = ReadonlyMap<string, Standing>
  type Stand = (chain: string, to: Standing | null) => void

  const refused = (refusals: Refusals) => (x: Extract<Notice, { type: "Refused" }>): HTMLElement => {
    const lost = refusals.loses(x.copy)
    const drops = lost === null ? "every change not yet at the box" : `${lost} unsent ${lost === 1 ? "change" : "changes"}`
    return el(
      "li",
      null,
      el("strong", null, refusals.named(x.name) ?? `A change to ${x.of}`),
      `: the box refused it: ${x.why}.`,
      x.resting === 0 ? "" : ` ${x.resting} later ${x.resting === 1 ? "change waits" : "changes wait"} on it.`,
      " ",
      el("button", { type: "button", class: "sincedismiss", onclick: () => refusals.letGo(x.copy) }, `Let go of it (drops ${drops})`),
    )
  }

  // A copy whose way out is a reset offers it where it is named, asks first what it drops, and is busy until it ends.
  const row = (standing: Standings, stand: Stand, reset: (chain: string) => void, refusals: Refusals) => (r: Extract<Notice, { type: "Reset" }>): HTMLElement => {
    const control = (): Child[] => {
      switch (standing.get(r.copy)) {
        case "running":
          return [el("button", { type: "button", class: "sincedismiss", disabled: true }, "Resetting this copy…")]
        case "asking": {
          const lost = refusals.loses(r.copy)
          const drops = lost === null ? "Every change not yet at the box" : `${lost} ${lost === 1 ? "change" : "changes"} not yet at the box`
          return [
            el("div", { class: "proposalconfirm" }, `Reset this copy from the box? ${drops} will be lost.`),
            el(
              "div",
              { class: "answers" },
              el("button", { type: "button", class: "act act-erase confirming", onclick: () => reset(r.copy) }, "Reset this copy"),
              el("button", { type: "button", class: "act act-keep", onclick: () => stand(r.copy, null) }, "Keep this copy"),
            ),
          ]
        }
        case undefined:
          return [el("button", { type: "button", class: "sincedismiss", onclick: () => stand(r.copy, "asking") }, "Reset this copy from the box")]
      }
    }
    return el("li", { "data-row": r.copy }, r.words, " ", ...control())
  }

  const notice = (standing: Standings, stand: Stand, reset: (copy: string) => void, refusals: Refusals) => (n: Notice): HTMLElement => {
    switch (n.type) {
      case "Refused":
        return refused(refusals)(n)
      case "Reset":
        return row(standing, stand, reset, refusals)(n)
      case "Told":
        return el("li", null, n.words)
    }
  }

  const view = (l: Left, standing: Standings, stand: Stand, reset: (chain: string) => void, refusals: Refusals, open: boolean): HTMLElement =>
    el("details", { open }, el("summary", null, `${l.said}.`), el("ul", null, ...l.notices.map(notice(standing, stand, reset, refusals))))

  // Every reading may move what is left out, so the line is drawn again under a reader who opened it: it stays open.
  // The open state is the drawn <details> itself; a draw copies it into `open` before it replaces the line, so the
  // reader's tap needs no event to have run first. `open` keeps it while the line is not drawn.
  // `again` draws the last line anew, for what names its objects moved (`Refusals.named`).
  // A reset that fails is the caller's to say; the copy is idle again either way, and a press while one runs does nothing.
  export const install = (bar: HTMLElement, reset: (chain: string) => Promise<void>, refusals: Refusals, open: ui.Cell<boolean>): { readonly draw: (l: Left) => void; readonly again: () => void } => {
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
    const draw = (l: Left): void => {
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
