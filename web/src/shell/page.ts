// `index.html` is the same file for every build (the worker keeps one and serves it to whichever build boots), so it
// holds only the loader, and the stylesheets and every host element are drawn here by the build's own code.

import names from "../prosopon/names"
import { el } from "../view/dom"

export namespace page {
  const bar = (id: string, cls: string, foot?: string) => el("div", { id, class: cls, "data-foot": foot, role: "status", "aria-live": "polite", hidden: true })

  // The sticky header, which covers the top of the page's own scroll box.
  let made: HTMLElement | undefined
  const header = (): HTMLElement =>
    (made ??= el(
      "header",
      null,
      el("a", { class: "brand", href: "#/" }, "Suzatary"),
      // One bar of words: across the top on a wide screen, fixed to the foot on a phone (`app/pages/src/destination.rs`).
      el("nav", { id: "tabbar", class: "tabbar", "aria-label": "sections" }),
      // In the header's free room, so a sync that begins or ends moves nothing drawn under it (`shell/syncing.ts`).
      bar("syncing", "syncbar"),
      // Before the live mark, so the mark stands at the header's end whether this door is drawn or not.
      el("button", { id: "beside", type: "button", class: "secretarytoggle", "aria-label": "Show the secretary", hidden: true }, "Secretary"),
      el("span", { id: "live", class: "live", title: "connecting…", "aria-label": "connecting…" }),
      // Inside the header, so the sticky header the scroller keeps clear of (`scroll.ts` `covered`) includes it.
      // The cache is honest only if the page says it is showing one (`shell/stale.ts`).
      bar("stale", "stalebar"),
    ))

  const body = (): Node[] => [
    // The first thing Tab reaches: nine pages of navigation before the content is a page nobody reaches with a keyboard.
    el("a", { class: "skip", href: "#view" }, "Skip to the page"),
    header(),
    // A refusal and a chain move are announced, not merely drawn: the only place the app says a write was refused.
    bar("toast", names.of("toast"), "notice"),
    el("div", { id: "needsyou", class: "needsyouhost", "aria-live": "assertive" }),
    // What this device's readings left out, never silently (`shell/leftout.ts`).
    bar("excluded", "excludedbar"),
    // What this device holds that the box has not taken or has refused, in one line with a list (`shell/outbox.ts`).
    bar("outbox", "excludedbar outboxbar"),
    // Said, never failed: a browser that cannot sign reads only.
    bar("signing", "excludedbar signingbar"),
    // The build this page started on, or a newer one to load (`app/newbuild.ts`).
    bar("updated", "excludedbar updatedbar"),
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
