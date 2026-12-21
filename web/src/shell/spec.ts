// What the app tells the framework's tiles host (`../prosopon/tiles`): its machine is the desk, its pages are the table's,
// and a crumb is drawn as the shell's back button or link.

import type { DeskLeaf } from "../wire/generated/pages"
import type { tiles } from "../prosopon/tiles"
import desk from "./desk"
import pages from "../pages/table"
import address from "./address"
import tokens from "../view/tokens"
import { backButton } from "../view/page"
import { el } from "../view/dom"
import { chevronIcon } from "../view/icons"

export namespace spec {
  export type Around = desk.Around & {
    readonly moved: () => void
    readonly arrived: (desk: desk.T) => void
    readonly release: (key: number) => void
  }

  // A row's crumbs: Back where the desk says Back lands on its page; any other before, and one after, is a link to its page,
  // so a crumb goes where it says; one after goes to the tree focused there, which keeps the pages beside it.
  const crumbs = (row: { readonly crumbs: readonly { readonly leaf: DeskLeaf; readonly to: string; readonly at: string }[] }): HTMLElement[] =>
    row.crumbs.flatMap(c => {
      switch (c.at) {
        case "Back":
          return [backButton(c.leaf.label, c.leaf.href)]
        case "Before":
          return [el("a", { class: "back", href: c.leaf.href }, chevronIcon(), c.leaf.label)]
        case "After":
          return [el("a", { class: "crumbafter", href: c.to }, c.leaf.label, chevronIcon())]
        default:
          return []
      }
    })

  export const of = (view: HTMLElement, module: () => Promise<desk.Glue>, around: Around): tiles.Spec<DeskLeaf, desk.T> => {
    let glue: desk.Glue | null = null
    return {
      start: async (url, room) => {
        glue = await module()
        return desk.start(glue, { url, ...room, dock: { type: "Absent" } }, view, address.navigate, around)
      },
      arrived: around.arrived,
      moved: around.moved,
      release: around.release,
      kept: json => {
        if (glue === null) throw new Error("the desk keeps pages only once it has started")
        return glue.running_kept(json)
      },
      load: (leaf, mount) => pages.load(leaf.route, { box: mount.box, placed: mount.place, layer: mount.layer }),
      crumbs,
      links: (on, open) => {
        on.addEventListener("click", e => {
          const href = address.followed(e)
          if (href === null) return
          e.preventDefault()
          open(href, e)
        })
        address.hearOpens(on, (href, e) => {
          e.preventDefault()
          open(href, e)
        })
      },
      tap: tokens.measure.tap,
      words: { crumbs: "Where this page stands", divider: "Resize the tiles either side" },
    }
  }
}
export default spec
