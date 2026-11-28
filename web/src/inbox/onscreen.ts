// Each todo's title (its body's first line, marks dropped) off the fold on screen, read again as it moves, so a link
// opened before the todos arrived names its sources once they have.

import type { Entry } from "../wire/generated/wire"
import reading from "../algebra/reading"
import onscreen, { store } from "../app/store"
import { ensureFold } from "../prodrome/sync"

export namespace onScreen {
  export type Titled = { readonly title: string; readonly state: Entry["state"] }
  export type Titles = ReadonlyMap<string, Titled>

  const titlesOf = (entries: readonly Entry[]): Titles =>
    new Map(entries.flatMap((e): [string, Titled][] => {
      const title = ((e.authored?.body ?? "").split("\n")[0] ?? "").replace(/[#*_\\[\]]/g, "").trim()
      return title === "" ? [] : [[e.todo, { title, state: e.state }]]
    }))

  const same = (a: Titles, b: Titles): boolean => a.size === b.size && [...a].every(([k, t]) => b.get(k)?.title === t.title && b.get(k)?.state === t.state)

  export const titles: reading.Reading<Titles> = reading.settled(
    reading.map(reading.held(() => onscreen.entries(store.state()), heard => {
      // A page that names a todo asks for the fold, as a page that draws the list does.
      void ensureFold().catch(() => {})
      return store.subscribe(() => heard())
    }), titlesOf),
    same,
  )
}
export default onScreen
