// What the app tells the framework's tiles host (`../prosopon/tiles`): its circuit is the desk and its pages are the table's.

import type { DeskAsked, DeskLeaf } from "../wire/generated/pages"
import type { tiles } from "../prosopon/tiles"
import desk from "./desk"
import pages from "../pages/table"
import address from "./address"
import data from "../algebra/data"

export namespace spec {
  type Around = {
    // The desktop as this device last kept it.
    readonly kept: () => string | null
    // The desk arrived at an address or took a press, before anything is drawn for it, also where nothing will be.
    readonly stepped: (desk: desk.T) => void
    // The windows were drawn.
    readonly moved: () => void
    readonly unloaded: () => Promise<HTMLElement>
  }

  const at = (): string => address.written(window.location.hash) || "/"

  export const of = (module: () => Promise<desk.Glue>, around: Around): tiles.Spec<DeskLeaf, desk.T> => {
    let glue: desk.Glue | null = null
    // The pages on the screen or behind it: each looks again how it is read after every step, also one that moved nothing.
    const mounted = new Set<(d: desk.T) => void>()
    const begun = async (): Promise<desk.T> => {
      glue = await module()
      const d = desk.start(glue, around.kept(), at())
      const after = <A extends readonly unknown[], R>(step: (...a: A) => R) => (...a: A): R => {
        const stepped = step(...a)
        around.stepped(d)
        mounted.forEach(look => look(d))
        return stepped
      }
      return { ...d, arrives: after(d.arrives), pressed: after(d.pressed) }
    }
    let current: desk.T | null = null
    const asked = (page: string): DeskAsked => {
      if (current === null) throw new Error("a page is loaded only once the desk stands")
      return current.asked(page)
    }
    return {
      start: async () => {
        current = await begun()
        return current
      },
      moved: around.moved,
      kept: json => {
        if (glue === null) throw new Error("the desk keeps pages only once it has started")
        return glue.running_kept(json)
      },
      load: async (leaf, { box, place, layer }) => {
        const load = (a: DeskAsked): ReturnType<typeof pages.load> => pages.load(a.route, { box, placed: place, layer })
        const page = place.page()
        let was = asked(page)
        let draw = await load(was)
        return root => {
          root.dataset["leaf"] = leaf.href
          const unhear = address.hearOpens(root, (href, e) => {
            e.preventDefault()
            place.go(address.written(href))
          })
          let drawn = draw(root)
          const look = (d: desk.T): void => {
            const now = d.asked(page)
            if (data.same(now, was)) return
            was = now
            if (pages.hears(now.route)) return
            void Promise.resolve(load(now)).then(next => {
              if (was !== now || !mounted.has(look)) return
              drawn.destroy()
              drawn = next(root)
            })
          }
          mounted.add(look)
          // What was asked while the page's code came.
          if (current !== null) look(current)
          return {
            destroy: () => {
              mounted.delete(look)
              unhear()
              drawn.destroy()
            },
          }
        }
      },
      unloaded: around.unloaded,
      name: (_, page) => current?.name(page) ?? page,
      address: at,
      url: to => `#${to}`,
      fragment: address.written,
      words: { names: "Where this is", close: name => `Close ${name}`, line: "Resize the windows" },
    }
  }
}
export default spec
