// What the app tells the framework's tiles host (`../prosopon/tiles`): its circuit is the desk, its pages are the table's,
// and a row draws no crumbs, since the way back stands in the strip (`app/pages/src/strip.rs`).

import type { DeskLeaf } from "../wire/generated/pages"
import type { tiles } from "../prosopon/tiles"
import desk from "./desk"
import pages from "../pages/table"
import address from "./address"
import tokens from "../view/tokens"

export namespace spec {
  type Around = desk.Around & {
    readonly moved: () => void
    readonly arrived: (desk: desk.T) => void
    readonly release: (key: number) => void
  }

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
      crumbs: () => [],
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
