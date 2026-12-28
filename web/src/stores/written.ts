// What this tab wrote, handed over by one engine for every store it writes: each change signed by the key only the page
// mints, posted in pieces the box takes whole, each answer kept, and each refusal for good said once in the box's words.

import type { Core, Written } from "./core"
import replicasync, { type Stepped } from "../prodrome/replicasync"
import { signedObject } from "./core"
import signer from "./signer"
import type uploads from "./uploads"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import d from "../wire/decoder"
import http from "../wire/http"
import type { ReceiptPayload } from "../wire/generated/wire"
import type { Posted, ToTell } from "../wire/generated/core"
import answers from "../wire/generated/answers"

export namespace written {
  // A store this tab writes: each slot's key travels beside its writes, a chain's writes are signed only under the root
  // the box names, and a store whose writes hold the person's words keeps which refusals it told them of (`told`).
  export type Entry = {
    readonly noun: string
    readonly store: Written
    // `f` alone among the store's steps: a hand-over, a signing and a settling each read the store and write it in one turn.
    readonly exclusive: <R>(f: () => Promise<R>) => Promise<R>
    // Called only inside `exclusive`.
    readonly stepped: (step: Stepped) => Promise<void>
    readonly post: (literals: readonly string[], since: string, keys: Readonly<Record<string, readonly string[]>>) => Promise<ReceiptPayload>
    // What the box must hold before it may take a line naming the files `names`: each put, or the word that one is withheld. Only a store whose lines name files has one.
    readonly ready?: (names: readonly string[]) => Promise<uploads.Ready>
    // Whether its writes are signed; `Unknown` until the box has said, when nothing of it is posted.
    readonly signs: () => Signing
    // The decisions the device kept for it spelled into it, before each hand-over: whether to settle again, which the
    // pacer does. Only a store a person's decisions go to has one.
    readonly settle?: () => Promise<boolean>
    readonly told?: { readonly seen: (literals: readonly string[]) => Promise<void>; readonly told: () => Promise<ReadonlySet<string>> }
    // A store whose refused and waiting writes a page draws beside the item they changed: the tab says none of them in a notice.
    readonly drawn?: true
  }

  // Whether a hand-over posted every piece, or stopped at one the box did not take for now.
  type Ended = "Whole" | "Stopped"

  type Signing = "Signs" | "Unsigned" | "Unknown"

  // A store of objects: the changes events make, unkept, and the frame writing literals as the tab's own.
  export type Appends = { readonly append: (events: string) => string; readonly writing: (literals: string) => Uint8Array }

  export type T<N extends string> = {
    // The signatures of every unsigned change of `name` the core holds, as moves the caller keeps in its own write.
    readonly signatures: (name: N) => Promise<Signed<Stepped>>
    // `made` signed and kept in one frame with its signatures, so no reading holds it unsigned; throws, nothing held,
    // where the frame was not kept. What a failed signature left, the hand-over signs, or says it cannot. `named` hears
    // its names before the frame is kept, and nothing is held where it answers no.
    readonly own: (name: N, made: Made, named: Named, kept: (frame: Uint8Array) => Promise<void>) => Promise<void>
    // The objects `name` holds that the box has not taken, by name.
    readonly held: (name: N) => readonly string[]
    // What `name` holds unsent, signed and posted; an answer kept, a refusal said.
    readonly handOver: (name: N) => Promise<void>
    // Called at every move of `name`, whoever made it: once the hand-overs under way end, what it holds unsent is handed
    // over where a writing of it was not in the last one, or where the box's side moved since, for a line refused for now.
    readonly heard: (name: N) => void
    // A move of `name` the caller made, kept; each newly refused write said once, in the box's words.
    readonly settled: (name: N, step: () => Stepped | undefined) => Promise<void>
    // Each refusal of `name` the person was not told of yet, said with their words: what a load found.
    readonly said: (name: N) => Promise<void>
  }

  // A signature that failed stops the signing: those `made` before are kept, and the hand-over signs the rest.
  export type Signed<A> = { readonly type: "Signed"; readonly made: readonly A[] } | { readonly type: "Partly"; readonly made: readonly A[]; readonly why: string }

  // Objects a store made and does not hold: the name of each event's object, a twin's too; those it holds no twin of,
  // each to be signed; and the frame that keeps them with their signatures.
  export type Made = { readonly names: readonly string[]; readonly unsigned: readonly string[]; readonly writing: (signatures: readonly string[]) => Uint8Array }
  // Whether the names were kept beside the decision they are of.
  export type Named = (names: readonly string[]) => Promise<boolean>

  // In posts the box takes whole, each change beside its signatures, and each line beside its slots' keys, which
  // travel beside the objects and never in one. `turn` is the writing posted (`Writes`), and `uploads` are the files a line names, which the box holds before it takes it.
  export const Unsent = d.arr(d.arr(answers.Posted))
  // The writes of a post as its answer names them: `[[name, turn]]`.
  const postOf = (posting: readonly Posted[]): string => JSON.stringify(posting.map(o => [o.hash, o.turn]))
  const READY: uploads.Ready = { type: "Ready" }
  // `events` made into objects of `store`, which holds none of them until their frame is kept.
  export const appended = (store: Appends, events: readonly string[]): Made => {
    const { names, made } = d.orThrow("changes", store.append(JSON.stringify(events)), answers.Written)
    return { names, unsigned: made.map(c => c.hash), writing: signatures => store.writing(JSON.stringify([...made.map(c => c.literal), ...signatures])) }
  }
  // The worker has no window: its own timers.
  const TIMERS: clock.Timers = { now: () => Date.now(), set: (k, ms) => Number(setTimeout(k, ms)), clear: h => clearTimeout(h) }

  // `sending` hears what a store is about to hand over, before the box can hold any of it: a reading that names one is the
  // person's own.
  export const of = <N extends string>(core: Core, entry: (name: N) => Entry, say: (why: string) => void, sending: (names: readonly string[]) => void, timers: clock.Timers = TIMERS): T<N> => {
    const wakes = new Map<N, (n: clock.Next, k: () => void) => void>()
    const ends = new Map<N, Ended>()
    const retried = (name: N, ended: Ended = ends.get(name) ?? "Whole"): void => {
      ends.set(name, ended)
      const wake = wakes.get(name) ?? clock.pacer(timers)
      wakes.set(name, wake)
      const on = entry(name).store.due(http.ahead() ?? undefined, timers.now())
      const next = ended === "Stopped" ? clock.at(timers.now(), false) : on === undefined ? clock.never : clock.at(on)
      wake(next, () => void handOver(name).catch(() => {}))
    }

    const telling = new core.Telling()
    const told = async (e: Entry, made: ToTell): Promise<void> => {
      for (const sentence of made.said) say(sentence)
      if (made.seen.length > 0) await e.told?.seen(made.seen)
    }

    const settled = async (e: Entry, step: () => Stepped | undefined): Promise<void> => {
      const before = e.store.refusals()
      const made = step()
      if (made === undefined) return
      await e.stepped(made)
      if (e.drawn !== undefined) return
      const device = e.told === undefined ? undefined : JSON.stringify([...(await e.told.told())])
      await told(e, d.orThrow("told", telling.settled(e.noun, before, e.store.refusals(), e.store.waiting(), device), answers.ToTell))
    }

    const said = async (name: N): Promise<void> => {
      const e = entry(name)
      if (e.told === undefined) return
      const device = JSON.stringify([...(await e.told.told())])
      await told(e, d.orThrow("told", telling.loaded(e.noun, e.store.refusals(), e.store.waiting(), device), answers.ToTell))
      retried(name)
    }

    // TOTAL: a throw at any step answers what was made before it, so a caller's keep always follows.
    const signing = async <A>(name: N, changes: () => readonly string[], made: (literal: string) => A): Promise<Signed<A>> => {
      const done: A[] = []
      if (entry(name).signs() !== "Signs") return { type: "Signed", made: done }
      try {
        const hashes = changes()
        const key = hashes.length === 0 ? null : await signer.existing()
        if (key !== null) for (const hash of hashes) done.push(made(signedObject(core, hash, key.public, await signer.sign(key, hash)).literal))
        return { type: "Signed", made: done }
      } catch (x: unknown) {
        return { type: "Partly", made: done, why: lo.reason(x) }
      }
    }
    const signatures = (name: N): Promise<Signed<Stepped>> => {
      const e = entry(name)
      return signing(name, () => d.orThrow("unsigned", e.store.unsigned(), d.arr(d.str)), literal => e.store.signed(literal))
    }
    const signIn = async (name: N): Promise<void> => {
      const signed = await signatures(name)
      for (const step of signed.made) await entry(name).stepped(step)
      if (signed.type === "Partly") throw new Error(signed.why)
    }
    const own = async (name: N, made: Made, named: Named, kept: (frame: Uint8Array) => Promise<void>): Promise<void> => {
      const signed = made.unsigned.length === 0 ? [] : (await signing(name, () => made.unsigned, literal => literal)).made
      if ((await named(made.names)) && made.unsigned.length > 0) await kept(made.writing(signed))
    }

    // NO TURN IS HELD ACROSS A REQUEST: each post goes outside every turn and each answer settles in a turn of its own.
    const lanes = new Map<N, Promise<void>>()
    const inLane = (name: N, turn: () => Promise<void>): Promise<void> => {
      const next = (lanes.get(name) ?? Promise.resolve()).then(turn)
      lanes.set(name, next.catch(() => {}))
      return next
    }
    const handed = (name: N): Promise<void> =>
      settledThenPosted(name).then(
        ended => retried(name, ended),
        (x: unknown) => {
          retried(name, "Whole")
          throw x
        },
      )
    const handOver = (name: N): Promise<void> => inLane(name, () => handed(name))
    const unsent = (name: N): readonly Posted[] => d.orThrow("unsent", entry(name).store.unsent(), Unsent).flat()
    const held = (name: N): readonly string[] => unsent(name).map(o => o.hash)
    // What each store's last hand-over offered, and the box's side it was offered over: the same writings over the same
    // side would be answered the same.
    const offers = new Map<N, { readonly writings: ReadonlySet<string>; readonly side: string }>()
    const news = (name: N): boolean => {
      const last = offers.get(name)
      if (last === undefined) return false
      const now = unsent(name)
      return now.length > 0 && (last.side !== entry(name).store.since() || now.some(o => !last.writings.has(postOf([o]))))
    }
    const heard = (name: N): void => void inLane(name, async () => (news(name) ? handed(name) : undefined)).catch(() => {})
    const settledThenPosted = async (name: N): Promise<Ended> => {
      const again = (await entry(name).settle?.()) ?? false
      const ended = await posted(name)
      return again ? "Stopped" : ended
    }
    const posted = async (name: N): Promise<Ended> => {
      const e = entry(name)
      sending(replicasync.held(e.store).flatMap(h => h.standing.type === "Refused" ? [] : [h.name]))
      if (e.signs() === "Unknown") return "Whole"
      const postings = await e.exclusive(async () => {
        await signIn(name)
        return d.orThrow("unsent", e.store.unsent(), Unsent)
      })
      offers.set(name, { writings: new Set(postings.flat().map(o => postOf([o]))), side: e.store.since() })
      for (const posting of postings) {
        try {
          const ready = (await e.ready?.(posting.flatMap(o => o.uploads))) ?? READY
          if (ready.type === "Withheld") {
            const why = `a file this line names is withheld: ${ready.why}`
            await e.exclusive(() => settled(e, () => e.store.refuse(postOf(posting), why)))
            continue
          }
          const keys = Object.fromEntries(posting.filter(o => o.keys.length > 0).map(o => [o.hash, o.keys]))
          const receipt = await e.post(
            posting.map(o => o.literal),
            e.store.since(),
            keys,
          )
          await e.exclusive(() => settled(e, () => e.store.answered(JSON.stringify(receipt), postOf(posting))))
        } catch (x: unknown) {
          const why = lo.reason(x)
          const then = d.orThrow("failed", telling.failed(e.noun, x instanceof http.ApiError ? x.status : undefined, why), answers.PostFailed)
          switch (then.type) {
            case "Stop":
              for (const sentence of then.said) say(sentence)
              return "Stopped"
            case "Refuse":
              await e.exclusive(() => settled(e, () => e.store.refuse(postOf(posting), why)))
              break
          }
        }
      }
      return "Whole"
    }

    return { signatures, own, held, handOver, heard, settled: (name, step) => entry(name).exclusive(() => settled(entry(name), step)), said }
  }
}
export default written
