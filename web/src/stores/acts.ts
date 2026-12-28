// Every write a page asks the tab to keep: sealed into the tab's replica of the store it goes to, which hands it to the
// box. What the box did with it is read from the replicas, never from here.

import type { Act, AskedCard, When } from "../wire/generated/pages"
import type { ProposalRow } from "../wire/generated/wire"
import storesync from "./storesync"
import { cardKey } from "../wire/api"
import time from "../app/time"
import app from "../app/app"
import pushtoken from "../app/pushtoken"
import once from "../algebra/once"

const momentOf = (w: When): string => (w.type === "At" ? w.at : time.moment())

export namespace acts {
  // What the box performs, which it answers in the asks store; a push token is the shell's, no page's.
  export type Boxed =
    | Extract<Act, { readonly type: "Forget" | "Retract" | "CancelWatch" | "Build" | "Replace" }>
    | { readonly type: "Register"; readonly platform: "android" | "ios"; readonly token: string }

  // The key each card that asks for a value is sealed to, fetched when the card is drawn: the person types before they tap,
  // so the key is on the device when they do, and the tap reads no network.
  const keys = once.each<string>()
  const NO_KEY = "This answer is sealed for the box, and this phone has not reached the box since the card came. Try again with signal."

  const keyOf = async (at: string): Promise<string> => {
    try {
      return await (keys.held(at) ?? Promise.reject(new Error(NO_KEY)))
    } catch {
      throw new Error(NO_KEY)
    }
  }

  export const drawn = (conversation: string, row: ProposalRow): void => {
    if (!row.card.answers.some(a => a.asks === "value")) return
    void keys.get(`${conversation}/${row.index}`, () => cardKey(conversation, row.index).then(k => k.key))
  }

  // The value typed for the card, sealed to the key that the box keeps for it: a tap carries it, and only the box opens it.
  export const seal = async ({ proposal, conversation, index }: AskedCard, value: string) => ({
    type: "Value",
    sealed: await storesync.sealed(proposal, await keyOf(`${conversation}/${index}`), value),
  })
  // The word of this device's key for the key of a phone app, which the tap that says yes to it carries.
  export const vouch = async (writes_as: string, key: string) => ({ type: "Endorsed", ...(await storesync.vouch(writes_as, key)) })

  // Resolves once the replica holds the write, a change with its row and the todo it is about; rejects in the words of
  // whatever refused to keep it.
  export const keep = async (a: Act): Promise<Kept> => {
    switch (a.type) {
      case "Write": {
        const { row, todo } = await storesync.decide({ type: "Write", to: { chain: a.chain, zone: app.now().zone.name }, write: a.write }, momentOf(a.when), a.hold_ms)
        return todo === null ? { row } : { row, todo }
      }
      case "Topic":
        await storesync.decide({ type: "Topic", write: a.write }, time.moment(), 0)
        return {}
      case "LetGoRow":
        await storesync.letGoRow(a.row)
        return {}
      case "Forget":
      case "Retract":
      case "CancelWatch":
      case "Build":
      case "Replace":
        await storesync.decide({ type: "Ask", ask: a }, time.moment(), 0)
        return {}
      // The page names the token by its digest; the shell holds the one the app last told.
      case "Register":
        await pushtoken.again()
        return {}
    }
  }

  type Kept = { readonly row?: string; readonly todo?: string }
}
export default acts
