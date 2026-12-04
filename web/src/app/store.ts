// The fold on screen, which the views module steps (`app/pages/src/onscreen.rs`): this tab hands in each reading as it
// lands and keeps the last fold answered, for readers that read it at once. Events handed in before the module loads
// are stepped, in order, once it has.

import type { OnscreenBy, OnscreenEvent, OnscreenFold, OnscreenNow, OnscreenQuestion, StaleBanner, StreamLink, Wake } from "../wire/generated/pages"
import type { Entry } from "../wire/generated/wire"
import source from "../algebra/source"
import loaded from "../pages/loaded"
import rehearsal from "../pages/rehearsal"
import type time from "./time"

export namespace onscreen {
  export type Fold = OnscreenFold
  export type Event = OnscreenEvent

  export const UNLOADED: Fold = { type: "Unloaded" }

  export const loaded = (f: Fold): f is Extract<Fold, { type: "Shown" }> => f.type === "Shown"
  export const entries = (f: Fold): readonly Entry[] => (f.type === "Shown" ? f.entries : [])
  // The instant the rows were read at, none before a fold has arrived.
  export const at = (f: Fold): string | null => (f.type === "Shown" ? f.at : null)
  export const fresh = (f: Fold): boolean => f.type === "Shown" && f.by.type === "Now" && f.by.fresh === "Fresh"
  // Who read the rows, eliminated: a reader of the fold names what it does with each, and never matches on the tag.
  export const by = <R>(
    b: OnscreenBy,
    alg: { readonly Box: (now: OnscreenNow, fetchedAt: number) => R; readonly Local: (now: OnscreenNow) => R; readonly Cached: (fetchedAt: number) => R },
  ): R => {
    if (b.type === "Cached") return alg.Cached(b.fetchedAt)
    return b.reader.type === "Box" ? alg.Box(b, b.reader.fetchedAt) : alg.Local(b)
  }
}
export default onscreen

type Machine = InstanceType<typeof import("../pages/views.js").Onscreen>
let machine: Machine | null = null
const early: onscreen.Event[] = []

const step = (f: onscreen.Fold, e: onscreen.Event): onscreen.Fold => {
  if (machine === null) return (early.push(e), f)
  const moved = machine.step(JSON.stringify(e))
  return moved === undefined ? f : JSON.parse(moved)
}

export const store = source.create<onscreen.Fold, onscreen.Event>(onscreen.UNLOADED, step)

void loaded.ready.then(glue => {
  machine = new glue.Onscreen()
  for (const e of early.splice(0)) store.dispatch(e)
})

const asked = <A>(m: Machine, q: OnscreenQuestion): A => JSON.parse(m.ask(JSON.stringify(q)))

// When the fold shown next moves, in the owner's zone; never before the module has stepped one.
export const wake = (now: number, zone: time.Zone): Wake =>
  machine === null ? { type: "Never" } : asked(machine, { type: "Wake", now, offsets: [...rehearsal.offsetsOf(zone)] })

// Whether the page says the fold on screen is old, given the stream's link; a fold nobody has stepped says nothing.
export const banner = (link: StreamLink, zone: time.Zone): StaleBanner =>
  machine === null ? { type: "Hidden" } : asked(machine, { type: "Banner", link, offsets: [...rehearsal.offsetsOf(zone)] })
