// Every act a page takes, in data: a closed vocabulary, what of the history holds each, and how each reaches the box.
// A monotone act is sealed into the tab's own replica; every other is a request the box answers under its lock.

import type { ConversationPayload, FactId, ProposalRow } from "../wire/generated/wire"
import { eraseLines } from "../wire/api"
import type storeset from "./storeset"
import type vouch from "./vouch"
import type topics from "./topics"

export namespace asks {
  // `from` is the signature the card saw; any later climb of the machine holds the ask.
  export type Proposal = { readonly conversation: string; readonly index: number; readonly proposal: string; readonly from: string }
  // Each performed at most once under the inbox's lock.
  export type Answer =
    | { readonly type: "Tap"; readonly note: string; readonly always: boolean; readonly endorsement?: vouch.Endorsement }
    | { readonly type: "Dismiss"; readonly reason: string }
    | { readonly type: "Drop"; readonly reason: string }
    | { readonly type: "Fix" }

  export type Ask =
    | { readonly type: "Seal"; readonly chain: string; readonly event: string }
    // `at` makes the same write asked again after the history took the first a new ask.
    | { readonly type: "Topic"; readonly write: topics.Write; readonly at: string }
    | { readonly type: "Answer"; readonly at: Proposal; readonly answer: Answer }
    | { readonly type: "Rename"; readonly conversation: string; readonly title: string }
    | { readonly type: "Forget"; readonly fact: FactId }
    | { readonly type: "Retract"; readonly node: string }
    | { readonly type: "CancelWatch"; readonly watch: string }
    // The push token a native shell hands the page, which the box keeps for this device.
    | { readonly type: "Register"; readonly platform: "android" | "ios"; readonly token: string }
    // A todo the box files a coding-session card for; the owner's tap on that card fires the session.
    | { readonly type: "Build"; readonly todo: string }
    | { readonly type: "Erase"; readonly conversation: string; readonly lines: readonly string[] }

  // The asks the box performs: forget, retract, cancel a watch, register a token and build a todo, sealed into the asks store.
  export type Boxed = Extract<Ask, { readonly type: "Forget" | "Retract" | "CancelWatch" | "Register" | "Build" }>

  export const boxed = (a: Ask): a is Boxed =>
    a.type === "Forget" || a.type === "Retract" || a.type === "CancelWatch" || a.type === "Register" || a.type === "Build"

  type Of<K extends Ask["type"]> = Extract<Ask, { type: K }>
  export type Alg<R> = { readonly [K in Ask["type"]]: (a: Of<K>) => R }

  export const fold = <R>(alg: Alg<R>) => (a: Ask): R => {
    switch (a.type) {
      case "Seal": return alg.Seal(a)
      case "Topic": return alg.Topic(a)
      case "Answer": return alg.Answer(a)
      case "Rename": return alg.Rename(a)
      case "Forget": return alg.Forget(a)
      case "Retract": return alg.Retract(a)
      case "CancelWatch": return alg.CancelWatch(a)
      case "Register": return alg.Register(a)
      case "Build": return alg.Build(a)
      case "Erase": return alg.Erase(a)
    }
  }

  // `null` for a conversation the tab does not hold.
  export type Reading = (conversation: string) => ConversationPayload | null

  const signature = (p: ProposalRow): string =>
    `${p.state}:${p.tries}:${p.coding?.state ?? ""}`

  const moved = (at: Proposal, row: ProposalRow | undefined): boolean => row !== undefined && signature(row) !== at.from

  // A request whose record no replica carries (a forgotten fact, a retracted summary, a cancelled watch, a kept token, a filed card) is held only by the box's answer.
  export const holds = (read: Reading): ((a: Ask) => boolean) =>
    fold<boolean>({
      Seal: () => false,
      Topic: () => false,
      Answer: a => moved(a.at, read(a.at.conversation)?.proposals.find(p => p.index === a.at.index)),
      Rename: a => read(a.conversation)?.title === a.title,
      Forget: () => false,
      Retract: () => false,
      CancelWatch: () => false,
      Register: () => false,
      Build: () => false,
      Erase: a => {
        const p = read(a.conversation)
        if (p === null) return false
        return a.lines.every(line => {
          const at = p.lines.indexOf(line)
          return at >= 0 && p.turns[at]?.gone !== null
        })
      },
    })

  // Where an ask's record lands, which a settle reads.
  export const conversation = fold<string | null>({
    Seal: () => null,
    Topic: () => null,
    Answer: a => a.at.conversation,
    Rename: a => a.conversation,
    Forget: () => null,
    Retract: () => null,
    CancelWatch: () => null,
    Register: () => null,
    Build: () => null,
    Erase: a => a.conversation,
  })

  // A typed value, with the key of the card it is sealed to.
  export type Value = { readonly text: string; readonly to: string }

  // The tap object an answer is: every answer is sealed into the tab's own replica.
  export const taking = (a: Answer, value: Value | undefined): storeset.Tap =>
    a.type === "Fix" ? { type: "Fix" }
    : a.type === "Tap" ? tapped(a, value)
    : a.type === "Dismiss" ? { type: "Dismiss", reason: a.reason }
    : { type: "Drop", reason: a.reason }

  const tapped = (a: Extract<Answer, { readonly type: "Tap" }>, value: Value | undefined): storeset.Tap =>
    value !== undefined ? { type: "Value", note: a.note, to: value.to, value: value.text }
    : a.endorsement !== undefined ? { type: "Endorse", note: a.note, key: a.endorsement.key, signature: a.endorsement.signature }
    : { type: "Perform", note: a.note, always: a.always }

  // A secret's value travels beside the ask, never in it, so no key, set or log holds it. Every ask but an erasure writes the
  // tab's own replica.
  export const send = (a: Extract<Ask, { type: "Erase" }>): Promise<unknown> => eraseLines(a.conversation, a.lines)
}
export default asks
