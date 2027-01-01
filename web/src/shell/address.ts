// The page the address names, as the desk reads it, and the links pressed outside every window. The browser's history is the
// framework's host's (`../prosopon/tiles`).

import data from "../algebra/data"
import source from "../algebra/source"
import type { Route } from "../wire/generated/pages"

export namespace address {
  // The page in focus as it is read, none before the desk stands.
  export const read = source.create<Route | null, Route>(null, (was, r) => (data.same(was, r) ? was : r))
  export const here = (): Route | null => read.state()

  // A fragment as the desk reads it, without its `#`.
  export const written = (href: string): string => href.replace(/^#/, "")

  // A document load, so the box answers the path (a consent it sends on).
  export const leave = (href: string): void => {
    window.location.assign(href)
  }

  // The fragment a click follows inside this document, or null: a same-document link the reader did not ask the browser
  // to open otherwise (a new tab, a download).
  const followed = (e: MouseEvent): string | null => {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return null
    const a = e.target instanceof Element ? e.target.closest("a[href]") : null
    const href = a?.getAttribute("href") ?? ""
    if (!href.startsWith("#") || (a?.getAttribute("target") ?? "") !== "" || a?.hasAttribute("download") === true) return null
    return href
  }

  // A part of a page that opens a page and is no link (a card) asks for it with this event, from its own element: the
  // window that holds it asks for the page from itself, as for a link, and outside every window the document asks.
  let OPEN = "open"
  // The event is named for the application, `<name>:open`, once at the start.
  export const named = (name: string): void => {
    OPEN = `${name}:open`
  }
  export const hearOpens = (on: EventTarget, heard: (href: string, e: Event) => void): (() => void) => {
    const opens = (e: Event): void => {
      if (e instanceof CustomEvent && typeof e.detail === "string" && !e.defaultPrevented) heard(e.detail, e)
    }
    on.addEventListener(OPEN, opens)
    return () => on.removeEventListener(OPEN, opens)
  }

  // A link followed or an open asked outside every window (the bar, the strip) is handed to `open`.
  export const outside = (open: (page: string) => void): void => {
    window.history.scrollRestoration = "manual"
    document.addEventListener("click", e => {
      const href = followed(e)
      if (href === null) return
      e.preventDefault()
      open(written(href))
    })
    hearOpens(document, href => open(written(href)))
  }
}
export default address
