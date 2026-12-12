// Where a page's scroll box came to rest (`Local::Rested`), and the move that puts it back (`Effect::Restore`). What is
// kept, and when it is put back, is the page's rule (`app/pages/src/restore.rs`); which of its folds are open is the page's
// own, and it is kept with the place.

import type { AppEffect, LocalAnswers } from "../wire/generated/pages"
import reading from "../algebra/reading"

export namespace rested {
  type Answer = LocalAnswers["Rested"]

  // How long the box stays still before it has come to rest.
  const REST_MS = 150

  // Within a screen of the end of what the box shows, never the room a page reserves beneath it.
  const placed = (box: Element, root: Element): Answer["at"] => {
    const room = root.querySelector<HTMLElement>("[data-room]")?.offsetHeight ?? 0
    return Math.max(0, box.scrollHeight - room - box.clientHeight - box.scrollTop) <= box.clientHeight ? "bottom" : "above"
  }

  const measured = (box: Element, root: Element): Answer => ({ y: Math.round(box.scrollTop), at: placed(box, root) })

  const same = (a: Answer, b: Answer): boolean => a.y === b.y && a.at === b.at

  // A page not drawn (a tile hidden) is not measured: its box reads zero.
  export const of = (box: Element, root: Element): reading.Reading<Answer> => {
    let last = measured(box, root)
    return reading.held(
      () => last,
      heard => {
        let timer: ReturnType<typeof setTimeout> | undefined
        const rest = (): void => {
          const now = root.getClientRects().length === 0 ? last : measured(box, root)
          if (!same(now, last)) {
            last = now
            heard()
          }
        }
        const moved = (): void => {
          clearTimeout(timer)
          timer = setTimeout(rest, REST_MS)
        }
        const on: EventTarget = box === document.scrollingElement ? window : box
        on.addEventListener("scroll", moved, { passive: true })
        window.addEventListener("pagehide", rest)
        return () => {
          clearTimeout(timer)
          on.removeEventListener("scroll", moved)
          window.removeEventListener("pagehide", rest)
        }
      },
    )
  }

  // Told in the task that drew the content, so no reader can act between the draw and the move; a box shorter than the offset
  // goes as far as it can.
  export const restore = (box: Element, to: Extract<AppEffect<unknown>, { readonly type: "Restore" }>): void => {
    if (to.lands.type === "At") box.scrollTop = to.lands.y
  }
}
export default rested
