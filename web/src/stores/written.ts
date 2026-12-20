// What this tab wrote, handed over by one engine for every store it writes: each change signed by the key only the page
// mints, posted in pieces the box takes whole, each answer kept, and each refusal for good said once in the box's words.

import type { Core, Written } from "./core"
import type { Stepped } from "../prodrome/replicasync"
import { CoreError, signedObject } from "./core"
import signer from "./signer"
import type uploads from "./uploads"
import clock from "../algebra/clock"
import lo from "../algebra/lo"
import d from "../wire/decoder"
import http from "../wire/http"
import type { ReceiptPayload } from "../wire/generated/wire"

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
    // The decisions the device kept for it spelled into it, before each hand-over: how many could not be made, which the
    // pacer tries again. Only a store a person's decisions go to has one.
    readonly settle?: () => Promise<number>
    readonly told?: { readonly seen: (literals: readonly string[]) => Promise<void>; readonly told: () => Promise<ReadonlySet<string>> }
    // A store whose refused and waiting writes a page draws beside the item they changed: the tab says none of them in a notice.
    readonly drawn?: true
  }

  // Whether a hand-over posted every piece, or stopped at one the box did not take for now.
  type Ended = "Whole" | "Stopped"

  export type Signing = "Signs" | "Unsigned" | "Unknown"

  // A store of objects: the changes events make, unkept, and the frame writing literals as the tab's own.
  export type Appends = { readonly append: (events: string) => string; readonly writing: (literals: string) => Uint8Array }

  export type T<N extends string> = {
    // The signatures of every unsigned change of `name` the core holds, as moves the caller keeps in its own write.
    readonly signatures: (name: N) => Promise<Signed<Stepped>>
    // `events` written into `name` as this tab's own and kept in one frame with their signatures, so no reading holds
    // them unsigned; throws, nothing held, where the frame was not kept.
    readonly own: (name: N, store: Appends, events: readonly string[], kept: (frame: Uint8Array) => Promise<void>) => Promise<Signed<string> & { readonly changes: readonly string[] }>
    // The objects `name` holds that the box has not taken, by name.
    readonly held: (name: N) => readonly string[]
    // What `name` holds unsent, signed and posted; an answer kept, a refusal said.
    readonly handOver: (name: N) => Promise<void>
    // A move of `name` the caller made, kept; each newly refused write said once, in the box's words.
    readonly settled: (name: N, step: () => Stepped | undefined) => Promise<void>
    // Each refusal of `name` the person was not told of yet, said with their words: what a load found.
    readonly said: (name: N) => Promise<void>
  }

  // A signature that failed stops the signing: those `made` before are kept, and the hand-over signs the rest.
  export type Signed<A> = { readonly type: "Signed"; readonly made: readonly A[] } | { readonly type: "Partly"; readonly made: readonly A[]; readonly why: string }

  // In posts the box takes whole, each change beside its signatures, and each line beside its slots' keys, which
  // travel beside the objects and never in one. `uploads` are the files a line names, which the box holds before it takes it.
  type Posted = { hash: string; literal: string; keys: readonly string[]; uploads: readonly string[] }
  const Unsent = d.json(d.arr(d.arr(d.obj<Posted>({ hash: d.str, literal: d.str, keys: d.arr(d.str), uploads: d.arr(d.str) }))))
  const READY: uploads.Ready = { type: "Ready" }
  const Names = d.json(d.arr(d.str))
  const Changes = d.json(d.arr(d.obj<{ hash: string; literal: string }>({ hash: d.str, literal: d.str })))
  const read = <A>(what: string, decoded: lo.Settled<A>): A => {
    if (decoded.type === "Val") return decoded.v
    throw new CoreError(`${what}: unexpected shape (${decoded.e})`)
  }
  // The core's `Telling` answers these.
  type Told = { readonly said: readonly string[]; readonly seen: readonly string[] }
  const Told = d.json(d.obj<Told>({ said: d.arr(d.str), seen: d.arr(d.str) }))
  type Failed = { readonly type: "Stop"; readonly said: readonly string[] } | { readonly type: "Refuse" }
  const Failed = d.json(d.sum<Failed, "type">("type", { Stop: { said: d.arr(d.str) }, Refuse: {} }))
  // The worker has no window: its own timers.
  const TIMERS: clock.Timers = { now: () => Date.now(), set: (k, ms) => Number(setTimeout(k, ms)), clear: h => clearTimeout(h) }

  export const of = <N extends string>(core: Core, entry: (name: N) => Entry, say: (why: string) => void, timers: clock.Timers = TIMERS): T<N> => {
    // One wake per store, armed again after each hand-over and load: its lines dated ahead are posted again when the box
    // may take them, and a hand-over that stopped is posted again at the pacer's growing pace (a second, doubling to a
    // minute), so what was written offline goes by itself once the box answers.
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
    // Said, and only then marked told on the device, so a record's words go only after. A store a person's decisions go to is
    // spoken for by the card and the shell's mark, so no toast says its refusals.
    const told = async (e: Entry, made: Told): Promise<void> => {
      if (e.settle === undefined) for (const sentence of made.said) say(sentence)
      if (made.seen.length > 0) await e.told?.seen(made.seen)
    }

    const settled = async (e: Entry, step: () => Stepped | undefined): Promise<void> => {
      const before = e.store.refusals()
      const made = step()
      if (made === undefined) return
      await e.stepped(made)
      if (e.drawn !== undefined) return
      const device = e.told === undefined ? undefined : JSON.stringify([...(await e.told.told())])
      await told(e, read("told", Told(telling.settled(e.noun, before, e.store.refusals(), e.store.waiting(), device))))
    }

    const said = async (name: N): Promise<void> => {
      const e = entry(name)
      if (e.told === undefined) return
      const device = JSON.stringify([...(await e.told.told())])
      await told(e, read("told", Told(telling.loaded(e.noun, e.store.refusals(), e.store.waiting(), device))))
      retried(name)
    }

    // Each signature of `changes` made into what the caller keeps: none where the store's writes are unsigned or the
    // device keeps no key. TOTAL: a throw at any step (reading what to sign, signing, making) answers what was made
    // before it, so a caller's keep always follows.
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
      return signing(name, () => read("unsigned", Names(e.store.unsigned())), literal => e.store.signed(literal))
    }
    // Every move made is kept, a signature that failed after them too; the failure is then thrown.
    const signIn = async (name: N): Promise<void> => {
      const signed = await signatures(name)
      for (const step of signed.made) await entry(name).stepped(step)
      if (signed.type === "Partly") throw new Error(signed.why)
    }
    const own = async (name: N, store: Appends, events: readonly string[], kept: (frame: Uint8Array) => Promise<void>): Promise<Signed<string> & { readonly changes: readonly string[] }> => {
      const changes = read("changes", Changes(store.append(JSON.stringify(events))))
      if (changes.length === 0) return { type: "Signed", made: [], changes: [] }
      const signed = await signing(name, () => changes.map(c => c.hash), literal => literal)
      await kept(store.writing(JSON.stringify([...changes.map(c => c.literal), ...signed.made])))
      return { ...signed, changes: changes.map(c => c.hash) }
    }

    // Each piece posted in turn, its receipt kept. What an answer that is no receipt leads to is the core's: one for later
    // stops the hand-over, said once per tab; a refusal of the post refuses its lines for good, said with their words as a
    // rule's refusal is, and the hand-over goes on to the next piece, so one post can never hold back the rest.
    //
    // NO TURN IS HELD ACROSS A REQUEST: what is unsent is signed and read in one of the store's turns, each post goes
    // outside every turn, and each answer is settled in a turn of its own, so an act, a reset or a compaction never waits
    // on the network. The hand-overs of one store run one after another on a lane of their own; a receipt for a write
    // a reset dropped meanwhile names nothing the store holds and is passed over.
    const lanes = new Map<N, Promise<void>>()
    const handOver = (name: N): Promise<void> => {
      const next = (lanes.get(name) ?? Promise.resolve()).then(() => settledThenPosted(name)).then(
        ended => retried(name, ended),
        (x: unknown) => {
          retried(name, "Whole")
          throw x
        },
      )
      lanes.set(name, next.catch(() => {}))
      return next
    }
    // What the device decided is spelled before what it wrote is posted; a decision that could not be made stops the hand-over
    // as a post the box did not take does, so the pacer tries both again.
    const settledThenPosted = async (name: N): Promise<Ended> => {
      const unmade = (await entry(name).settle?.()) ?? 0
      const ended = await posted(name)
      return unmade > 0 ? "Stopped" : ended
    }
    // Nothing is posted before the box has said whether the store's writes are signed: one posted unsigned under a root
    // it had not named yet would be refused.
    const posted = async (name: N): Promise<Ended> => {
      const e = entry(name)
      if (e.signs() === "Unknown") return "Whole"
      const postings = await e.exclusive(async () => {
        await signIn(name)
        return read("unsent", Unsent(e.store.unsent()))
      })
      for (const posting of postings) {
        try {
          const ready = (await e.ready?.(posting.flatMap(o => o.uploads))) ?? READY
          if (ready.type === "Withheld") {
            const why = `a file this line names is withheld: ${ready.why}`
            await e.exclusive(() => settled(e, () => e.store.refuse(JSON.stringify(posting.map(o => o.hash)), why)))
            continue
          }
          const keys = Object.fromEntries(posting.filter(o => o.keys.length > 0).map(o => [o.hash, o.keys]))
          const receipt = await e.post(
            posting.map(o => o.literal),
            e.store.since(),
            keys,
          )
          await e.exclusive(() => settled(e, () => e.store.answered(JSON.stringify(receipt))))
        } catch (x: unknown) {
          const why = lo.reason(x)
          const then = read("failed", Failed(telling.failed(e.noun, x instanceof http.ApiError ? x.status : undefined, why)))
          switch (then.type) {
            case "Stop":
              for (const sentence of then.said) say(sentence)
              return "Stopped"
            case "Refuse":
              await e.exclusive(() => settled(e, () => e.store.refuse(JSON.stringify(posting.map(o => o.hash)), why)))
              break
          }
        }
      }
      return "Whole"
    }

    return { signatures, own, held: name => read("unsent", Unsent(entry(name).store.unsent())).flat().map(o => o.hash), handOver, settled: (name, step) => entry(name).exclusive(() => settled(entry(name), step)), said }
  }
}
export default written
