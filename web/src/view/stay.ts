// A press on a control that moved in the last 500 ms is the person's second aim at what stood there before, so it is no press.

export namespace stay {
  export const WINDOW_MS = 500

  // Where an act's own row stood and when it was pressed: what is at or below `top` moves up once the row leaves.
  export type Moved = { readonly at: number; readonly top: number }

  export type Press = { readonly at: number; readonly top: number }

  export const drops = (moved: Moved | null, press: Press): boolean => moved !== null && press.at - moved.at < WINDOW_MS && press.top >= moved.top

  const control = (t: EventTarget | null): Element | null => (t instanceof Element ? t.closest("button, a[href], [data-intent]") : null)

  // An act on a line opened in place takes the line off the list, so the press itself marks where the list will close up.
  // Keys are not guarded: focus does not move under a finger, and a keyboard's click has no detail.
  export const install = (): void => {
    let moved: Moved | null = null
    document.addEventListener(
      "click",
      ev => {
        const c = control(ev.target)
        if (c === null || ev.detail === 0) return
        if (drops(moved, { at: ev.timeStamp, top: c.getBoundingClientRect().top })) return void (ev.stopImmediatePropagation(), ev.preventDefault())
        const panel = c.closest(".rowopen")
        if (panel !== null && c.classList.contains("act")) moved = { at: ev.timeStamp, top: panel.getBoundingClientRect().top }
      },
      { capture: true },
    )
  }
}
export default stay
