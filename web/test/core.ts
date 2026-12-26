import type { Core, Named, Todos } from "../src/stores/core"
import type { KeyStanding } from "../src/wire/generated/core"
import type { TodoWrite } from "../src/wire/generated/pages"
import type { ProvenanceRow, SpecNode, Spelled, VerifiedPayload } from "../src/wire/generated/wire"
import { objectsOf, standingIn } from "../src/stores/core"
import payload from "../src/wire/generated/payload"
import d from "../src/wire/decoder"
import { required } from "./built"

/** The core the browser runs, started by node. */
export const core = required("SUZATARY_PRODROME_WASM", "prodrome") as Core

/** One question of the todos that `links` hold. */
const asked = <T>(links: readonly Named[], ask: (todos: Todos) => T): T => {
  const read = core.Todos.fromKeeper(objectsOf(links))
  try {
    return ask(read)
  } finally {
    read.free()
  }
}

/** `links` and what each of `writes` makes over them in turn. */
export const wrote = (links: readonly Named[], writes: readonly TodoWrite[], at: string, actor: string): readonly Named[] =>
  writes.reduce((held, w) => [...held, ...asked(held, t => appended(t, spelled(t, w, at, actor).event))], links)

export const verified = (links: readonly Named[]): VerifiedPayload =>
  d.orThrow("verify", asked(links, t => t.verify_history()), payload.VerifiedPayload)

/** `links` in the order the core reads them. */
export const causal = <A extends Named>(links: readonly A[]): readonly A[] => {
  const by = new Map(links.map(l => [l.hash, l]))
  return verified(links).linearisation.flatMap(h => by.get(h) ?? [])
}

/** The objects that `event` makes over its todo's heads in `todos`, its own first. */
export const appended = (todos: Todos, event: string): readonly Named[] =>
  d
    .orThrow("append", todos.append(event, null), d.obj<{ objects: { hash: string; text: string }[] }>({ objects: d.arr(d.obj<{ hash: string; text: string }>({ hash: d.str, text: d.str })) }))
    .objects.map(o => ({ hash: o.hash, literal: o.text }))

/** A stored term as the JSON the core reads it to. */
export const termOf = (literal: string): SpecNode => d.orThrow("term_json", core.term_json(literal), payload.SpecNode)

/** What `write` is over what `todos` holds. */
export const spelled = (todos: Todos, write: TodoWrite, at: string, actor: string): Spelled =>
  d.orThrow("spell", todos.spell(core.decide(JSON.stringify({ type: "Write", to: { chain: "life", zone: "UTC" }, write }), at, actor), "[]"), payload.Spelled)

/** The event that completes `todo`, over what `todos` holds. */
export const completed = (todos: Todos, todo: string, at: string, actor: string): string =>
  spelled(todos, { type: "Lifecycle", todo, kind: "Completed", note: "" }, at, actor).event

export const vouching = (links: readonly Named[], writes_as: string, key: string): string =>
  asked(links, t => t.vouching(core.decide(JSON.stringify({ type: "Vouch", proposal: "p", note: "", writes_as, key }), "2026-09-02T12:00:00", "ada")))

export const standingOf = (links: readonly Named[], root: string | null, actor: string, key: string): KeyStanding =>
  asked(links, t => standingIn(t, root, actor, key))

export const provenanceOf = (links: readonly Named[], root: string | null): readonly ProvenanceRow[] =>
  d.orThrow("provenance", asked(links, t => t.provenance(root)), d.arr(payload.ProvenanceRow))
