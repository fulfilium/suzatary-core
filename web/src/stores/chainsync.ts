// Each todo chain the tab reads, held by the core in its worker as a skeleton and the tab's own writes: restored from
// the device's log, its skeleton pulled from `GET /api/<chain>/skeleton`, the literals of its objects fetched by name
// from `GET /api/<chain>/content` and its own writes posted to `POST /api/<chain>/objects`, by the engines every store
// of objects goes through (`replicasync`, `written`). A reading reads every object a fold reads, so a chain is `readable`
// once the core holds each literal: what it lacks is fetched, the registers' frontiers first. The page holds none of it
// and asks.

import type { ChainStore, Core, Todos } from "./core"
import type { KeyStanding, SyncTold } from "../wire/generated/core"
import { boxHeadsIn, policyOf, standingIn } from "./core"
import content from "../prodrome/content"
import literals from "./literals"
import { DEVICE } from "./objects"
import type excluded from "./excluded"
import copies from "./copies"
import replicalog from "../prodrome/replicalog"
import replicasync from "../prodrome/replicasync"
import last from "../algebra/last"
import lo from "../algebra/lo"
import decisions from "./decisions"
import type journal from "../prodrome/journal"
import written from "./written"
import payload from "../wire/generated/payload"
import d from "../wire/decoder"
import storereads from "../wire/storereads"
import time from "../app/time"

export namespace chainsync {
  // `made`: the name of every object this tab made: each act's change, and each signature of one of them. `whole`
  // settles once the core holds the literal of every object a reading reads; `owner` is what the chain keeps of the
  // device's content.
  export type Chain = {
    readonly name: string
    readonly store: ChainStore
    readonly sync: replicasync.T
    readonly made: Set<string>
    readonly whole: () => Promise<void>
    readonly owner: content.Owner
  }

  // A reading of the chain moved, and the heads the box last said of it, none before it spoke.
  export type Said = { readonly type: "Chain"; readonly chain: string; readonly box: readonly string[] | null }
    // Changes of a chain made here, which an answer that lacks them is behind.
    | { readonly type: "Wrote"; readonly names: readonly string[] }

  type Effects = {
    readonly told: (reader: string, left: excluded.Told) => void
    readonly said: (s: Said) => void
    readonly refused: (why: string) => void
    // A chain's content fetch moved, or ended.
    readonly synced: (told: SyncTold) => void
    // The device's content rows no store keeps dropped, once every store has heard the box (`content.keepOnly`).
    readonly sweep: () => Promise<lo.Settled<null>>
    // The device's kept decisions for `chain`, spelled into it (`decisions.settle`).
    readonly settle: (chain: string) => Promise<journal.Settled>
    // Those that an object of `names` spells let go (`decisions.forgo`).
    readonly forgo: (chain: string, names: readonly string[]) => Promise<void>
  }

  type T = {
    // The chains the box serves, the open one among them: each is held, and pulled with the open one's exchange.
    readonly serve: (names: readonly string[]) => void
    // Every chain held, each restored or not yet.
    readonly held: () => readonly Chain[]
    // `name` restored.
    readonly ready: (name: string) => Promise<Chain>
    // `ready`, and where its skeleton has landed, the core holds every literal a reading reads; rejects where the box
    // cannot be asked, naming how many objects of the chain are not on this device yet.
    readonly readable: (name: string) => Promise<Chain>
    // What the chains keep of the device's content; none before the box named the chains served, since a sweep that does
    // not know them would drop what they keep.
    readonly owners: () => readonly content.Owner[] | null
    // What `name` wrote handed over, then `name` pulled, then every other chain served the same; whether `name`'s pull
    // ended whole.
    readonly exchange: (name: string) => Promise<boolean>
    // `name` as a decision is spelled into it, and what it wrote handed over with an exchange.
    readonly lends: (name: string) => decisions.Lends
    readonly handOver: (name: string) => Promise<void>
    // The reading of the first chain served; asks the box for nothing under the caller's lock, so it rejects where this device
    // does not hold all of it yet, and has the rest fetched for a later try.
    readonly first: () => Promise<Todos>
    // The reading of `c`, made once for each mark of its store and let go when the mark moves: every reader of the chain shares
    // it, so a question that reads it twice in one mark builds it once.
    readonly todos: (c: Chain) => Todos
    // What `key` is to `actor` in `name`, read from what stands; none where the box names no root.
    readonly standing: (name: string, actor: string, key: string) => Promise<KeyStanding | null>
    // `name`'s unsent writes `shown` let go and the chain taken again from the box; what the reset could not do. Refused
    // while it holds an unsent write the reader was not shown.
    readonly reset: (name: string, shown: ReadonlySet<string>) => Promise<readonly string[]>
    readonly shown: (on: boolean) => Promise<void>
    readonly elsewhere: (name: string, was: readonly string[], now: readonly string[]) => readonly string[]
  }

  const Losses = d.json(d.obj<{ losses: string[] }>({ losses: d.arr(d.str) }))
  const Names = d.json(d.arr(d.str))
  // A signature is this tab's when the change it signs is, as the core reads what signs what.
  const signaturesMade = (c: Chain): void => {
    const through = Names(c.store.made_through(JSON.stringify([...c.made])))
    if (through.type === "Val") for (const n of through.v) c.made.add(n)
  }

  export const of = (core: Core, fx: Effects): T => {
    const chains = new Map<string, Chain>()
    // The chains the box serves, none known before a page named them.
    let served: readonly string[] | null = null

    const writes = written.of<string>(
      core,
      name => {
        const c = of1(name)
        return {
          noun: "act",
          drawn: true,
          store: c.store,
          exclusive: c.sync.exclusive,
          stepped: step => c.sync.stepped(step),
          post: (literals, since) => {
            signaturesMade(c)
            return storereads.chainPost(name, literals, since)
          },
          signs: () => {
            const policy = policyOf(c.store)
            return policy === null ? "Unknown" : policy.root === null ? "Unsigned" : "Signs"
          },
          settle: () => fx.settle(name).then(s => s.again),
        }
      },
      fx.refused,
      // A chain's write is named by the page as it is made (sync.ts).
      () => {},
    )

    const of1 = (name: string): Chain => {
      const known = chains.get(name)
      if (known !== undefined) return known
      const store = new core.Chain()
      const said = (): void => {
        fx.said({ type: "Chain", chain: name, box: boxHeadsIn(store) })
        // A kept decision the box took is let go, and one whose objects a store started over lost is spelled again. The
        // hand-over settles first and paces itself, so it is also what tries again.
        void fx.settle(name).then(s => (s.spelled > 0 || s.again ? writes.handOver(name) : undefined)).catch(() => {})
      }
      const moved = (type: "Asked" | "Came" | "Lost") => (bytes: number): void => fx.synced({ of: "Chain", name, event: { type, bytes } })
      const bars: literals.Bars = { asked: moved("Asked"), came: moved("Came"), lost: moved("Lost") }
      const fetcher = literals.fetcher(store, `the chain ${name}`, new core.Fetches(), hashes => storereads.chainContent(name, hashes), bars, () => {})
      // However the fetch ends, the sync mark is told what the chain still lacks. A store started over since the fetch
      // began has no skeleton: it lacks nothing and is not whole.
      const whole = async (): Promise<void> => {
        try {
          if (await literals.whole(fetcher, store)) said()
        } finally {
          if (sync.sync.landed()) fx.synced({ of: "Lacks", chain: name, objects: literals.lacking(store) })
        }
      }
      const sync = replicasync.of(
        {
          name: copies.chain(name),
          held: store,
          ask: since => storereads.chainSkeletonText(name, since),
          form: bytes => replicalog.formOf(core.chain_form(bytes)),
          holds: "OwnWrites",
          own: {
            ...replicasync.NO_OWN,
            landed: async () => {
              const swept = await fx.sweep()
              if (swept.type === "Error") fx.told(`row/${copies.kept(copies.chain(name))}`, copies.unread(copies.chain(name), swept.e))
              void whole().catch(() => {})
            },
          },
          now: time.now,
          device: DEVICE,
        },
        {
          ...copies.words(copies.chain(name), fx.told),
          bars: () => {},
          moved: said,
          replaced: () => fx.synced({ of: "Anew", chain: name }),
        },
      )
      const held = { name, store, sync, made: new Set<string>(), whole, owner: literals.owner(store) }
      chains.set(name, held)
      return held
    }

    const ready = async (name: string): Promise<Chain> => {
      const c = of1(name)
      await c.sync.sync.restored.get()
      return c
    }
    const readable = async (name: string): Promise<Chain> => {
      const c = await ready(name)
      if (!c.sync.sync.landed()) return c
      await c.whole().catch((e: unknown) => {
        throw new Error(`${literals.lacking(c.store)} objects of the chain ${name} are not on this device yet (${lo.reason(e)})`)
      })
      return c
    }
    const pull = async (name: string): Promise<boolean> => {
      const c = await ready(name)
      await c.sync.caughtUp()
      const handed = writes.handOver(name).catch(() => {})
      const whole = await c.sync.want()
      await c.whole().catch(() => {})
      await handed
      await writes.handOver(name).catch(() => {})
      return whole
    }
    const exchange = async (name: string): Promise<boolean> => {
      const whole = await pull(name)
      for (const other of served ?? []) if (other !== name) void pull(other)
      return whole
    }

    const kept = new Map<string, last.T<number, Todos>>()
    const todos = (c: Chain): Todos => {
      const memo = kept.get(c.name) ?? last.of<number, Todos>((a, b) => a === b, t => t.free())
      kept.set(c.name, memo)
      return memo(c.store.version(), () => c.store.todos())
    }

    const standing = async (name: string, actor: string, key: string): Promise<KeyStanding | null> => {
      const c = await readable(name)
      const root = policyOf(c.store)?.root ?? null
      return root === null ? null : standingIn(todos(c), root, actor, key)
    }

    const lends = (name: string): decisions.Lends => {
      const c = of1(name)
      const whole = decisions.fetches(c.whole, () => literals.lacking(c.store))
      return {
        turn: decisions.alone(`chain/${name}`, c.sync, whole),
        restored: c.sync.sync.restored,
        landed: c.sync.sync.landed,
        seen: names => c.store.seen(names),
        mine: names => {
          const fresh = names.filter(n => !c.made.has(n))
          for (const n of fresh) c.made.add(n)
          if (fresh.length > 0) fx.said({ type: "Wrote", names: fresh })
        },
        planner: decisions.planned(async (events, named) => {
          whole.readsWhole()
          return writes.own(name, written.appended(c.store, events), named, frame => c.sync.kept(frame))
        }, async decision => {
          whole.readsWhole()
          const reading = todos(c)
          const untrusted = JSON.stringify(policyOf(c.store)?.untrusted ?? [])
          return lost => {
            if (lost.length > 0) return lost
            const { event, follows } = d.orThrow("a change of a todo", reading.spell(decision, untrusted), payload.Spelled)
            return [event, ...follows]
          }
        }),
      }
    }
    const first = async (): Promise<Todos> => {
      const name = served?.[0]
      if (name === undefined) throw new Error("the box has not named its chains yet")
      const c = await ready(name)
      if (!c.sync.sync.landed()) throw new Error(`this device holds no copy of the chain ${name} yet`)
      const lacking = literals.lacking(c.store)
      if (lacking > 0) {
        void c.whole().catch(() => {})
        throw new Error(`${lacking} objects of the chain ${name} are not on this device yet`)
      }
      return todos(c)
    }

    const reset = async (name: string, shown: ReadonlySet<string>): Promise<readonly string[]> => {
      const c = await ready(name).catch(() => of1(name))
      return c.sync.resetAfter(async () => {
        const read = Losses(c.store.unsent_reading())
        if (read.type === "Error") return [`the core's unsent reading: ${read.e}`]
        const losses = read.v.losses
        const unshown = losses.filter(l => !shown.has(l)).length
        if (unshown > 0) return [`this browser kept ${unshown} more unsent ${unshown === 1 ? "act" : "acts"} since the reset was offered, so nothing was reset: look again at what it loses`]
        // The decision goes before its objects, or the next settling would spell it again. One that no object spells yet
        // is not lost: it is spelled onto the chain the reset starts.
        await fx.forgo(name, losses)
        if (losses.length > 0) await c.sync.kept(c.store.let_go(JSON.stringify(losses)))
        return []
      })
    }

    return {
      serve: names => {
        served = names
        for (const name of names) of1(name)
      },
      owners: () => (served === null ? null : [...chains.values()].map(c => c.owner)),
      held: () => [...chains.values()],
      ready,
      readable,
      exchange,
      lends,
      handOver: name => exchange(name).then(() => undefined),
      first,
      todos,
      standing,
      reset,
      shown: on => Promise.all([...chains.values()].map(c => c.sync.shown(on))).then(() => undefined),
      elsewhere: (name, was, now) => {
        const c = of1(name)
        const news = Names(c.store.elsewhere(JSON.stringify(was), JSON.stringify(now), JSON.stringify([...c.made])))
        return news.type === "Val" ? news.v : []
      },
    }
  }
}
export default chainsync
