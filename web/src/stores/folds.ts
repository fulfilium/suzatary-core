// A fold of each chain, kept while nothing it read has moved (the box's heads of every chain, as the tab knows
// them, and the fold's own next change): the box's fold prices through every chain, so any chain moving is news to it,
// and the tab's own reads only the chains it names (`withUnnamed`). A fold
// asked while its answer is on its way waits on that ask when both asks name the same heads, or neither can. An ask made
// while a chain was unheard names none: a later reader that can waits for it, then judges it by what it read.
// A reader (`of`) takes a fold that has landed where nothing the tab was told differs from what it read: a chain the tab has
// not heard stands where the fold read it. A reread (`again`) asks its source unless every chain is heard where the fold read it.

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

  // What a reader does with the kept fold: takes it, waits for it to land and looks again, or asks anew.
  type Verdict = "Take" | "Wait" | "Ask"

  const judge = (k: Kept, asked: string | undefined, named: (read: Known) => string | undefined, now: number): Verdict => {
    switch (k.standing.type) {
      case "Flying":
        if (k.standing.asked === asked) return "Take"
        return k.standing.asked === undefined ? "Wait" : "Ask"
      case "Landed":
        return k.standing.named === named(k.standing.read) && (k.standing.until === null || now < k.standing.until) ? "Take" : "Ask"
    }
  }

  // `read` with each chain the fold does not name standing where `known` hears it: a fold that does not read a chain is
  // current with whatever it holds. A named chain absent from `read` stays absent, so the fold is asked again.
  export const withUnnamed = (read: FoldPayload["read"], named: readonly string[], known: Known): FoldPayload["read"] => ({
    ...read,
    ...Object.fromEntries([...known].flatMap(([name, h]) => (h === null || named.includes(name) ? [] : [[name, [...h]]]))),
  })

  export type Cache = {
    readonly of: (chain: string) => Promise<FoldPayload>
    readonly again: (chain: string) => Promise<FoldPayload>
  }

  // `known` is where the tab hears each chain now; `told` is what else has said a chain's heads, for a chain `known` lacks.
  export const cache = (known: () => Known, told: () => Known, key: Key, until: Until, ask: (chain: string) => Promise<FoldPayload>, now: () => number): Cache => {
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
    type Door = (chain: string) => Promise<FoldPayload>
    const take = (chain: string, heard: Known, named: (read: Known) => string | undefined, retake: Door): Promise<FoldPayload> => {
      const asked = key(heard)
      const fresh = (): Promise<FoldPayload> => {
        const payload = ask(chain)
        keep(chain, asked, payload)
        return payload
      }
      const k = kept.get(chain)
      if (k === undefined) return fresh()
      switch (judge(k, asked, named, now())) {
        case "Take":
          return k.payload
        case "Wait": {
          // `keep` registered first, so the flight has landed or been dropped by now.
          const look = (): Promise<FoldPayload> => retake(chain)
          return k.payload.then(look, look)
        }
        case "Ask":
          return fresh()
      }
    }
    const of: Door = chain => {
      const heard = known()
      return take(chain, heard, read => {
        const said = told()
        return key(new Map([...heard].map(([name, h]) => [name, h ?? said.get(name) ?? read.get(name) ?? null])))
      }, of)
    }
    const again: Door = chain => {
      const heard = known()
      return take(chain, heard, () => key(heard), again)
    }
    return { of, again }
  }
}
export default folds
