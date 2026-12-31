// A page's state is a value; an event is the only way it changes, folded in by a pure step.


export namespace source {
  type Ears<A extends readonly unknown[]> = {
    // Heard until the answer is called.
    readonly hear: (l: (...a: A) => void) => () => void
    readonly tell: (...a: A) => void
  }

  // Who is told that something happened. One added while the others are told hears from the next telling on.
  export const ears = <A extends readonly unknown[] = []>(): Ears<A> => {
    const ls = new Set<(...a: A) => void>()
    return {
      hear: l => (ls.add(l), () => void ls.delete(l)),
      tell: (...a) => [...ls].forEach(l => l(...a)),
    }
  }

  type Step<S, E> = (s: S, e: E) => S
  type Source<S, E> = {
    readonly state: () => S
    readonly subscribe: (l: (s: S, e: E) => void) => () => void
    readonly dispatch: (e: E) => void
  }

  // The listener gets the event too, because a page may redraw per event kind; a step returning the same value
  // (`Object.is`) wakes nobody.
  export const create = <S, E>(initial: S, step: Step<S, E>): Source<S, E> => {
    let s = initial
    const heard = ears<[s: S, e: E]>()
    return {
      state: () => s,
      subscribe: heard.hear,
      dispatch: e => {
        const next = step(s, e)
        if (Object.is(next, s)) return
        s = next
        heard.tell(s, e)
      },
    }
  }

  // Of values that are handed over out of turn, the one that arrived last stands: `arrived` is called as a value comes
  // in, and answers how it is handed over.
  export const newest = <A>(initial: A) => {
    type At = { readonly at: number; readonly a: A }
    const kept = create<At, At>({ at: 0, a: initial }, (was, e) => (e.at < was.at ? was : e))
    let came = 0
    return {
      state: (): A => kept.state().a,
      subscribe: (l: (a: A) => void): (() => void) => kept.subscribe(k => l(k.a)),
      arrived: (): ((a: A) => void) => {
        const at = (came += 1)
        return a => kept.dispatch({ at, a })
      },
    }
  }
}
export default source

