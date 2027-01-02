// What the shell knows and no store holds, as the strip's program reads it (`app/pages/src/facts.rs`), and the presses
// of the strip, the bar and Settings that the shell performs.

import type { StripFacts, StripPress } from "../wire/generated/pages"
import sources from "../algebra/source"
import data from "../algebra/data"

export namespace facts {
  const source = sources.create<StripFacts | null, StripFacts>(null, (was, now) => (data.same(was, now) ? was : now))
  export const told = (f: StripFacts): void => source.dispatch(f)
  export const now = (): StripFacts | null => source.state()
  export const watch = (heard: () => void): (() => void) => source.subscribe(() => heard())

  const desk = sources.create<unknown, unknown>(null, (was, now) => (data.same(was, now) ? was : now))
  export const stands = (beside: unknown): void => desk.dispatch(beside)
  export const stand = (): unknown => desk.state()
  export const standing = (heard: () => void): (() => void) => desk.subscribe(() => heard())

  const pressed = sources.ears<[press: StripPress]>()
  export const press = pressed.tell
  export const presses = pressed.hear
}
export default facts
