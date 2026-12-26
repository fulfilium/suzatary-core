import type { Core, Named, Todos } from "../src/stores/core"
import type { KeyStanding } from "../src/wire/generated/core"
import type { ProvenanceRow, SpecNode, VerifiedPayload } from "../src/wire/generated/wire"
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

export const keyAdded = (links: readonly Named[], actor: string, key: string): string => asked(links, t => t.key_added(actor, key))

export const standingOf = (links: readonly Named[], root: string | null, actor: string, key: string): KeyStanding =>
  asked(links, t => standingIn(t, root, actor, key))

export const provenanceOf = (links: readonly Named[], root: string | null): readonly ProvenanceRow[] =>
  d.orThrow("provenance", asked(links, t => t.provenance(root)), d.arr(payload.ProvenanceRow))
