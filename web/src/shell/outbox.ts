// The one standing mark of what this device holds that the box has not taken or has refused, from any replica. The words
// and the place each item opens are the core's (`outbox.rs`); this only paints them.

import { el } from "../view/dom"
import type { OutboxMark } from "../wire/generated/pages"

export namespace outbox {
  const letGoButton = (id: string, letGo: (id: string) => void): HTMLElement => {
    const press = el("button", { type: "button", class: "act act-letgo" }, "Let it go")
    press.addEventListener("click", () => letGo(id))
    return press
  }

  // A redraw keeps the list as its element stands. A list that was cleared comes back closed.
  export const install = (bar: HTMLElement, letGo: (id: string) => void): { readonly draw: (mark: OutboxMark) => void } => {
    const draw = (mark: OutboxMark): void => {
      bar.hidden = mark.type === "Clear"
      if (mark.type === "Clear") return bar.replaceChildren()
      const list = el(
        "details",
        { open: bar.querySelector("details")?.open ?? false },
        el("summary", null, mark.said),
        el("ul", null, ...mark.entries.map(e => el("li", null, `${e.words} `, el("a", { href: e.href }, "Open"), ...e.typed.map(words => el("div", { class: "turntext" }, words)), ...(e.let_go === null ? [] : [el("div", null, letGoButton(e.let_go, letGo))])))),
      )
      bar.replaceChildren(list)
    }
    return { draw }
  }
}
export default outbox
