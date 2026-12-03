// What this device's readings of the replicas it holds left out, as the worker last joined it (`questions.Said`).

import excluded from "./excluded"
import sources from "../algebra/source"

export namespace readings {
  const source = sources.create<excluded.Left, excluded.Left>(excluded.NOTHING, (_, left) => left)

  export const heard = (left: excluded.Left): void => source.dispatch(left)

  export const left = (): excluded.Left => source.state()

  export const watch = (listener: () => void): (() => void) => source.subscribe(() => listener())
}
export default readings
