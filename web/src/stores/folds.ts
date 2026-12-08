// The box's fold of each chain, kept while nothing it read has moved (the box's heads of every chain, as the tab knows
// them, and the fold's own next change): a fold prices through every chain, so any chain moving is news to each, and a
// fold asked while its answer is on its way waits on that ask.

import type { FoldPayload } from "../wire/generated/wire"
import type heads from "../prodrome/heads"
import loaded from "../pages/loaded"

export namespace folds {
  // Each chain the box serves, and its heads as the tab last heard them from the box, `null` for never.
  export type Known = ReadonlyMap<string, heads.Heads | null>

  // What names what a fold read, `undefined` while the tab has not heard the box's heads of every chain: such a fold is
  // never reused, since nothing would say when it went stale.
  export type Key = (known: Known) => string | undefined

  // `suzatary_api::fold_key`, once the views module has loaded.
  export const keyOf: Key = known => loaded.views().fold_key(JSON.stringify([...known]))

  // The instant, in epoch milliseconds, a fold's next change names: `suzatary_api::fold_key::until_ms`, once the views module has loaded.
  export type Until = (at: string) => number

  export const untilOf: Until = at => loaded.views().fold_until(at)

  // `until` is the instant the fold next moves, `null` for never.
  type Kept = { readonly key: string; readonly until: number | null; readonly payload: Promise<FoldPayload> }

  const fits = (k: Kept, key: string | undefined, now: number): boolean => key !== undefined && k.key === key && (k.until === null || now < k.until)

  export type Cache = {
    readonly of: (chain: string) => Promise<FoldPayload>
    // What the tab knows now; read before an ask, so a fold is kept under what the tab knew when it asked.
    readonly known: () => Known
    // A fold the box answered by another way, asked when the tab knew `known`, kept as if asked here.
    readonly put: (chain: string, known: Known, payload: FoldPayload) => void
  }

  export const cache = (known: () => Known, key: Key, until: Until, ask: (chain: string) => Promise<FoldPayload>, now: () => number): Cache => {
    const kept = new Map<string, Kept>()
    const keep = (chain: string, key: string | undefined, payload: Promise<FoldPayload>): void => {
      if (key === undefined) return
      // Its instant is known once it lands; until then it is the ask on its way, which any reader of the same key shares.
      kept.set(chain, { key, until: null, payload })
      void payload.then(
        p => kept.get(chain)?.payload === payload && kept.set(chain, { key, until: p.next === null ? null : until(p.next.at), payload }),
        () => kept.get(chain)?.payload === payload && kept.delete(chain),
      )
    }
    return {
      of: chain => {
        const named = key(known())
        const k = kept.get(chain)
        if (k !== undefined && fits(k, named, now())) return k.payload
        const payload = ask(chain)
        keep(chain, named, payload)
        return payload
      },
      known,
      put: (chain, was, payload) => keep(chain, key(was), Promise.resolve(payload)),
    }
  }
}
export default folds
