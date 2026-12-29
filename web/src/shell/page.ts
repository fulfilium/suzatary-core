// `index.html` is the same file for every build (the worker keeps one and serves it to whichever build boots), so it
// holds only the loader, and the stylesheets and every host element are drawn here by the build's own code.

import names from "../prosopon/names"
import { el } from "../view/dom"

export namespace page {
  const bar = (id: string, cls: string, foot?: string) => el("div", { id, class: cls, "data-foot": foot, role: "status", "aria-live": "polite", hidden: true })

  const body = (): Node[] => [
    // The first thing Tab reaches: nine pages of navigation before the content is a page nobody reaches with a keyboard.
    el("a", { class: "skip", href: "#view" }, "Skip to the page"),
    // The bar over every page (`app/pages/src/strip.rs`), drawn once its program has loaded; the bar of words stands in it
    // on a wide screen and at the foot on a phone (`app/pages/src/destination.rs`).
    el("div", { id: "strip" }),
    el("nav", { id: "tabbar", class: "tabbar", "aria-label": "sections" }),
    // The cache is honest only if the page says it is showing one (`shell/stale.ts`).
    bar("stale", "stalebar"),
    // A refusal and a chain move are announced, not merely drawn: the only place the app says a write was refused.
    bar("toast", names.of("toast"), "notice"),
    // tabindex=-1 so the router can put the keyboard here when a page has no heading of its own (`prosopon/focus.ts`).
    el("main", { id: "view", tabindex: "-1" }),
    // What a page draws as the window's (a sheet, a scrim), above every tile (`prosopon/tiles.ts`).
    el("div", { id: "layers" }),
    // The More sheet, which is a sheet of the stack and so stands outside the tab bar (`shell/nav.ts`).
    el("div", { id: "morelayer" }),
    // The palette and the shortcuts, over the whole page (`shell/sheet.ts`).
    el("div", { id: "sheet" }),
  ]

  // This build's stylesheets, beside its `app.js`; settled once each has loaded or failed, so the body is drawn styled.
  const styled = (base: string): Promise<void> =>
    Promise.all(
      ["tokens.css", "style.css"].map(
        f =>
          new Promise<void>(done => {
            const link = el("link", { rel: "stylesheet", href: new URL(f, base).href, onload: () => done(), onerror: () => done() })
            document.head.appendChild(link)
          }),
      ),
    ).then(() => {})

  // `base` is the URL of this build's `app.js`. A stylesheet already in the head is a build's that did not start (the
  // loader fell back), so it goes before this build's are linked.
  export const draw = async (base: string): Promise<void> => {
    for (const old of document.head.querySelectorAll('link[rel="stylesheet"]')) old.remove()
    await styled(base)
    document.body.replaceChildren(...body())
  }
}
export default page
