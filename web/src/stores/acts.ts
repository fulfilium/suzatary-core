// Every write a page asks the tab to keep: sealed into the tab's replica of the store it goes to, which hands it to the
// box. What the box did with it is read from the replicas, never from here.

import type { Act, Answering, When } from "../wire/generated/pages"
import type { ProposalRow } from "../wire/generated/wire"
import type storeset from "./storeset"
import storesync from "./storesync"
import { appendAct, reviseAct, writeAct } from "./sync"
import { cardKey } from "../wire/api"
import { lifecycleEvent } from "./core"
import remote from "./remote"
import time from "../app/time"
import app from "../app/app"
import pushtoken from "../app/pushtoken"

const momentOf = (w: When): string => (w.type === "At" ? w.at : time.moment())

export namespace acts {
  // What the box performs, which it answers in the asks store; a push token is the shell's, no page's.
  export type Boxed =
    | Extract<Act, { readonly type: "Forget" | "Retract" | "CancelWatch" | "Build" | "Replace" }>
    | { readonly type: "Register"; readonly platform: "android" | "ios"; readonly token: string }

  // The key each card that asks for a value is sealed to, fetched when the card is drawn: the person types before they tap,
  // so the key is on the device when they do, and the tap reads no network.
  const keys = new Map<string, Promise<string>>()
  const NO_KEY = "This answer is sealed for the box, and this phone has not reached the box since the card came. Try again with signal."

  const keyOf = async (at: string): Promise<string> => {
    try {
      return await (keys.get(at) ?? Promise.reject(new Error(NO_KEY)))
    } catch {
      throw new Error(NO_KEY)
    }
  }

  export const drawn = (conversation: string, row: ProposalRow): void => {
    const at = `${conversation}/${row.index}`
    if (keys.has(at) || !row.card.answers.some(a => a.asks === "value")) return
    const asking = cardKey(conversation, row.index).then(k => k.key)
    keys.set(at, asking)
    asking.catch(() => void (keys.get(at) === asking && keys.delete(at)))
  }

  // The tap object an answer is, with the value typed for it sealed to the key the box keeps for the card.
  const taking = (a: Answering, value: { readonly text: string; readonly to: string } | undefined): storeset.Tap => {
    switch (a.type) {
      case "Fix":
        return { type: "Fix" }
      case "Dismiss":
        return { type: "Dismiss", reason: a.reason }
      case "Drop":
        return { type: "Drop", reason: a.reason }
      case "Tap":
        return value !== undefined
          ? { type: "Value", note: a.note, to: value.to, value: value.text }
          : a.endorsement !== undefined
            ? { type: "Endorse", note: a.note, key: a.endorsement.key, signature: a.endorsement.signature }
            : { type: "Perform", note: a.note, always: a.always }
    }
  }

  // What an act answers: the todo a new one is.
  const perform = async (a: Act, secret: string | undefined): Promise<Kept> => {
    switch (a.type) {
      case "Add":
      case "Update":
      case "Edit":
      case "Level": {
        const { todo } = await writeAct(a)
        return a.type === "Add" ? { todo } : {}
      }
      case "Lifecycle":
        return a.kind === "Completed" || a.kind === "Cancelled"
          ? writeAct({ type: a.kind === "Completed" ? "Complete" : "Cancel", todo: a.todo, note: a.note }, momentOf(a.when)).then(() => ({}))
          : appendAct(lifecycleEvent(await remote.core(), a.kind, a.todo, momentOf(a.when), app.actor(app.now()) ?? "", a.note)).then(() => ({}))
      case "Revise":
        await reviseAct(a.todo, a.how)
        return {}
      case "Topic":
        await storesync.decide({ type: "Topic", write: a.write }, time.moment())
        return {}
      case "Answer": {
        const { conversation, index, proposal } = a.at
        const value = secret === undefined ? undefined : { text: secret, to: await keyOf(`${conversation}/${index}`) }
        await storesync.tap(proposal, taking(a.answer, value), time.moment(), a.hold_ms)
        return {}
      }
      case "LetGo":
        await storesync.letGo(a.at.proposal)
        return {}
      case "Forget":
      case "Retract":
      case "CancelWatch":
      case "Build":
      case "Replace":
        await storesync.decide({ type: "Ask", ask: a }, time.moment())
        return {}
      // The page names the token by its digest; the shell holds the one the app last told.
      case "Register":
        await pushtoken.again()
        return {}
    }
  }

  type Kept = { readonly todo?: string }

  // Resolves once the replica holds the write; rejects in the words of whatever refused to keep it.
  export const keep = (a: Act, secret: string | undefined): Promise<Kept> => perform(a, secret)
}
export default acts
