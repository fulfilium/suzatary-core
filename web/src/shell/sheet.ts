// The one sheet over the page, the palette or the shortcuts: a Rust program (`app/pages/src/sheet.rs`) drawn into `#sheet`.
// This holds the box and the keys the page below gave up; what the sheet says and does is the program's, and its focus is the stack's (`prosopon/layers.ts`).

import type { Navigate, SheetFlags } from "../wire/generated/pages"
import program from "../pages/program"
import { byId } from "../view/dom"
import { answers, keyTarget, setKeyTarget } from "./keyboard"
import type { Sheets } from "./keyboard"

export namespace sheet {
  type Open = { readonly kind: SheetFlags["type"]; readonly letgo: () => void }

  let open: Open | null = null
  // Which opening is current, so a module that arrives late opens nothing over a newer one.
  let opening = 0

  // `flags` is read after what was open is let go, so the page below holds the keys again when it is asked what it answers.
  const show = async (request: (to: Navigate<string>) => void, flags: () => SheetFlags): Promise<void> => {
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
      request,
    }
    const draw = await program.mount("SheetPage", opened, { box: () => box, placed })
    if (mine !== opening) return
    const mounted = draw(box)
    let letGone = false
    letgo = () => {
      if (letGone) return
      letGone = true
      setKeyTarget(below)
      open = null
      // Not inside the step that asked for it.
      queueMicrotask(() => (mounted.destroy(), box.replaceChildren()))
    }
    open = { kind: opened.type, letgo }
  }

  // `request` is the desk's, which the bar's tabs ask too.
  export const sheets = (request: (to: Navigate<string>) => void): Sheets => {
    byId("sheet").addEventListener("shut", () => open?.letgo())
    return {
      find: () => void show(request, () => ({ type: "Find", keys: answers() })),
      keys: () => (open?.kind === "Keys" ? open.letgo() : void show(request, () => ({ type: "Keys" }))),
      request,
    }
  }
}
export default sheet
