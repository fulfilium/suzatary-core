// Where a page's scroll box came to rest and which disclosures are open in it (`Local::Rested`), and the move that puts
// them back (`Effect::Restore`). What is kept, and when it is put back, is the page's rule (`app/pages/src/restore.rs`).

import type { AppEffect, LocalAnswers } from "../wire/generated/pages"
import reading from "../algebra/reading"

export namespace rested {
  type Answer = LocalAnswers["Rested"]

  // How long the box stays still before it has come to rest.
  const REST_MS = 150

  const details = (root: Element): readonly HTMLDetailsElement[] => [...root.querySelectorAll("details")]

  // A disclosure is named by the card it stands in and its order there, so a card that is not drawn again opens nothing.
  const SCOPE = "[data-key], [data-proposal]"
  const names = (root: Element): ReadonlyMap<string, HTMLDetailsElement> => {
    const counts = new Map<Element | null, number>()
    return new Map(
      details(root).map(d => {
        const scope = d.closest(SCOPE)
        const n = counts.get(scope) ?? 0
        counts.set(scope, n + 1)
        const of = (a: string): string => scope?.getAttribute(a) ?? ""
        return [`${of("data-key")}|${of("data-conversation")}|${of("data-proposal")}#${n}`, d]
      }),
    )
  }

  // Within a screen of the end of what the box shows, never the room a page reserves beneath it.
  const placed = (box: Element, root: Element): Answer["at"] => {
    const room = root.querySelector<HTMLElement>("[data-room]")?.offsetHeight ?? 0
    return Math.max(0, box.scrollHeight - room - box.clientHeight - box.scrollTop) <= box.clientHeight ? "bottom" : "above"
  }

  // `flipped` is a disclosure whose click has not toggled it yet.
  const measured = (box: Element, root: Element, flipped?: Element): Answer => ({
    y: Math.round(box.scrollTop),
    at: placed(box, root),
    open: [...names(root)].flatMap(([name, d]) => (d.open !== (d === flipped) ? [name] : [])),
  })

  const same = (a: Answer, b: Answer): boolean => a.y === b.y && a.at === b.at && a.open.join("\n") === b.open.join("\n")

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
        // A click toggles after its handlers, so the new state is read from the click: a page left at once keeps it.
        const clicked = (e: Event): void => {
          const d = e.target instanceof Element ? e.target.closest("summary")?.parentElement : null
          if (d instanceof HTMLDetailsElement) {
            last = measured(box, root, d)
            heard()
          }
        }
        root.addEventListener("click", clicked, true)
        const on: EventTarget = box === document.scrollingElement ? window : box
        on.addEventListener("scroll", moved, { passive: true })
        // A disclosure is one act, so it is read at once; a page left within the rest time is read as it goes.
        root.addEventListener("toggle", rest, true)
        window.addEventListener("pagehide", rest)
        return () => {
          clearTimeout(timer)
          on.removeEventListener("scroll", moved)
          root.removeEventListener("toggle", rest, true)
          root.removeEventListener("click", clicked, true)
          window.removeEventListener("pagehide", rest)
        }
      },
    )
  }

  // Told in the task that drew the content, so no reader can act between the draw and the move. The disclosures open first, as
  // they change the height the offset is measured against; a box shorter than the offset goes as far as it can.
  export const restore = (box: Element, root: Element, to: Extract<AppEffect<unknown>, { readonly type: "Restore" }>): void => {
    const all = names(root)
    to.open.flatMap(name => all.get(name) ?? []).forEach(d => (d.open = true))
    if (to.lands.type === "At") box.scrollTop = to.lands.y
  }
}
export default rested
