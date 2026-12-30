// What the app tells the framework's tiles host (`../prosopon/tiles`): its circuit is the desk and its pages are the table's.

import type { DeskLeaf, Navigate } from "../wire/generated/pages"
import type { tiles } from "../prosopon/tiles"
import desk from "./desk"
import pages from "../pages/table"
import address from "./address"
import tokens from "../view/tokens"
import names from "../prosopon/names"
import { el } from "../view/dom"

export namespace spec {
  type Around = {
    // The desk as this device last kept it.
    readonly kept: () => string | null
    readonly moved: () => void
    readonly arrived: (desk: desk.T) => void
    // Asks, from outside every tile, for the desk with a pane closed.
    readonly close: (to: Navigate<string>) => void
  }

  // The link that closes the pane whose first page stands in `root`: at its head while another pane stands beside it. Its
  // address is a desk, as a crumb's is, so it is asked from outside the tile it stands in.
  const closing = (root: HTMLElement, place: tiles.Place<DeskLeaf>, close: Around["close"]): (() => void) => {
    const link = el("a", { class: names.of("button") })
    link.addEventListener("click", e => {
      const url = address.followed(e)
      if (url === null) return
      e.preventDefault()
      close({ type: "Push", url })
    })
    const head = el("div", { class: "tilehead" }, link)
    const draw = (): void => {
      const closes = place.closes()
      if (closes === null) return head.remove()
      link.textContent = `Close ${closes.app.label}`
      link.setAttribute("href", closes.to)
      if (!head.isConnected) root.prepend(head)
    }
    draw()
    return place.hear(draw)
  }

  export const of = (view: HTMLElement, module: () => Promise<desk.Glue>, around: Around): tiles.Spec<DeskLeaf, desk.T> => {
    let glue: desk.Glue | null = null
    return {
      start: async (url, room) => {
        glue = await module()
        return desk.start(glue, { url, ...room, kept: around.kept() }, view, address.navigate)
      },
      arrived: around.arrived,
      moved: around.moved,
      kept: json => {
        if (glue === null) throw new Error("the desk keeps pages only once it has started")
        return glue.running_kept(json)
      },
      load: async (leaf, mount) => {
        const draw = await pages.load(leaf.route, { box: mount.box, placed: mount.place, layer: mount.layer })
        return root => {
          root.dataset["leaf"] = leaf.href
          const page = draw(root)
          const unhear = closing(root, mount.place, around.close)
          return { destroy: () => (unhear(), page.destroy()) }
        }
      },
      crumbs: row => row.crumbs.map(c => el("a", { href: c.to, "aria-current": c.at === "Drawn" ? "page" : null }, c.leaf.label)),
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
