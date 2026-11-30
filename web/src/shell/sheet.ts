// The one sheet over the page, the palette or the shortcuts: a Rust program (`app/pages/src/sheet.rs`) drawn into `#sheet`.
// This holds the box, the focus and the keys the page below gave up; what the sheet says and does is the program's.

import type { SheetFlags } from "../wire/generated/pages"
import program from "../pages/program"
import { byId } from "../view/dom"
import { capture } from "../view/focus"
import address from "./address"
import { answers, keyTarget, setKeyTarget } from "./keyboard"
import type { Sheets } from "./keyboard"

export namespace sheet {
  type Open = { readonly kind: SheetFlags["type"]; readonly letgo: () => void }

  let open: Open | null = null
  // Which opening is current, so a module that arrives late opens nothing over a newer one.
  let opening = 0

  // `flags` is read after what was open is let go, so the page below holds the keys again when it is asked what it answers.
  const show = async (flags: () => SheetFlags): Promise<void> => {
    const mine = ++opening
    open?.letgo()
    const box = byId("sheet")
    const below = keyTarget()
    const opened = flags()
    let letgo = (): void => {}
    const placed: program.Placed = {
      opens: () => "Over",
      shown: () => "Drawn",
      hear: () => () => {},
      request: (to) => address.navigate(to),
      release: () => letgo(),
    }
    const draw = await program.mount("SheetPage", opened, { box: () => box, placed })
    if (mine !== opening) return
    // The focus is taken before the sheet draws its field, so it goes back to where it was.
    const free = capture(box)
    const mounted = draw(box)
    let letGone = false
    letgo = () => {
      if (letGone) return
      letGone = true
      // A field of the sheet would keep the focus a page asks for in its next step.
      if (document.activeElement instanceof HTMLElement && box.contains(document.activeElement)) document.activeElement.blur()
      free()
      setKeyTarget(below)
      open = null
      // Not inside the step that asked for it.
      queueMicrotask(() => (mounted.destroy(), box.replaceChildren()))
    }
    open = { kind: opened.type, letgo }
  }

  export const sheets: Sheets = {
    find: () => void show(() => ({ type: "Find", keys: answers() })),
    keys: () => (open?.kind === "Keys" ? open.letgo() : void show(() => ({ type: "Keys" }))),
  }
}
export default sheet
