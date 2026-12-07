// Every act a page takes, in data: a closed vocabulary, what of the history holds each, and how each reaches the box.
// A monotone act is sealed into the tab's own replica; every other is a request the box answers under its lock.

import type { ConversationPayload, FactId, ProposalRow } from "../wire/generated/wire"
import { eraseLines, fixProposal, forgetFact, retractSummary, tapProposal } from "../wire/api"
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
    | { readonly type: "Acknowledge" }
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
    | { readonly type: "Erase"; readonly conversation: string; readonly lines: readonly string[] }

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
      case "Erase": return alg.Erase(a)
    }
  }

  // `null` for a conversation the tab does not hold.
  export type Reading = (conversation: string) => ConversationPayload | null

  const signature = (p: ProposalRow): string =>
    `${p.state}:${p.tries}:${p.coding?.state ?? ""}`

  const moved = (at: Proposal, row: ProposalRow | undefined): boolean => row !== undefined && signature(row) !== at.from

  // A request whose record no replica carries (a forgotten fact, a retracted summary) is held only by the box's answer.
  export const holds = (read: Reading): ((a: Ask) => boolean) =>
    fold<boolean>({
      Seal: () => false,
      Topic: () => false,
      Answer: a => moved(a.at, read(a.at.conversation)?.proposals.find(p => p.index === a.at.index)),
      Rename: a => read(a.conversation)?.title === a.title,
      Forget: () => false,
      Retract: () => false,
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
    Erase: a => a.conversation,
  })

  // What the box is given for an answer: a tap object the tab seals (a tap that carries no value and no endorsement, a
  // dismissal and a drop), or one of the two the box's route still takes (a value or an endorsement beside a line, and a fix).
  export type Routed = Extract<Answer, { readonly type: "Tap" | "Fix" }>
  export type Taking = { readonly type: "Seal"; readonly tap: storeset.Tap } | { readonly type: "Route"; readonly answer: Routed }

  export const taking = (a: Answer, secret: string | undefined): Taking =>
    a.type === "Fix" ? { type: "Route", answer: a }
    : a.type === "Tap" ? (secret === undefined && a.endorsement === undefined ? { type: "Seal", tap: { type: "Perform", note: a.note, always: a.always } } : { type: "Route", answer: a })
    : a.type === "Dismiss" ? { type: "Seal", tap: { type: "Dismiss", reason: a.reason } }
    : a.type === "Acknowledge" ? { type: "Seal", tap: { type: "Check" } }
    : { type: "Seal", tap: { type: "Drop", reason: a.reason } }

  export const route = ({ conversation: c, index: i }: Proposal, a: Routed, secret?: string): Promise<unknown> =>
    a.type === "Fix" ? fixProposal(c, i) : tapProposal(c, i, a.note, secret, a.endorsement)

  // A secret's value travels beside the ask, never in it, so no key, set or log holds it. A seal, a topic, a rename and an
  // answer are the shell's: each writes the tab's own replica or is `taking`'s.
  export const send = (a: Exclude<Ask, { type: "Seal" | "Topic" | "Rename" | "Answer" }>): Promise<unknown> =>
    a.type === "Erase" ? eraseLines(a.conversation, a.lines)
    : a.type === "Retract" ? retractSummary(a.node)
    : forgetFact(a.fact)
}
export default asks
