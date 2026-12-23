// A store the core holds as a skeleton, whose literals it holds by name: fetched from the box's content route into the
// device's content rows and the core, its claim on those rows, and the fetch that runs until a reading lacks none. The
// inbox and every chain are two of them.

import type { Literals } from "./core"
import { heldLiterals, holdLiterals, lackingLiterals, letGoLiterals, namedLiterals } from "./core"
import type { Fetches } from "../prodrome/content"
import content from "../prodrome/content"
import http from "../wire/http"
import type { ContentPayload } from "../wire/generated/wire"
import { CONTENT } from "./objects"

export namespace literals {
  // A store that has heard the box, so that the names its skeleton gives are all it keeps.
  export type Held = Literals & { readonly heard: () => boolean }

  // As the lines: one content answer out at a time over HTTP/1.1, where a page already holds three connections for streams.
  const AT_ONCE: http.AtOnce = { h1: 1, multiplexed: 4 }

  export type Bars = { readonly asked: (bytes: number) => void; readonly came: (bytes: number) => void; readonly lost: (bytes: number) => void }

  // The content of the objects of `store` fetched by `ask`, held by the core; `moved` when a literal came that it lacked.
  // `noun` names the store where the box answers a husk, which only the lines' content does.
  export const fetcher = (store: Literals, noun: string, fetches: Fetches, ask: (hashes: readonly string[]) => Promise<ContentPayload>, bars: Bars, moved: () => void): content.Fetcher<content.Named> =>
    content.fetcher<content.Named>(
      fetches,
      CONTENT,
      {
        ask,
        ...bars,
        atOnce: () => http.atOnce(AT_ONCE),
        lacking: names => {
          const held = new Set(heldLiterals(store))
          return new Set(names.filter(n => !held.has(n)))
        },
        held: rows => {
          if (holdLiterals(store, rows).length > 0) moved()
          return Promise.resolve()
        },
        husked: () => Promise.reject(new Error(`the box answered an object of ${noun} with a husk`)),
      },
      () => null,
    )

  // What `store` keeps of the device's content: every object its skeleton names, and the prints its core holds.
  export const owner = (store: Held): content.Owner => ({
    heard: () => store.heard(),
    names: () => Promise.resolve(new Set(namedLiterals(store))),
    held: () => heldLiterals(store),
    letGo: names => Promise.resolve(letGoLiterals(store, names)),
  })

  // Settles once the core holds the literal of every object a reading reads: what it reads first is fetched beside the
  // rest, and the loop asks again. Whether any was lacking at first. Rejects where the box cannot be asked.
  export const whole = async (fetcher: content.Fetcher<content.Named>, store: Literals): Promise<boolean> => {
    let asks = 0
    await content.until(
      fetcher,
      () => {
        asks += 1
        const { first, rest } = lackingLiterals(store)
        return [
          ["First", first],
          ["Behind", rest],
        ]
      },
      () => undefined,
    )
    return asks > 1
  }

  // How many objects a reading reads that the core does not hold the literal of.
  export const lacking = (store: Literals): number => {
    const { first, rest } = lackingLiterals(store)
    return first.length + rest.length
  }
}
export default literals
