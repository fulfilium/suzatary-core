// The listeners of the sources of `prosopon::Sub` that the browser makes the same way for any application. The
// application turns each other source into its listener itself, since those name its readings, its locals and its
// keyboard.

import type { Input } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import effects from "./effects"
import stream from "./stream"

export namespace sources {
  type Send = (input: effects.Answering) => void
  type Heard = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Opened" | "Lost" | "Heard" }>

  // A call of `k` at an instant (epoch ms), and how to cancel it: the application's clock.
  export type Wake = (instant: number, k: () => void) => () => void

  // `At` answers with the instant at the earliest, so a timer that fires a moment early still reaches it.
  export const at = (wake: Wake, ask: Handle, instant: number, send: Send): (() => void) =>
    wake(instant, () => send({ type: "Answered", ask, answer: effects.done(Math.max(Date.now(), instant)) }))

  // A stream the box keeps open (`stream.ts`): told when it opens, for each frame, and when it gives up.
  export const open = (path: string, ask: Handle, send: (input: Heard) => void): (() => void) =>
    stream.open(stream.of(path), { opened: () => send({ type: "Opened", ask }), gaveUp: () => send({ type: "Lost", ask }), frame: frame => send({ type: "Heard", ask, frame }) }, stream.browser)

  // The next frame is asked before this one is answered: the answer may end the source, which cancels the next.
  export const frames = (ask: Handle, send: Send): (() => void) => {
    let f = requestAnimationFrame(function tick() {
      f = requestAnimationFrame(tick)
      send({ type: "Answered", ask, answer: effects.done(null) })
    })
    return () => cancelAnimationFrame(f)
  }
}
export default sources
