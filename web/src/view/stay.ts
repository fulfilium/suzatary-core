// A press on a control that moved in the last 500 ms is the person's second aim at what stood there before, so it is no press.

export namespace stay {
  export const WINDOW_MS = 500

  // Where an element left the page and when: what stood at or below `top` has moved up since.
  export type Moved = { readonly at: number; readonly top: number }

  export type Press = { readonly at: number; readonly top: number }

  export const drops = (moved: Moved | null, press: Press): boolean => moved !== null && press.at - moved.at < WINDOW_MS && press.top >= moved.top

  const control = (t: EventTarget | null): Element | null => (t instanceof Element ? t.closest("button, a[href], [data-intent]") : null)

  const element = (n: Node | null): Element | null => (n === null ? null : n instanceof Element ? n : element(n.nextSibling))

  // The line a removal left: the top of what followed the removed node, or the bottom of its parent.
  const line = (r: MutationRecord): number => (r.target instanceof Element ? (element(r.nextSibling)?.getBoundingClientRect().top ?? r.target.getBoundingClientRect().bottom) : Infinity)

  // Only a removal that follows a press of the person's own counts: what a reading moves is the updates gate's, not this guard's.
  // Keys are not guarded: focus does not move under a finger, and a keyboard's click has no detail.
  export const install = (root: Node, now: () => number = () => performance.now()): void => {
    let pressed = -Infinity
    let moved: Moved | null = null
    new MutationObserver(records => {
      const lines = records.filter(r => [...r.removedNodes].some(n => n instanceof Element)).map(line)
      if (lines.length > 0 && now() - pressed < WINDOW_MS) moved = { at: now(), top: Math.min(...lines) }
    }).observe(root, { childList: true, subtree: true })
    document.addEventListener(
      "click",
      ev => {
        const c = control(ev.target)
        if (c === null || ev.detail === 0) return
        if (drops(moved, { at: ev.timeStamp, top: c.getBoundingClientRect().top })) return void (ev.stopImmediatePropagation(), ev.preventDefault())
        pressed = ev.timeStamp
      },
      { capture: true },
    )
  }
}
export default stay
