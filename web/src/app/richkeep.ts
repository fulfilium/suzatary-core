// A fold's typst HTML kept by the source it renders, so a fold this tab computes offline still reads rendered.

import type { Authored, Entry } from "../wire/generated/wire"
import rendered from "./rendered"
import blocks from "./blocks"

export namespace richkeep {
  type Field = "body" | "detail" | "rationale" | "waiting_on"
  const FIELDS: readonly Field[] = ["body", "detail", "rationale", "waiting_on"]

  type Want = { at: number; field: Field; k: string }
  type Effects = { store: rendered.Store }

  const live: Effects = { store: blocks.store }

  // Only what the box rendered is kept, and it rendered only what a trusted actor wrote; each under the key the core
  // named it by, the escaped text a field renders included.
  export const given = (es: readonly Entry[]): (Want & { html: string })[] =>
    es.flatMap((e, at) => {
      const a = e.authored
      return a === null ? [] : FIELDS.flatMap(field => {
        const d = a.rich[field]
        return d.kind === "drawn" ? [{ at, field, k: d.name, html: d.html }] : []
      })
    })

  // And only a confirmed row's fields are looked up: rendered means confirmed, whoever computed the fold.
  const wanted = (es: readonly Entry[]): Want[] =>
    es.flatMap((e, at) => {
      const a = e.authored
      return a === null || e.unconfirmed ? [] : FIELDS.flatMap(field => {
        const d = a.rich[field]
        return d.kind === "awaited" ? [{ at, field, k: d.name }] : []
      })
    })

  const filled = (es: readonly Entry[], found: readonly (Want & { html: string })[]): Entry[] =>
    found.length === 0
      ? [...es]
      : es.map((e, at) => {
          const mine = found.filter(f => f.at === at)
          const a: Authored | null = e.authored
          return mine.length === 0 || a === null
            ? e
            : { ...e, authored: { ...a, rich: mine.reduce((r, f) => ({ ...r, [f.field]: { kind: "drawn", name: f.k, html: f.html } }), a.rich) } }
        })

  /** The names of the texts `es` shows as source for want of HTML, each once. */
  export const lacking = (es: readonly Entry[]): string[] => [...new Set(wanted(es).map(w => w.k))]

  // The box's pairs joined into this device's: what it already held, again, changes nothing.
  export const keepPairs = async (pairs: readonly rendered.Pair[], fx: Effects = live): Promise<void> =>
    void (await fx.store.join(rendered.unslotted(pairs)))

  export const keep = (es: readonly Entry[], fx: Effects = live): Promise<void> =>
    keepPairs(given(es).map((w): rendered.Pair => [w.k, w.html]), fx)

  export const fill = async (es: readonly Entry[], fx: Effects = live): Promise<Entry[]> => {
    const ws = wanted(es)
    const got = await fx.store.get(ws.map(w => w.k))
    return filled(es, ws.flatMap((w, i) => {
      const html = got[i] ?? null
      return html === null ? [] : [{ ...w, html }]
    }))
  }
}
export default richkeep
