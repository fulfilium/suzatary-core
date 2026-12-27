// What this device's readings of the replicas it holds left out, as the worker last joined it (`questions.Said`).

import excluded from "./excluded"
import type { Left } from "../wire/generated/core"
import sources from "../algebra/source"

export namespace readings {
  const source = sources.create<Left, Left>(excluded.UNTOLD, (_, left) => left)

  export const heard = (left: Left): void => source.dispatch(left)

  export const left = (): Left => source.state()

  export const watch = (listener: () => void): (() => void) => source.subscribe(() => listener())
}
export default readings
