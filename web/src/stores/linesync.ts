// The lines as one store of the core's worker. The core holds their replica whole (`Lines`); this fetches what it lacks
// and keeps each move it answers on the device as its frame (`replicalog`), holding no node, key or head of its own.

import type { Lines } from "./core"
import type stores from "./stores"
import type { Fetches } from "../prodrome/content"
import { CoreError, copiesOf, heldOf, holdAdmitted, husksOf, lackingIn, lackingOf, keptOf, lacksIn, movedOf, owedOf, planOf, TITLES_SCOPE, wholeOf, writtenAt } from "./core"
import content from "../prodrome/content"
import replicasync from "../prodrome/replicasync"
import copies from "./copies"
import excluded from "./excluded"
import ownlines from "./ownlines"
import d from "../wire/decoder"
import phases from "../prodrome/phases"
import replicalog from "../prodrome/replicalog"
import { CONTENT, DEVICE } from "./objects"
import lo from "../algebra/lo"
import once from "../algebra/once"
import serial from "../algebra/serial"
import idb from "../app/idb"
import type rendered from "../app/rendered"
import http from "../wire/http"
import storereads from "../wire/storereads"
import type { SyncEvent } from "../wire/generated/core"
import type { SkeletonNode, SkeletonScope } from "../wire/generated/wire"
import time from "../app/time"

export namespace linesync {
  // Which conversations a move touched, or all of them after a reset or a later epoch.
  export type Moved = "All" | readonly string[]

  // Who hears the lines: a reading's leavings by reader, a pull's progress, a move, and the words of some conversations
  // handed to the core.
  type Effects = {
    readonly told: (reader: string, left: excluded.Told) => void
    readonly bars: (name: stores.Name, e: SyncEvent) => void
    readonly moved: (conversations: Moved) => void
    // Of them, those whose every line and every node they rest on is now held: what a search over part reads more of.
    readonly came: (conversations: readonly string[], whole: readonly string[]) => void
    readonly replaced: () => void
    // The device's content rows no store keeps dropped, once every store has heard the box (`content.keepOnly`).
    readonly sweep: () => Promise<lo.Settled<null>>
  }

  export type T = {
    readonly engine: replicasync.Store
    // What the lines keep of the device's content: the plan's names, and the prints the core holds.
    readonly owner: content.Owner
    // `read` once every line `scope` reads is held; the scope is asked again after each fetch.
    readonly over: <A>(scope: () => SkeletonScope, read: () => A) => Promise<A>
    // Every line `scope` reads asked for as `over` asks; settles once what the device keeps of them is held, the rest
    // coming from the box behind it, each answer said to have come (`Effects.came`). A fetch that fails is asked again
    // after a wait that doubles, as a pull is.
    readonly asked: (scope: () => SkeletonScope) => Promise<void>
    // Whether a pull of the skeleton has ended whole since the lines were last started over: until then the skeleton
    // may not name every conversation.
    readonly whole: () => boolean
    // The content of `nodes` held, asked behind the page's own lines; rejects as a fetch does.
    readonly fetched: (nodes: readonly SkeletonNode[]) => Promise<void>
    readonly holds: (id: string) => boolean
    // Whether a page is shown: a prefetch waits while none is, and a page hidden may be closed, so the log is compacted.
    readonly shown: (on: boolean) => Promise<void>
    // How many lines `scope` reads that the skeleton names and the device does not hold.
    readonly lacking: (scope: SkeletonScope) => number
    // Which blocks the device may keep, decided against every frame on it (`rendered.Admit`).
    readonly admit: rendered.Admit
    // A move of what this tab wrote, its `delta` the device's record of those own lines, kept under the device's lock:
    // its moves heard.
    readonly ownStepped: (step: { readonly delta: Uint8Array; readonly moved: string; readonly free: () => void }) => Promise<void>
    // A record of this tab's own lines (`core.Lines.writing`, `let_go`) kept on the device, then held; throws, nothing
    // held, where the row was not kept. The caller holds the device's lock.
    readonly ownTaken: (record: Uint8Array) => Promise<void>
    // The device's row read again into the core and settled, in this tab's lane, after another tab of the device
    // kept a line in it: whether it brought anything this tab did not hold.
    readonly ownHeard: () => Promise<boolean>
    // The row read into the core alone, its records then its acts, by a caller that holds the device's lock (a seal),
    // outside this tab's lane: it waits for nothing the lane runs (a pull over a slow network), and settles nothing.
    readonly ownNow: () => Promise<void>
  }

  const NAME = "lines"
  // Over HTTP/1.1 a page holds three of its six connections open for streams (its chain's, the stores', a
  // conversation's) and a pull piece may hold one more, so one content answer is out at a time and a connection stays
  // free for every other request.
  export const AT_ONCE: http.AtOnce = { h1: 1, multiplexed: 4 }
  const KEPT = copies.kept(NAME)
  // A scope's fetch that failed is asked again after a wait that doubles from two seconds to a minute.
  const AGAIN_MS = { first: 2_000, most: 60_000 }

  const HOLDS = "BoxAlone"

  // The lines' log read from the device before the core that takes it has loaded.
  export const ahead = (): void => replicalog.prepare(NAME, DEVICE, HOLDS)

  export const of = (held: Lines, fx: Effects, blocks: rendered.Device, form: (bytes: Uint8Array) => replicalog.Form, rules: ownlines.Rules, fetches: Fetches): T => {
    const moved = (said: string): void => fx.moved(movedOf(said))

    const came = (touched: readonly string[]): void => fx.came(touched, wholeOf(held, touched))
    const fetcher = content.fetcher<SkeletonNode>(fetches, CONTENT, {
      ask: hashes => storereads.content("lines", hashes),
      asked: bytes => fx.bars("lines", { type: "Asked", bytes }),
      came: bytes => fx.bars("lines", { type: "Came", bytes }),
      lost: bytes => fx.bars("lines", { type: "Lost", bytes }),
      atOnce: () => http.atOnce(AT_ONCE),
      lacking: names => lackingOf(held, names),
      held: rows => {
        const touched = holdAdmitted(held, rows)
        if (touched.length > 0) came(touched)
        return Promise.resolve()
      },
      // A husk stands where a print would: words that came, no move of the skeleton.
      // Kept without waiting for the store's turn: a purge holds it while it fetches what it husks.
      husked: async husks => {
        const step = held.take_husks(JSON.stringify(husks))
        const [delta, said] = [step.delta, movedOf(step.moved)]
        step.free()
        if (said === "All") fx.moved(said)
        else if (said.length > 0) came(said)
        await engine.keep(delta)
      },
    }, writtenAt)
    const fetching = fetcher.fetch

    // The origin's quota, read once; the core plans the content the device keeps within its budget.
    const quota = once.of(async (): Promise<number | undefined> => {
      const s = typeof navigator === "undefined" ? undefined : navigator.storage
      return s === undefined || typeof s.estimate !== "function" ? undefined : (await s.estimate().catch(() => undefined))?.quota
    }).get

    // What the device keeps of the lines' content within the budget, and what of it a prefetch fetches.
    const planned = async (): Promise<ReturnType<typeof planOf>> => planOf(held, await quota())

    // The heads last prefetched, so each landing is prefetched once, and again after a prefetch that failed.
    let ahead: string | null = null
    // The first reading's end: every prefetch waits for it, so the first draw reads first.
    let ended = (): void => {}
    const firstRead = new Promise<void>(done => (ended = done))
    // Whether the rows' lines are still owed to this copy of the lines: once per copy, so a later landing's prefetch
    // does not race a page's own fetch of a new line.
    let titlesOwed = true
    // What the device lacks of every conversation's row (once), then of the plan, fetched behind every reading's fetch,
    // one answer at a time: a list drawn next reads its rows from the device, and the plan is the bulk.
    const prefetch = serial.of(async (): Promise<void> => {
      await firstRead
      if (!idb.available()) return
      const titles = titlesOwed ? lackingIn(held, TITLES_SCOPE) : []
      await fetching("Ahead", titles)
        .then(() => {
          titlesOwed = false
          // Kept on the device alone: a list waiting on these rows reads them from there.
          const touched = [...new Set(titles.flatMap(n => (n.header.node === "line" ? [n.header.conversation] : [])))]
          if (touched.length > 0) came(touched)
        })
        .then(async () => fetching("Ahead", (await planned()).ahead))
        .catch(() => {
          ahead = null
        })
    })
    const prefetched = (heads: string): void => {
      if (ahead === heads) return
      ahead = heads
      void prefetch()
    }

    // A purge that could not forget is said, once per change, and its keys stay owed until it can.
    let owed: string | null = null
    const owing = (failed: string | null): void => {
      if (failed === owed) return
      owed = failed
      fx.told(
        `purge/${KEPT}`,
        excluded.told(excluded.NONE, [], failed === null ? [] : [{ type: "Word", chain: KEPT, why: `the blocks some erased words were rendered to are still on this device (${failed}); it tries again at the next sync` }]),
      )
    }
    // Every dead key let go: its lines' content fetched, so each line it leaves erased is husked; the compaction then
    // leaves no frame holding the key and deletes the husked lines' prints and every block recorded under it.
    // In the store's turn, which `turn` writes in: one purge at a time.
    const purge = async (turn: replicasync.Turn): Promise<void> => {
      const names = owedOf(held, [])
      if (names.length === 0 && !held.husking()) return owing(null)
      try {
        await fetching("First", lackingIn(held, { type: "Naming", keys: [...names] }))
      } catch (e: unknown) {
        return owing(lo.reason(e))
      }
      // ⚠️ Kept as a frame first: a tab that compacts without it would write the keys back.
      await turn.stepped(held.forget(JSON.stringify(owedOf(held, []))))
      await turn.compact()
      owing(null)
    }
    const purgeInTurn = (): Promise<void> => engine.exclusive(() => purge(engine.turn))
    // A purge reads the erasures in the prints, so it runs again as more come.
    let purgedAt = -1
    const purgeSoon = (): void => {
      const v = held.version()
      if (v === purgedAt) return
      purgedAt = v
      // On a later task, so the reading's answer goes out first.
      setTimeout(() => void purgeInTurn(), 0)
    }

    type Taken = { hash: string; literal: string; line: boolean }
    const TakenOf = d.obj<Taken>({ hash: d.str, literal: d.str, line: d.bool })
    const Took = d.json(d.obj<{ moved: unknown; unread: string[]; fresh: number }>({ moved: d.unknown, unread: d.arr(d.str), fresh: d.num }))
    const Releasable = d.json(d.obj<{ free: string[]; refused: string[] }>({ free: d.arr(d.str), refused: d.arr(d.str) }))
    // What a reading of the row moved, to publish once: the conversations its records and its acts moved, and whether
    // it brought a record this tab did not hold, or an answer above the one it held.
    type Reading = { readonly moved: readonly string[]; readonly fresh: boolean }
    const NONE: Reading = { moved: [], fresh: false }
    // This tab's core as the row sees it: the records taken, then the acts, in one turn.
    const core: ownlines.Core<Reading> = {
      take: (records, acted) => {
        const moved: string[] = []
        let fresh = false
        if (records.length > 0) {
          const said = Took(held.take_own(JSON.stringify(records)))
          if (said.type === "Error") throw new CoreError(`own lines taken: unexpected shape (${said.e})`)
          moved.push(JSON.stringify(said.v.moved))
          fresh = said.v.fresh > 0
          const unread = said.v.unread
          if (unread.length > 0) fx.told(`own/${KEPT}`, copies.unread(NAME, `${unread.length} of this tab's own lines do not read (${unread[0]}); they stay on the device untouched`))
        }
        // The refusals the person acted on, on any tab of the device, whose words a reading no longer offers.
        if (acted.size > 0) moved.push(held.acted(JSON.stringify([...acted])))
        return { moved, fresh }
      },
      releasable: told => {
        const released = Releasable(held.releasable(JSON.stringify([...told])))
        if (released.type === "Error") throw new CoreError(`own lines to let go: unexpected shape (${released.e})`)
        return { free: new Set(released.v.free), refused: released.v.refused }
      },
    }
    // What is said of the acts' row and of a cleanup, each once per change, like a purge's failure.
    const saying = (reader: string, left: (why: string) => excluded.Told) => {
      let said: string | null = null
      return (why: string | null): void => {
        if (why === said) return
        said = why
        fx.told(reader, why === null ? excluded.NOTHING : left(why))
      }
    }
    const actsUnread = saying("own/acted", why => copies.unread(NAME, `the refusals acted on, kept on this device, do not read (${why}); they are shown again until it does`))
    const cleanupFailed = saying("own/settle", why =>
      excluded.told(excluded.NONE, [], [{ type: "Word", chain: KEPT, why: `this device could not let go of the own lines it no longer needs (${why}); it tries again at the next sync` }]),
    )
    // A reading's moves heard together, none where it changed nothing.
    const heard = (taken: Reading): Reading => {
      const all = taken.moved.map(movedOf)
      if (taken.fresh || all.some(m => m === "All" || m.length > 0)) fx.moved(all.some(m => m === "All") ? "All" : [...new Set(all.flatMap(m => (m === "All" ? [] : m)))])
      return taken
    }
    // What a reading brought; a row that does not read said, the records' and the acts' each.
    const published = (reading: lo.Settled<ownlines.Reading<Reading>>): Reading => {
      if (reading.type === "Error") {
        fx.told(`own/${KEPT}`, copies.unread(NAME, `this tab's own lines do not read (${reading.e}); they stay on the device untouched`))
        return NONE
      }
      actsUnread(reading.v.acts)
      return heard(reading.v.taken)
    }
    // The device's row of own lines read into the core and settled, whole under the device's lock: on every load,
    // whatever form the log was of, so no unsent line is dropped with it; on a landing, which may bring a taken line's
    // keys; and on another tab's wake. Its reading is published whatever the cleanup did, and a cleanup that failed is
    // said, and done at the next settle. Whether it brought anything new.
    const ownRead = async (): Promise<boolean> => {
      if (!idb.available()) return false
      const keepTaken = async (): Promise<void> => {
        const taken = d.json(d.arr(TakenOf))(held.own_taken())
        if (taken.type === "Val") await content.keepOwn(CONTENT, taken.v.filter(t => t.line))
      }
      const settled = await ownlines.settle(rules, core, keepTaken)
      cleanupFailed(settled.cleanup)
      return published(settled.reading).fresh
    }
    const ownNow = async (): Promise<void> => {
      if (!idb.available()) return
      published(await ownlines.read(core))
    }
    const recordsOf = (delta: Uint8Array): readonly ownlines.Kept[] => {
      const records = ownlines.ofDelta(delta)
      if (records.type === "Error") throw new Error(`a record of this tab's own lines: ${records.e}`)
      return records.v
    }
    const ownTaken = async (record: Uint8Array): Promise<void> => {
      const records = recordsOf(record)
      const kept = await ownlines.keep(rules, records)
      if (kept.type === "Error") throw new Error(kept.e)
      heard(core.take(records, new Set()))
    }
    // A move of the own lines kept on the device before it is heard: a write the device could not keep is said, since a
    // reload would forget it.
    const ownStepped = (step: { readonly delta: Uint8Array; readonly moved: string; readonly free: () => void }): Promise<void> =>
      ownlines.device(ownlines.LOCK, async () => {
        const [delta, said] = [step.delta, step.moved]
        step.free()
        const records = recordsOf(delta)
        if (idb.available() && records.length > 0) {
          const kept = await ownlines.keep(rules, records)
          if (kept.type === "Error") fx.told(`own/${KEPT}`, copies.unread(NAME, `this tab's own lines were not kept on this device (${kept.e}); a reload forgets them`))
        }
        moved(said)
      })

    // After the last landing: the content outside the plan let go, and the plan prefetched once a page reads the lines.
    const landedNow = async (): Promise<void> => {
      const gone = await fx.sweep()
      if (gone.type === "Error") fx.told(`row/${KEPT}`, copies.unread(NAME, gone.e))
      if (held.wanted()) prefetched(held.heads())
    }

    // The purge runs before each piece lands, so no reading reads a row whose keys are owed; after the last, the
    // clean-up, the purge and the read of the own lines run in the same turn.
    const engine = replicasync.of(
      {
        name: NAME,
        held,
        ask: storereads.skeletonText,
        form,
        // The log holds nothing a pull could not give again: this tab's own lines are the device's row of them.
        holds: HOLDS,
        own: {
          settle: purge,
          // In the pull's turn: a failure cuts the pull, which is asked again after a wait.
          landed: async turn => {
            await landedNow()
            await purge(turn)
            await ownRead()
          },
          restored: async () => void (await ownRead()),
          // A reading that says whether a pull has ended whole reads differently once one has.
          firstWhole: () => fx.moved("All"),
          replaced: () => void (titlesOwed = true),
          husked: () => husksOf(held),
          swept: s => blocks.swept(s),
        },
        now: time.now,
        device: DEVICE,
      },
      { ...copies.words(NAME, fx.told), bars: e => fx.bars(NAME, e), moved, replaced: fx.replaced },
    )

    // The scopes `asked` is fetching behind its answer, each once at a time; one whose fetch failed is asked again
    // after `wait`, which doubles to a minute.
    const asking = new Set<string>()
    const behind = (scope: () => SkeletonScope, wait: number): void => {
      const key = JSON.stringify(scope())
      if (asking.has(key)) return
      asking.add(key)
      void over(scope, () => undefined).then(
        () => asking.delete(key),
        () => {
          asking.delete(key)
          setTimeout(() => behind(scope, Math.min(wait * 2, AGAIN_MS.most)), wait)
        },
      )
    }
    // A conversation's lines, or the stream's, go first; the rows and a search's whole store behind them.
    const laneOf = (scope: SkeletonScope): content.Lane => (scope.type === "Whole" || scope.type === "Titles" ? "Behind" : "First")

    const over = async <A>(scope: () => SkeletonScope, read: () => A): Promise<A> => {
      const lane = laneOf(scope())
      try {
        return await content.until(
          fetcher,
          () => {
            const need = lackingIn(held, scope())
            phases.mark(`lines ${lane} scoped`)
            return [[lane, need]]
          },
          () => {
            const answer = read()
            purgeSoon()
            return answer
          },
        )
      } finally {
        ended()
      }
    }

    const owner: content.Owner = {
      heard: () => held.heard(),
      names: async () => new Set((await planned()).keep),
      held: () => heldOf(held),
      letGo: drop => Promise.resolve(void held.hold("[]", JSON.stringify(drop))),
    }

    return {
      engine,
      owner,
      over,
      asked: scope => {
        // Begun before `over` asks for the same names, so this is the call that reads them from the device.
        const device = fetcher.local(laneOf(scope()), lackingIn(held, scope()))
        behind(scope, AGAIN_MS.first)
        return device
      },
      whole: engine.everWhole,
      fetched: nodes => fetching("Behind", nodes),
      holds: id => held.holds(id),
      shown: on => {
        fetcher.shown(on)
        return engine.shown(on)
      },
      lacking: scope => lacksIn(held, scope).lines,
      admit: {
        copies: async (cs, s) => ((await engine.behind(s)) ? "Behind" : copiesOf(held, cs)),
        kept: rows => keptOf(held, rows),
        behind: engine.caughtUp,
      },
      ownStepped,
      ownTaken,
      ownHeard: () => engine.exclusive(ownRead),
      ownNow,
    }
  }
}
export default linesync
