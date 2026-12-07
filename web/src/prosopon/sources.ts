// The listeners of the sources of `prosopon::Sub` that the browser makes the same way for any application. The
// application turns each other source into its listener itself, since those name its readings, its locals and its
// keyboard.

import type { Handle } from "../wire/generated/viewtree"
import effects from "./effects"

export namespace sources {
  type Send = (input: effects.Answering) => void

  // A call of `k` at an instant (epoch ms), and how to cancel it: the application's clock.
  export type Wake = (instant: number, k: () => void) => () => void

  // `At` answers with the instant at the earliest, so a timer that fires a moment early still reaches it.
  export const at = (wake: Wake, ask: Handle, instant: number, send: Send): (() => void) =>
    wake(instant, () => send({ type: "Answered", ask, answer: effects.done(Math.max(Date.now(), instant)) }))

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
