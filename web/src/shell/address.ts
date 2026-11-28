// The only module that writes `location` or `history`, and the only one that reads an address's text: every entry
// carries its place in the log, so the browser's own back and forward move the log's pointer, and the hash it shows is
// always an address's print. A link followed or an open asked outside every tile is the application's request.

import app from "../app/app"
import routelog from "./routelog"
import kept from "../view/kept"
import type { Navigate } from "../wire/generated/pages"
import { type Address, type Route, bare, hrefOfAddress, parseRoute } from "./route"

export namespace address {
  // A tree's print starts with its axis, `|` or `-`. A hash whose text after its last `~` does not is a route alone; one
  // whose text does is a tree, damaged or not, which the desk reads (a damaged one as its head's page) and prints back.
  const NODE = /^[|-]/

  export const parse = (hash: string): Address => {
    const cut = hash.lastIndexOf("~")
    const tree = cut === -1 ? "" : hash.slice(cut + 1)
    return cut !== -1 && NODE.test(tree) ? { route: parseRoute(hash.slice(0, cut)), tree } : bare(parseRoute(hash))
  }

  const markOf = (state: unknown): number | null => {
    const at = typeof state === "object" && state !== null && "at" in state ? state.at : undefined
    return typeof at === "number" && Number.isInteger(at) && at >= 0 ? at : null
  }

  const keep = (): void => app.dispatch({ type: "Kept", kept: kept.read() })

  const mark = (push: boolean): void => {
    const l = app.now().log
    const href = hrefOfAddress(routelog.address(l))
    if (push) window.history.pushState({ at: l.at }, "", href)
    else window.history.replaceState({ at: l.at }, "", href)
  }

  // To `to`, as a new entry of the history.
  const pushed = (to: Address): void => {
    const was = app.now().log
    keep()
    app.dispatch({ type: "Push", to })
    if (app.now().log.at !== was.at) mark(true)
  }

  // To `to`, in the place of the entry the reader is at.
  const replaced = (to: Address): void => {
    app.dispatch({ type: "Replace", to })
    mark(false)
  }

  // A move the application asked for, or the shell's own.
  export const navigate = (to: Navigate<string>): void => (to.type === "Push" ? pushed(parse(to.url)) : replaced(parse(to.url)))

  // To a page's own address, its workspace's tiles read from it.
  export const go = (route: Route): void => pushed(bare(route))

  // Back within the log; a place opened cold has nothing behind it, so back is the fallback, in its stead.
  export const back = (fallback: Route): void => {
    if (!routelog.canBack(app.now().log)) return replaced(bare(fallback))
    keep()
    window.history.back()
  }

  // To `href`, the place the reader came from: Back where the log's entry before is that place, else in its stead.
  // Resolves once the address has moved, Back's when the browser says it moved.
  export const close = (href: string): Promise<void> => {
    const to = parse(href)
    const log = app.now().log
    const previous = log.entries[log.at - 1]?.address
    if (previous === undefined || !routelog.same(previous, to)) return Promise.resolve(replaced(to))
    const moved = new Promise<void>(done => window.addEventListener("popstate", () => done(), { once: true }))
    keep()
    window.history.back()
    return moved
  }

  // A document load, so the box answers the path (a consent it sends on); what the page keeps is kept first, for the way back.
  export const leave = (href: string): void => {
    keep()
    window.location.assign(href)
  }

  // The browser moved (its back or forward, a hash typed or set): the log reads the entry it moved to.
  const moved = (state: unknown): void => {
    const to = parse(window.location.hash)
    const at = markOf(state)
    if (at === null) {
      // An entry with no mark naming where the reader is (the hash set to the place it already shows) is marked.
      if (routelog.same(to, app.address(app.now()))) return mark(false)
      keep()
      app.dispatch({ type: "Push", to })
      return mark(false)
    }
    if (at === app.now().log.at && routelog.same(to, app.address(app.now()))) return
    keep()
    app.dispatch({ type: "Moved", at, to })
    if (app.now().log.at !== at) mark(false)
  }

  // The address a click follows inside this document, or null: a same-document link the reader did not ask the browser
  // to open otherwise (a new tab, a download).
  export const followed = (e: MouseEvent): string | null => {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return null
    const a = e.target instanceof Element ? e.target.closest("a[href]") : null
    const href = a?.getAttribute("href") ?? ""
    if (!href.startsWith("#") || (a?.getAttribute("target") ?? "") !== "" || a?.hasAttribute("download") === true) return null
    return href
  }

  // A part of a page that opens a page and is no link (a card) asks for it with this event, from its own element: the
  // tile that holds it asks for the page from itself, as for a link, and outside every tile the document asks.
  const OPEN = "suzatary:open"
  export const open = (from: Element, href: string): void =>
    void from.dispatchEvent(new CustomEvent<string>(OPEN, { bubbles: true, cancelable: true, detail: href }))
  const asked = (e: Event): string | null => (e instanceof CustomEvent && typeof e.detail === "string" && !e.defaultPrevented ? e.detail : null)
  export const hearOpens = (on: EventTarget, heard: (href: string, e: Event) => void): void =>
    on.addEventListener(OPEN, e => {
      const href = asked(e)
      if (href !== null) heard(href, e)
    })

  // The first place is the address the tab was opened at: a deep link is an address printed. A link followed or an open
  // asked outside every tile (the bar, a crumb) is handed to `requested` as a new entry.
  export const install = (requested: (to: Navigate<string>) => void): Address => {
    window.history.scrollRestoration = "manual"
    const first = parse(window.location.hash)
    window.addEventListener("popstate", e => moved(e.state))
    window.addEventListener("hashchange", () => moved(window.history.state))
    document.addEventListener("click", e => {
      const href = followed(e)
      if (href === null) return
      e.preventDefault()
      requested({ type: "Push", url: href })
    })
    hearOpens(document, href => requested({ type: "Push", url: href }))
    return first
  }

  // Once the log holds the first place, its entry is marked as the log's.
  export const settle = (): void => mark(false)
}
export default address
