// The box's fold of each chain, kept while nothing it read has moved (the box's heads of every chain, as the tab knows
// them, and the fold's own next change): a fold prices through every chain, so any chain moving is news to each. A fold
// asked while its answer is on its way waits on that ask, whoever asks and whether or not the tab has heard every chain's heads.

import type { FoldPayload } from "../wire/generated/wire"
import type heads from "../prodrome/heads"
import loaded from "../pages/loaded"

export namespace folds {
  // Each chain the box serves, and its heads as the tab last heard them from the box, `null` for never.
  export type Known = ReadonlyMap<string, heads.Heads | null>

  // What names what a fold read, `undefined` while the tab has not heard the box's heads of every chain: such a fold is
  // shared while it is on its way and never reused after, since nothing would say when it went stale.
  export type Key = (known: Known) => string | undefined

  // `suzatary_api::fold_key`, once the views module has loaded.
  export const keyOf: Key = known => loaded.views().fold_key(JSON.stringify([...known]))

  // The instant, in epoch milliseconds, a fold's next change names: `suzatary_api::fold_key::until_ms`, once the views module has loaded.
  export type Until = (at: string) => number

  export const untilOf: Until = at => loaded.views().fold_until(at)

  // An ask on its way, found by the heads it was asked with, or an answer found by the heads it names: good until `until`,
  // the instant the fold next moves, `null` for never.
  type Standing =
    | { readonly type: "Flying"; readonly asked: string | undefined }
    | { readonly type: "Landed"; readonly named: string; readonly until: number | null }
  type Kept = { readonly standing: Standing; readonly payload: Promise<FoldPayload> }

  const fits = (k: Kept, key: string | undefined, now: number): boolean => {
    switch (k.standing.type) {
      case "Flying":
        return k.standing.asked === key
      case "Landed":
        return k.standing.named === key && (k.standing.until === null || now < k.standing.until)
    }
  }

  export type Cache = {
    readonly of: (chain: string) => Promise<FoldPayload>
  }

  export const cache = (known: () => Known, key: Key, until: Until, ask: (chain: string) => Promise<FoldPayload>, now: () => number): Cache => {
    const kept = new Map<string, Kept>()
    const keep = (chain: string, asked: string | undefined, payload: Promise<FoldPayload>): void => {
      kept.set(chain, { standing: { type: "Flying", asked }, payload })
      const still = (): boolean => kept.get(chain)?.payload === payload
      void payload.then(
        p => {
          if (!still()) return
          const named = key(new Map(Object.entries(p.read)))
          if (named === undefined) kept.delete(chain)
          else kept.set(chain, { standing: { type: "Landed", named, until: p.next === null ? null : until(p.next.at) }, payload })
        },
        () => still() && kept.delete(chain),
      )
    }
    return {
      of: chain => {
        const asked = key(known())
        const k = kept.get(chain)
        if (k !== undefined && fits(k, asked, now())) return k.payload
        const payload = ask(chain)
        keep(chain, asked, payload)
        return payload
      },
    }
  }
}
export default folds
