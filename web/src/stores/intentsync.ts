// The intents' effectful shell, in the in-memory tier beside the replicas: an ask goes into the set, then to the
// box or the tab's replica, its answer is folded in, and the next reading of the replicas retracts what it holds.

import asks from "./asks"
import intents from "./intents"
import storesync from "./storesync"
import { appendAct } from "./sync"
import time from "../app/time"
import http from "../wire/http"
import { cardKey } from "../wire/api"
import sources from "../algebra/source"
import beacon from "../app/beacon"
import lo from "../algebra/lo"
import type { ConversationPayload } from "../wire/generated/wire"

export namespace intentsync {
  export type T = intents.T<asks.Ask>
  export type Outcome = { readonly type: "Already" } | { readonly type: "Answered"; readonly answer: intents.Answer; readonly held: boolean }

  const source = sources.create<T, intents.Event<asks.Ask>>(intents.EMPTY, intents.step)

  export const held = (): T => source.state()

  export const watch = (listener: () => void): (() => void) => source.subscribe(() => listener())

  const TAKEN: intents.Answer = { type: "Taken" }
  // A reading that refused is told to the box, never dropped; the ask it would have retracted stays in view.
  const told = (e: unknown): void => beacon.tell("rejection", e)

  // An answer the box decided is a refusal in its own words; one it may not have decided may have reached it or not.
  const answerOf = (a: asks.Ask, tapped: boolean) => (e: unknown): intents.Answer =>
    a.type === "Seal" || a.type === "Topic" || a.type === "Rename" || asks.boxed(a) || tapped || !http.unanswered(e)
      ? { type: "Refused", e: lo.reason(e) }
      : { type: "Lost", e: lo.reason(e) }

  const retract = (holds: (a: asks.Ask) => boolean): void => {
    const t = source.state()
    for (const [key, v] of t.asked) if (intents.isIn(t, key) && holds(v.act)) source.dispatch({ type: "Subsumed", key })
  }

  export const settle = async (): Promise<void> => {
    const ids = [...new Set(intents.pending(source.state()).map(asks.conversation).filter((c): c is string => c !== null))]
    if (ids.length === 0) return
    // A conversation not yet held is absent from the store, never a caught refusal.
    const read = new Map(
      await Promise.all(ids.map(id => storesync.conversation(id, {}, null).then((one): readonly [string, ConversationPayload | null] => [id, one.type === "Held" ? one.payload : null]))),
    )
    retract(asks.holds(id => read.get(id) ?? null))
  }

  // A typed value is sealed to the key the box keeps for the card, which it gives to a device that may tap it.
  const valued = async ({ conversation, index }: asks.Proposal, secret: string | undefined): Promise<asks.Value | undefined> =>
    secret === undefined ? undefined : { text: secret, to: (await cardKey(conversation, index)).key }

  // A fix goes on to the place it continues on, which the box serves only once it has performed the fix: the card's own
  // reading moves when it has. A box that does not answer in time is followed anyway.
  const FIX_WAIT_MS = 30_000
  const FIX_POLL_MS = 500
  const performed = async (a: Extract<asks.Ask, { readonly type: "Answer" }>): Promise<void> => {
    const until = Date.now() + FIX_WAIT_MS
    while (Date.now() < until) {
      await storesync.asked().catch(told)
      const one = await storesync.conversation(a.at.conversation, {}, null)
      if (one.type === "Held" && asks.holds(() => one.payload)(a)) return
      await new Promise(done => setTimeout(done, FIX_POLL_MS))
    }
  }

  // An ask sealed into the asks store ends with the answer the store holds once the box has performed it. A box that does
  // not answer in time may still perform it, so the draw says so and the person may ask again.
  const UNANSWERED = "The box has not answered yet; it may still do this."
  const answeredBy = async (a: asks.Boxed): Promise<intents.Answer | undefined> => {
    const name = await storesync.ask(a, time.moment())
    const until = Date.now() + FIX_WAIT_MS
    while (Date.now() < until) {
      await storesync.asked().catch(told)
      const standing = await storesync.standing(name)
      switch (standing.type) {
        case "Done":
        case "Found":
          return undefined
        case "Declined":
          return { type: "Refused", e: standing.reason }
        case "Conflict":
          return { type: "Refused", e: "The box answered this two ways; the owner reads both." }
        case "Waiting":
          await new Promise(done => setTimeout(done, FIX_POLL_MS))
      }
    }
    return { type: "Lost", e: UNANSWERED }
  }

  // One ask: nothing if it is already asked; otherwise sent, answered (told to `heard`), and read back. A seal, a topic, a
  // rename or a tap object is held once the tab's replica has it, and a forgotten fact, a retracted summary or a cancelled watch by the box's
  // answer, which the asks store holds.
  export const ask = async (a: asks.Ask, secret?: string, heard: (answer: intents.Answer) => void = () => {}): Promise<Outcome> => {
    const key = intents.key(a)
    if (!intents.wants(source.state(), key)) return { type: "Already" }
    source.dispatch({ type: "Asked", key, act: a })
    const asked = source.state().asked.get(key)?.asks ?? 0
    const sealed = a.type === "Answer"
    const delivered = (a: Exclude<asks.Ask, asks.Boxed>): Promise<unknown> => {
      switch (a.type) {
        case "Seal":
          return appendAct(a.event)
        case "Topic":
          return storesync.write(a.write, a.at)
        case "Rename":
          return storesync.seal({ type: "Rename", conversation: a.conversation, title: a.title }, time.moment())
        case "Answer":
          return valued(a.at, secret)
            .then(value => storesync.tap(a.at.proposal, asks.taking(a.answer, value), time.moment()))
            .then(() => (a.answer.type === "Fix" ? performed(a) : undefined))
        case "Erase":
          return asks.send(a)
      }
    }
    const answer = await (asks.boxed(a) ? answeredBy(a).then(said => said ?? TAKEN, answerOf(a, sealed)) : delivered(a).then(() => TAKEN, answerOf(a, sealed)))
    source.dispatch({ type: "Answered", key, asks: asked, answer })
    heard(answer)
    if (answer.type === "Taken" && (a.type === "Seal" || a.type === "Topic" || a.type === "Rename" || asks.boxed(a) || sealed)) source.dispatch({ type: "Subsumed", key })
    else if (answer.type === "Taken") {
      // A pull asked after the box's answer holds what it wrote, whatever the record's words became on the way in; a pull
      // that did not reach the box leaves the ask in view, and the next sync retracts it.
      if (await storesync.asked().then(() => true, () => false)) await settle().then(() => retract(x => intents.key(x) === key), told)
    } else if (answer.type === "Lost") await storesync.sync().then(settle).catch(told)
    return { type: "Answered", answer, held: !intents.isIn(source.state(), key) }
  }

  // An ask for a caller that says a failure itself: rejects with the box's words, or the network's.
  export const asked = (a: asks.Ask): Promise<void> =>
    ask(a).then(o => {
      if (o.type === "Answered" && o.answer.type !== "Taken") throw new Error(o.answer.e)
    })

  // The same, settled by the box's answer, while the read-back runs behind it: what a field closes on, since a pull of
  // every store is minutes on a device taking its lines again. The ask stays in the set until a reading holds it.
  export const answered = (a: asks.Ask): Promise<void> =>
    new Promise((taken, refused) => {
      const heard = (answer: intents.Answer): void => (answer.type === "Taken" ? taken() : refused(new Error(answer.e)))
      ask(a, undefined, heard).then(o => (o.type === "Already" ? taken() : undefined), refused)
    })

  // Every move of the replicas may hold an open ask.
  export const listen = (): (() => void) => storesync.watch(() => void settle().catch(told))
}
export default intentsync
