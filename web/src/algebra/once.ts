// `each` keeps a success for its key and forgets a failure, so the next call asks again; `of` is `each` of one key. `shared` keeps a run only while it is in
// flight, so a call during it joins it and a call after it starts another; `sharedEach` is that by key.

export namespace once {
  export type T<A> = { readonly get: () => Promise<A>; readonly forget: () => void }

  // A run that throws before it has a promise is a failed run, never a thrown call.
  const start = <A>(run: () => Promise<A>): Promise<A> => new Promise<A>(ok => ok(run()))

  type Each<A> = {
    readonly get: (key: string, run: () => Promise<A>) => Promise<A>
    // What is kept or in flight for a key; a look starts nothing.
    readonly held: (key: string) => Promise<A> | undefined
    readonly forget: () => void
  }

  export const each = <A>(): Each<A> => {
    const kept = new Map<string, Promise<A>>()
    const get = (key: string, run: () => Promise<A>): Promise<A> => {
      const known = kept.get(key)
      if (known !== undefined) return known
      const p = start(run)
      kept.set(key, p)
      p.catch(() => void (kept.get(key) === p && kept.delete(key)))
      return p
    }
    return { get, held: key => kept.get(key), forget: () => kept.clear() }
  }

  export const of = <A>(run: () => Promise<A>): T<A> => {
    const one = each<A>()
    return { get: () => one.get("", run), forget: one.forget }
  }

  export const sharedEach = <A>(): ((key: string, run: () => Promise<A>) => Promise<A>) => {
    const running = new Map<string, Promise<A>>()
    return (key, run) => {
      const known = running.get(key)
      if (known !== undefined) return known
      const p = start(run)
      running.set(key, p)
      const done = (): void => void (running.get(key) === p && running.delete(key))
      p.then(done, done)
      return p
    }
  }

  export const shared = <A>(run: () => Promise<A>): (() => Promise<A>) => {
    const one = sharedEach<A>()
    return () => one("", run)
  }
}
export default once
