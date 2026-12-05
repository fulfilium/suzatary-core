// The inbox, one store of the core's worker: its skeleton pulled by `GET /api/stores/inbox/skeleton` (the engine every
// store goes through, `replicasync`), and the literals of its objects fetched by name (`content`, the lines' fetch) into
// the device's content rows and the core. A reading reads every object a fold reads, so it asks `whole` first: the
// content the core lacks is fetched, the open proposals' first, until it lacks none.

import type { Proposals } from "./core"
import type excluded from "./excluded"
import type stores from "./stores"
import type { Fetches } from "../prodrome/content"
import { holdInbox, inboxHeld, inboxLacking, inboxNamed, letGoInbox } from "./core"
import content from "../prodrome/content"
import replicasync from "../prodrome/replicasync"
import copies from "./copies"
import replicalog from "../prodrome/replicalog"
import { CONTENT, DEVICE } from "./objects"
import lo from "../algebra/lo"
import http from "../wire/http"
import storereads from "../wire/storereads"
import time from "../app/time"

export namespace inboxsync {
  export type Effects = {
    readonly told: (reader: string, left: excluded.Told) => void
    readonly bars: (name: stores.Name, e: stores.Sync) => void
    readonly moved: () => void
    readonly replaced: () => void
    // The device's content rows no store keeps dropped, once every store has heard the box (`content.keepOnly`).
    readonly sweep: () => Promise<lo.Settled<null>>
  }

  export type T = {
    readonly engine: replicasync.Store
    // What the inbox keeps of the device's content: every object its skeleton names, and the prints the core holds.
    readonly owner: content.Owner
    // Settles once the core holds the literal of every object a reading reads; rejects where the box cannot be asked.
    readonly whole: () => Promise<void>
    // How many objects a reading reads that the core does not hold the literal of.
    readonly lacking: () => number
    readonly shown: (on: boolean) => Promise<void>
  }

  const NAME = "inbox"
  // As the lines: one content answer out at a time over HTTP/1.1, where a page already holds three connections for streams.
  const AT_ONCE: http.AtOnce = { h1: 1, multiplexed: 4 }

  export const of = (held: Proposals, fx: Effects, form: (bytes: Uint8Array) => replicalog.Form, fetches: Fetches): T => {
    const fetcher = content.fetcher<content.Named>(
      fetches,
      CONTENT,
      {
        ask: hashes => storereads.content(NAME, hashes),
        asked: bytes => fx.bars(NAME, { type: "Asked", bytes }),
        came: bytes => fx.bars(NAME, { type: "Came", bytes }),
        lost: bytes => fx.bars(NAME, { type: "Lost", bytes }),
        atOnce: () => http.atOnce(AT_ONCE),
        lacking: names => {
          const held_ = new Set(inboxHeld(held))
          return new Set(names.filter(n => !held_.has(n)))
        },
        held: rows => {
          if (holdInbox(held, rows).length > 0) fx.moved()
          return Promise.resolve()
        },
        // The inbox's content route answers a literal for every name.
        husked: () => Promise.reject(new Error("the box answered an inbox object with a husk")),
      },
      () => null,
    )

    // The frontier last prefetched, so that each landing is prefetched once, and again after a prefetch that failed.
    let ahead: string | null = null
    const prefetched = (frontier: string): void => {
      if (ahead === frontier) return
      ahead = frontier
      const { first, rest } = inboxLacking(held)
      void fetcher.fetch("Ahead", [...first, ...rest]).catch(() => {
        ahead = null
      })
    }

    const engine = replicasync.of(
      {
        name: NAME,
        held,
        ask: storereads.inboxSkeletonText,
        form,
        // The tab writes no inbox object yet; a copy of an earlier build's is kept aside all the same, never dropped, so
        // that a write kept in it is not lost to the form's change (`LOCALWRITES` §5.5).
        holds: "OwnWrites",
        // After the last landing the content no skeleton names is let go, like the lines' landing, and once a reading has
        // asked for the inbox its content is kept on the device behind it, so that an offline reading finds it.
        own: {
          ...replicasync.NO_OWN,
          landed: async () => {
            const swept = await fx.sweep()
            if (swept.type === "Error") fx.told(`row/${copies.kept(NAME)}`, copies.unread(NAME, swept.e))
            if (held.wanted()) prefetched(held.since())
          },
        },
        now: time.now,
        device: DEVICE,
      },
      { ...copies.words(NAME, fx.told), bars: e => fx.bars(NAME, e), moved: said => (said === "[]" ? undefined : fx.moved()), replaced: fx.replaced },
    )

    // The objects a reading lacks fetched, the open proposals' before the rest, until none is lacking. A fetch that fails
    // rejects the wait: a reading then says what it lacks.
    const whole = async (): Promise<void> => {
      for (;;) {
        const { first, rest } = inboxLacking(held)
        if (first.length + rest.length === 0) return
        if (first.length > 0) await fetcher.fetch("First", first)
        if (rest.length > 0) await fetcher.fetch("Behind", rest)
      }
    }

    const owner: content.Owner = {
      heard: () => held.heard(),
      names: () => Promise.resolve(new Set(inboxNamed(held))),
      held: () => inboxHeld(held),
      letGo: names => Promise.resolve(letGoInbox(held, names)),
    }

    const lacking = (): number => {
      const { first, rest } = inboxLacking(held)
      return first.length + rest.length
    }

    return {
      engine,
      owner,
      whole,
      lacking,
      shown: on => {
        fetcher.shown(on)
        return engine.shown(on)
      },
    }
  }
}
export default inboxsync
