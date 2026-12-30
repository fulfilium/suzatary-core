// The fold on screen, which the views module steps (`app/pages/src/onscreen.rs`): this tab hands in each reading as it
// lands and keeps the last fold answered, for readers that read it at once. Events handed in before the module loads
// are stepped, in order, once it has.

import type { BannerAsk, OnscreenEvent, OnscreenFold, StaleBanner, StreamLink, Wake, WakeAsk } from "../wire/generated/pages"
import source from "../algebra/source"
import loaded from "../pages/loaded"
import rehearsal from "../pages/rehearsal"
import type time from "./time"

export namespace onscreen {
  export type Fold = OnscreenFold
  export type Event = OnscreenEvent

  export const UNLOADED: Fold = { type: "Unloaded" }

  export const loaded = (f: Fold): f is Extract<Fold, { type: "Shown" }> => f.type === "Shown"
  export const fresh = (f: Fold): boolean => f.type === "Shown" && f.by.type === "Now" && f.by.fresh === "Fresh"
}
export default onscreen

type Circuit = InstanceType<typeof import("../pages/views.js").Onscreen>
let circuit: Circuit | null = null
const early: onscreen.Event[] = []

const step = (f: onscreen.Fold, e: onscreen.Event): onscreen.Fold => {
  if (circuit === null) return (early.push(e), f)
  const moved: onscreen.Fold | null = JSON.parse(circuit.step(JSON.stringify(e)))
  return moved === null ? f : moved
}

export const store = source.create<onscreen.Fold, onscreen.Event>(onscreen.UNLOADED, step)

void loaded.ready.then(glue => {
  circuit = new glue.Onscreen()
  for (const e of early.splice(0)) store.dispatch(e)
})

// When the fold shown next moves, in the owner's zone; never before the module has stepped one.
export const wake = (now: number, zone: time.Zone): Wake =>
  circuit === null ? { type: "Never" } : JSON.parse(circuit.wake(JSON.stringify({ now, offsets: [...rehearsal.offsetsOf(zone)] } satisfies WakeAsk)))

// Whether the page says the fold on screen is old, given the stream's link; a fold nobody has stepped says nothing.
export const banner = (link: StreamLink, zone: time.Zone): StaleBanner =>
  circuit === null ? { type: "Hidden" } : JSON.parse(circuit.banner(JSON.stringify({ link, offsets: [...rehearsal.offsetsOf(zone)] } satisfies BannerAsk)))
