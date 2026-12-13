// The one stack of sheets (`app/pages/src/layers.rs`) and its edge in the browser. A sheet declares itself in the document
// with `data-sheet` (its name) and `data-opener` (the `data-field` that had the focus before it, none for the page); the
// stack orders the sheets, and this file does the three things the stack tells: Escape and a tap on the scrim ask the head to
// shut itself, a sheet that has gone gives its focus back, and a field in a sheet that has the keyboard hides the tab bar.

import loaded from "../pages/loaded"
import sources from "../prosopon/sources"
import { focusables } from "../view/focus"
import type { Opening, Sheeted, StackEvent, StackReading, StackTold } from "../wire/generated/pages"

export namespace layers {
  type Machine = InstanceType<typeof import("../pages/views.js").Stacking>

  const SHEETS: readonly Sheeted[] = ["Add", "Find", "Topic", "More"]
  const named = (sheet: Sheeted): HTMLElement | null => document.querySelector<HTMLElement>(`[data-sheet="${sheet}"]`)

  // The control that shuts a sheet: the one that names it in `data-dismisses`, else the header button of its disclosure,
  // which is open while the sheet is.
  const shut = (sheet: Sheeted, root: HTMLElement): void =>
    (document.querySelector<HTMLElement>(`[data-dismisses="${sheet}"]`) ?? root.querySelector<HTMLElement>('button[aria-expanded="true"]'))?.click()

  const opening = (root: HTMLElement): Opening => {
    const name = root.dataset.opener
    return name === undefined ? { type: "Page" } : { type: "Field", name }
  }

  // Focus is stranded when it fell to the body or sits in what no longer shows, as the sheet that went had it. A page
  // that took it in the same step, as one does for the key a palette row hands it, keeps it.
  const stranded = (): boolean => {
    const at = document.activeElement
    return at === null || at === document.body || (at instanceof HTMLElement && !at.checkVisibility())
  }

  const refocus = (opener: Opening): void => {
    if (opener.type === "Field" && stranded()) document.querySelector<HTMLElement>(`[data-field="${CSS.escape(opener.name)}"]`)?.focus()
  }

  const keyboard = (): void => {
    const field = document.activeElement?.closest('[data-sheet]:not([data-sheet=""])') !== null && document.activeElement instanceof HTMLElement && document.activeElement.matches("input, textarea")
    const up = sources.inset() > 0 && field
    document.documentElement.toggleAttribute("data-keyboard", up)
  }

  export const install = (): void => {
    void loaded.ready.then(glue => {
      const stack: Machine = new glue.Stacking()
      const step = (event: StackEvent): void => {
        const told: StackTold = JSON.parse(stack.step(JSON.stringify(event)))
        if (told.type === "Dismiss") {
          const root = named(told.sheet)
          if (root !== null) shut(told.sheet, root)
        } else if (told.type === "Focus") refocus(told.opener)
      }
      const order = (): readonly Sheeted[] => {
        const reading: StackReading = JSON.parse(stack.reading())
        return reading.sheets
      }
      const up = new Set<Sheeted>()
      // What the document shows is the truth, so a sheet drawn again, or restored with its page, is the same sheet.
      const look = (): void => {
        for (const sheet of SHEETS) {
          const root = named(sheet)
          if (root !== null && !up.has(sheet)) {
            up.add(sheet)
            step({ type: "Opened", sheet, opener: opening(root) })
            // The head takes the focus; a sheet that put it in a field of its own already has it.
            if (!root.contains(document.activeElement)) focusables(root)[0]?.focus()
          } else if (root === null && up.has(sheet)) {
            up.delete(sheet)
            step({ type: "Closed", sheet })
          }
        }
        keyboard()
      }
      new MutationObserver(look).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-sheet"] })
      look()
      document.addEventListener(
        "keydown",
        event => {
          if (event.isComposing || order().length === 0) return
          // A Typst editor with its completions open takes the Escape that closes them.
          if (event.key === "Escape" && document.querySelector(".typedoffer:not([hidden])") === null) {
            event.preventDefault()
            event.stopImmediatePropagation()
            step({ type: "Key", key: "Escape" })
          } else if (event.key === "Tab") {
            const head = order()[0]
            const root = head === undefined ? null : named(head)
            if (root !== null) trap(event, root)
          }
        },
        true,
      )
      document.addEventListener(
        "click",
        event => {
          if (event.target instanceof Element && event.target.closest(".sheet-layer > .scrim") !== null) step({ type: "Scrim" })
        },
        true,
      )
      document.addEventListener("focusin", keyboard)
      document.addEventListener("focusout", () => queueMicrotask(keyboard))
      sources.viewport(keyboard)
    })
  }

  // Tab goes to the head alone: it stays inside the head's own controls.
  const trap = (event: KeyboardEvent, root: HTMLElement): void => {
    const list = focusables(root)
    const first = list[0]
    const last = list[list.length - 1]
    if (first === undefined || last === undefined) return void event.preventDefault()
    const active = document.activeElement
    const inside = active instanceof Node && root.contains(active)
    if (event.shiftKey && (!inside || active === first)) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && (!inside || active === last)) {
      event.preventDefault()
      first.focus()
    }
  }
}
export default layers
