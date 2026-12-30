// The box's fold of each chain, kept while nothing it read has moved (the box's heads of every chain, as the tab knows
// them, and the fold's own next change): a fold prices through every chain, so any chain moving is news to each. A fold
// asked while its answer is on its way waits on that ask, whoever asks and whether or not the tab has heard every chain's heads.
// A fold that has landed stands for a chain the tab has not heard: nothing says that chain moved from where the fold read it.

import type { FoldPayload } from "../wire/generated/wire"
import type heads from "../prodrome/heads"
import loaded from "../pages/loaded"

export namespace folds {
  // Each chain the box serves, and its heads as the tab last heard them from the box, `null` for never.
  export type Known = ReadonlyMap<string, heads.Heads | null>

  // What names what a fold read, `undefined` while some chain's heads are unknown.
  export type Key = (known: Known) => string | undefined

  // `suzatary_api::fold_key`, once the views module has loaded.
  export const keyOf: Key = known => loaded.views().fold_key(JSON.stringify([...known]))

  // The instant, in epoch milliseconds, a fold's next change names: `suzatary_api::fold_key::until_ms`, once the views module has loaded.
  export type Until = (at: string) => number

  export const untilOf: Until = at => loaded.views().fold_until(at)

  // An ask on its way, found by the heads it was asked with, or an answer found by the heads it read, which `named` names:
  // good until `until`, the instant the fold next moves, `null` for never.
  type Standing =
    | { readonly type: "Flying"; readonly asked: string | undefined }
    | { readonly type: "Landed"; readonly read: Known; readonly named: string; readonly until: number | null }
  type Kept = { readonly standing: Standing; readonly payload: Promise<FoldPayload> }

  const fits = (k: Kept, known: Known, key: Key, now: number): boolean => {
    switch (k.standing.type) {
      case "Flying":
        return k.standing.asked === key(known)
      case "Landed": {
        const { read, named, until } = k.standing
        const heardOr = new Map([...known].map(([chain, h]) => [chain, h ?? read.get(chain) ?? null]))
        return named === key(heardOr) && (until === null || now < until)
      }
    }
  }

  export type Cache = {
    readonly of: (chain: string) => Promise<FoldPayload>
    // Drops what has landed: for a switch of chain, after which what was heard of a chain is no longer being heard.
    readonly forget: () => void
  }

  export const cache = (known: () => Known, key: Key, until: Until, ask: (chain: string) => Promise<FoldPayload>, now: () => number): Cache => {
    const kept = new Map<string, Kept>()
    const keep = (chain: string, asked: string | undefined, payload: Promise<FoldPayload>): void => {
      kept.set(chain, { standing: { type: "Flying", asked }, payload })
      const still = (): boolean => kept.get(chain)?.payload === payload
      void payload.then(
        p => {
          if (!still()) return
          const read: Known = new Map(Object.entries(p.read))
          const named = key(read)
          if (named === undefined) kept.delete(chain)
          else kept.set(chain, { standing: { type: "Landed", read, named, until: p.next === null ? null : until(p.next.at) }, payload })
        },
        () => still() && kept.delete(chain),
      )
    }
    return {
      of: chain => {
        const heard = known()
        const k = kept.get(chain)
        if (k !== undefined && fits(k, heard, key, now())) return k.payload
        const payload = ask(chain)
        keep(chain, key(heard), payload)
        return payload
      },
      forget: () => {
        for (const [chain, k] of kept) if (k.standing.type === "Landed") kept.delete(chain)
      },
    }
  }
}
export default folds
