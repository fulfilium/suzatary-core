// Each todo chain the tab reads, held by the core in its worker as a skeleton and the tab's own writes: restored from
// the device's log, its skeleton pulled from `GET /api/<chain>/skeleton`, the literals of its objects fetched by name
// from `GET /api/<chain>/content` and its own writes posted to `POST /api/<chain>/objects`, by the engines every store
// of objects goes through (`replicasync`, `written`). A reading reads every object a fold reads, so a chain is `readable`
// once the core holds each literal: what it lacks is fetched, the registers' frontiers first. The page holds none of it
// and asks.

import type { ChainStore, Core, Standing } from "./core"
import { boxHeadsIn, policyOf, standingIn } from "./core"
import content from "../prodrome/content"
import literals from "./literals"
import { carried, dropCarried, DEVICE } from "./objects"
import type excluded from "./excluded"
import copies from "./copies"
import replicalog from "../prodrome/replicalog"
import replicasync from "../prodrome/replicasync"
import lo from "../algebra/lo"
import signer from "./signer"
import written from "./written"
import idb from "../app/idb"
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

  export type Effects = {
    readonly told: (reader: string, left: excluded.Told) => void
    readonly said: (s: Said) => void
    readonly refused: (why: string) => void
    // The device's content rows no store keeps dropped, once every store has heard the box (`content.keepOnly`).
    readonly sweep: () => Promise<lo.Settled<null>>
  }

  export type T = {
    // The chains the box serves, the open one among them: each is held, and pulled with the open one's exchange.
    readonly serve: (names: readonly string[]) => void
    // Every chain held, each restored or not yet.
    readonly held: () => readonly Chain[]
    // `name` restored, the acts an earlier build kept of it carried in.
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
    // `event` sealed onto `name` as `actor`, signed where the box names a root, kept, and handed over behind the answer.
    readonly act: (name: string, event: string, actor: string) => Promise<Chain>
    // What `key` is to `actor` in `name`, read from what stands; none where the box names no root.
    readonly standing: (name: string, actor: string, key: string) => Promise<Standing | null>
    // `name`'s unsent writes `shown` let go and the chain taken again from the box; what the reset could not do. Refused
    // while it holds an unsent write the reader was not shown.
    readonly reset: (name: string, shown: ReadonlySet<string>) => Promise<readonly string[]>
    readonly shown: (on: boolean) => Promise<void>
    readonly elsewhere: (name: string, was: readonly string[], now: readonly string[]) => readonly string[]
  }

  // What an act says where it cannot be kept, in the words the page shows.
  const UNLANDED = "this browser holds no chain yet — syncing first; nothing was recorded"
  // A chain's content fetch says nothing to the sync bars: a chain is small beside the lines.
  const NO_BARS: literals.Bars = { asked: () => {}, came: () => {}, lost: () => {} }

  const Losses = d.json(d.obj<{ losses: string[] }>({ losses: d.arr(d.str) }))
  type Unsent = { readonly hash: string; readonly literal: string }
  const Posts = d.json(d.arr(d.arr(d.obj<Unsent>({ hash: d.str, literal: d.str }))))
  const unsentOf = (store: ChainStore): readonly Unsent[] => {
    const posts = Posts(store.unsent())
    return posts.type === "Val" ? posts.v.flat() : []
  }
  // An unsigned change waits out of the posts under a root.
  const Names = d.json(d.arr(d.str))
  const unsentNames = (store: ChainStore): ReadonlySet<string> => {
    const unsigned = Names(store.unsigned())
    return new Set([...unsentOf(store).map(o => o.hash), ...(unsigned.type === "Val" ? unsigned.v : [])])
  }
  type Admission = { readonly type: "Admitted" } | { readonly type: "Pending"; readonly why: string } | { readonly type: "Refused"; readonly why: string }
  const Admitted = d.json(
    d.sum<Admission, "type">("type", { Admitted: {}, Pending: { why: d.str }, Refused: { why: d.str } }),
  )
  // A signature is this tab's when the change it signs is, as the core reads what signs what.
  const signaturesMade = (c: Chain): void => {
    const through = Names(c.store.made_through(JSON.stringify([...c.made])))
    if (through.type === "Val") for (const n of through.v) c.made.add(n)
  }

  // A chain's row as builds before the chains moved into the core kept it: all it held, and the names the box was known
  // to hold. What it held beyond those is what the box has not taken.
  const Row = d.map(
    d.obj<{ objects: { hash: string; literal: string }[]; synced: string[] }>({
      objects: d.arr(d.obj<{ hash: string; literal: string }>({ hash: d.str, literal: d.str })),
      synced: d.arr(d.str),
    }),
    row => {
      const synced = new Set(row.synced)
      return row.objects.filter(o => !synced.has(o.hash)).map(o => o.literal)
    },
  )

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
        }
      },
      fx.refused,
    )

    // A chain is made the first time anything names it.
    const of1 = (name: string): Chain => {
      const known = chains.get(name)
      if (known !== undefined) return known
      const store = new core.Chain()
      const said = (): void => fx.said({ type: "Chain", chain: name, box: boxHeadsIn(store) })
      const fetcher = literals.fetcher(store, `the chain ${name}`, new core.Fetches(), hashes => storereads.chainContent(name, hashes), NO_BARS, () => {})
      // A reading waits for every literal, so the page is told once they are all held, never at each answer: a page that
      // reads again at each of many answers asks the worker for a reading it cannot yet make.
      const whole = async (): Promise<void> => {
        const lacked = literals.lacking(store) > 0
        await literals.whole(fetcher, store)
        if (lacked) said()
      }
      const sync = replicasync.of(
        {
          name: copies.chain(name),
          held: store,
          ask: since => storereads.chainSkeletonText(name, since),
          form: bytes => replicalog.formOf(core.chain_form(bytes)),
          // The tab writes the chain's objects: a copy of an earlier build's is kept aside whole until its writes the box
          // has not taken are carried (`upgrade`).
          holds: "OwnWrites",
          // After the last landing the content no skeleton names is let go, and the content the landing named is
          // fetched at once: a reading then finds it held. A fetch that fails is asked again by the reading that needs it.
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
          // Every move is said, even one that moved no reading: what is unsent and the box's heads are read too.
          moved: said,
          replaced: () => {},
        },
      )
      const held = { name, store, sync, made: new Set<string>(), whole, owner: literals.owner(store) }
      chains.set(name, held)
      return held
    }

    const ready = async (name: string): Promise<Chain> => {
      const c = of1(name)
      await c.sync.sync.restored.get()
      await carrying(c)
      await upgrading(c)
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
    // Once per chain and page: the acts an earlier build kept, written as this tab's own and kept on the device before
    // their row goes. A row that does not read is kept, and named with the one reset that writes over it.
    const carries = new Map<string, Promise<void>>()
    const carryRow = (chain: string): string => `carry/${chain}`
    const carrying = (c: Chain): Promise<void> => {
      const known = carries.get(c.name)
      if (known !== undefined) return known
      const p = carried(
        c.name,
        Row,
        acts => (acts.length === 0 ? Promise.resolve() : c.sync.exclusive(() => c.sync.kept(c.store.writing(JSON.stringify(acts))))),
        why => fx.told(carryRow(c.name), copies.unread(copies.chain(c.name), `the acts an earlier build kept unsent: ${why}`)),
      )
      // A carry that failed is tried again by the next question of the chain.
      carries.set(c.name, p.catch((e: unknown) => {
        carries.delete(c.name)
        throw e
      }))
      return p
    }

    // Once per chain and page: the writes the form before the skeleton kept, with the box's answer to each, carried
    // from the earlier build's copy, which stays aside whole, into this core, and kept on the device before anything is
    // let go. The exchange posts what the box has not taken; the copy is let go once none of them waits to be posted, a
    // refused one held here, named. A copy that does not read stays, and is named.
    const upgrades = new Map<string, Promise<void>>()
    // The names carried from an earlier copy, which that copy is kept for until none is unsent.
    const awaited = new Map<string, ReadonlySet<string>>()
    const Carried = d.json(d.arr(d.obj<{ hash: string }>({ hash: d.str })))
    const upgrade = async (c: Chain): Promise<void> => {
      if (!(await c.sync.earlier())) return
      const copy = await c.sync.earlierCopy()
      // Only the form before the skeleton is read; a part of another build's stays aside, as it is, and named nowhere.
      const before = (bytes: Uint8Array): boolean => core.objects_form(bytes) === "This"
      const snapshot = copy?.snapshot !== undefined && before(copy.snapshot) ? copy.snapshot : undefined
      const frames = copy?.frames.filter(before) ?? []
      if (snapshot === undefined && frames.length === 0) return
      const earlier = new core.EarlierChain()
      try {
        earlier.load(snapshot, replicalog.framed(frames))
        const own = earlier.own_writes()
        const names = Carried(own)
        if (names.type === "Error") throw new Error(names.e)
        await c.sync.exclusive(() => c.sync.kept(c.store.carry(own)))
        for (const n of names.v) c.made.add(n.hash)
        awaited.set(c.name, new Set(names.v.map(n => n.hash)))
      } catch (e: unknown) {
        fx.told(carryRow(c.name), copies.unread(copies.chain(c.name), `the acts an earlier build kept unsent: ${lo.reason(e)}`))
      } finally {
        earlier.free()
      }
    }
    const upgrading = (c: Chain): Promise<void> => {
      const known = upgrades.get(c.name)
      if (known !== undefined) return known
      // An upgrade that failed is tried again by the next question of the chain.
      const p = upgrade(c)
      upgrades.set(c.name, p.catch((e: unknown) => {
        upgrades.delete(c.name)
        throw e
      }))
      return p
    }
    // The earlier copy let go once none of the writes carried from it waits to be posted.
    const settled = async (c: Chain): Promise<void> => {
      const carried = awaited.get(c.name)
      if (carried === undefined) return
      const unsent = unsentNames(c.store)
      if ([...carried].some(n => unsent.has(n))) return
      await c.sync.dropEarlier()
      awaited.delete(c.name)
    }

    // What another tab let go or wrote is read before anything is posted; nothing is posted before the box named the
    // chain's root, so what a pull names it for goes after the pull.
    const pull = async (name: string): Promise<boolean> => {
      const c = await ready(name)
      await c.sync.caughtUp()
      // The hand-over goes beside the pull, never before it: a post the box is slow to answer delays no pull.
      const handed = writes.handOver(name).catch(() => {})
      const whole = await c.sync.want()
      // What the pull landed is fetched before the exchange ends, so a device that goes offline after it still reads the
      // chain. A fetch that fails is asked again by the reading that needs it.
      await c.whole().catch(() => {})
      // What waited for the box to name the chain's root goes once a pull has named it, on the same lane, after the first.
      await handed
      await writes.handOver(name).catch(() => {})
      await settled(c).catch((e: unknown) => fx.told(carryRow(name), copies.unread(copies.chain(name), `the earlier copy was not let go: ${lo.reason(e)}`)))
      return whole
    }
    const exchange = async (name: string): Promise<boolean> => {
      const whole = await pull(name)
      for (const other of served ?? []) if (other !== name) void pull(other)
      return whole
    }

    const standing = async (name: string, actor: string, key: string): Promise<Standing | null> => {
      const c = await readable(name)
      const root = policyOf(c.store)?.root ?? null
      if (root === null) return null
      const todos = c.store.todos()
      try {
        return standingIn(todos, root, actor, key)
      } finally {
        todos.free()
      }
    }

    // Under a root nothing is sealed that this device cannot sign with a key the chain trusts, as the core reads it:
    // the box would refuse it. A key trusted since the last pull reads trusted after one exchange.
    const admission = async (name: string, actor: string, key: string | undefined): Promise<lo.Settled<Admission>> => Admitted((await readable(name)).store.admission(actor, key))
    const trusted = async (name: string, actor: string): Promise<void> => {
      const key = (await signer.existing())?.public
      const now = await admission(name, actor, key)
      const after = now.type === "Val" && now.v.type === "Pending" ? (await exchange(name), await admission(name, actor, key)) : now
      if (after.type !== "Val") throw new Error(`the core could not read this device's standing (${after.e})`)
      if (after.v.type !== "Admitted") throw new Error(after.v.why)
    }

    // Sealed, signed and kept in the chain's turn, in one move; once kept the act stands, and a signature that fails is
    // said, never thrown: the next hand-over signs it.
    const act = async (name: string, event: string, actor: string): Promise<Chain> => {
      if (!idb.available()) throw new Error("this browser keeps nothing (no IndexedDB), so an act here would be forgotten — nothing was recorded")
      const c = await ready(name)
      // What another tab did is read first: a reset there is what the act is sealed onto. A chain this device never
      // landed, or one a reset started over, is filled from the box before anything is sealed onto it.
      await c.sync.caughtUp()
      if (!c.sync.sync.landed()) await exchange(name)
      if (!c.sync.sync.landed()) throw new Error(UNLANDED)
      await trusted(name, actor)
      const signed = await c.sync.exclusive(async () => {
        // Read again in the act's own turn, so the plan is made over what the device holds now.
        await c.sync.read()
        if (!c.sync.sync.landed()) throw new Error(UNLANDED)
        const before = unsentNames(c.store)
        // The core's refusal of the act passes in its own words; only a keep that failed is the browser's.
        const kept = (frame: Uint8Array): Promise<void> =>
          c.sync.kept(frame).catch((e: unknown) => {
            throw new Error(`this browser could not keep the act (${e instanceof Error ? e.message : String(e)}) — nothing was recorded`)
          })
        const signed = await writes.own(name, c.store, [event], kept)
        // The change and its signature, kept in the one frame.
        for (const n of unsentNames(c.store)) if (!before.has(n)) c.made.add(n)
        return signed
      })
      if (signed.type === "Partly") fx.refused(`The act was kept unsigned (${signed.why}); the next sync signs it.`)
      void exchange(name)
      return c
    }

    // In the reset's own turn, once the log is read: an act another tab kept and the reader was not shown stops it; what
    // the reader was shown is let go and kept before anything is dropped. A row of an earlier build that did not read is
    // written over.
    const reset = async (name: string, shown: ReadonlySet<string>): Promise<readonly string[]> => {
      const c = await ready(name).catch(() => of1(name))
      const stopped = await c.sync.resetAfter(async () => {
        const read = Losses(c.store.unsent_reading())
        if (read.type === "Error") return [`the core's unsent reading: ${read.e}`]
        const losses = read.v.losses
        const unshown = losses.filter(l => !shown.has(l)).length
        if (unshown > 0) return [`this browser kept ${unshown} more unsent ${unshown === 1 ? "act" : "acts"} since the reset was offered, so nothing was reset: look again at what it loses`]
        if (losses.length > 0) await c.sync.kept(c.store.let_go(JSON.stringify(losses)))
        return []
      })
      if (stopped.length === 0) {
        await dropCarried(name)
        carries.delete(name)
        fx.told(carryRow(name), copies.unread(copies.chain(name), null))
      }
      return stopped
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
      act,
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
