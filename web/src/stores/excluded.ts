// What a reading of what this device holds left out (Prodrome SPEC law 44): each object that is no object, why, and the
// objects resting on it, left out with it; and each chain that did not read at all, so what refers into it is unpriced.
// The worker's core joins what each reader left out (`app/wasm/src/left_out.rs`); the page draws that join.

import d from "../wire/decoder"

export namespace excluded {
  export type Excluded = { readonly name: string; readonly why: string; readonly resting: readonly string[] }
  export type T = readonly Excluded[]
  export type Chain = { readonly chain: string; readonly why: string }
  // A copy of a chain this device keeps that cannot be used as it is, and whether resetting it from the box is the way out.
  export type Row = { readonly chain: string; readonly why: string; readonly cure: "Reset" | "None" }
  // What one reading could not read; `rows` are the copies this device keeps that it could not use.
  export type Left = { readonly objects: T; readonly chains: readonly Chain[]; readonly rows: readonly Row[] }

  export const NONE: T = []

  // A copy whose box answered with an earlier epoch than one this device holds, if it did.
  export const behind = (chain: string, back: boolean): Left =>
    left(NONE, [], back ? [{ chain, why: "the box answered with an earlier epoch than this device has heard from it, so its state was lost; this device keeps reading the later word until the box's epoch passes it, or this copy is reset", cure: "None" }] : [])

  // A copy this device keeps that does not read, with the one write that may stand in for it.
  export const unread = (chain: string, why: string): Row => ({
    chain,
    why: `what this device keeps of it does not read (${why}), so nothing done here can be kept until it is reset from the box, which writes over that copy and whatever it held`,
    cure: "Reset",
  })
  // A copy of which a part (`what`) did not read and is kept aside.
  export const aside = (chain: string, what: string): Row => ({
    chain,
    why: `part of what this device keeps of it did not read (${what}); that part is kept aside and the store works without it, and writing over this copy from the box removes it`,
    cure: "Reset",
  })
  export const NOTHING: Left = { objects: NONE, chains: [], rows: [] }

  export const left = (objects: T, chains: readonly Chain[] = [], rows: readonly Row[] = []): Left => ({ objects, chains, rows })

  export const empty = (l: Left): boolean => l.objects.length === 0 && l.chains.length === 0 && l.rows.length === 0

  // The objects left out because they rest on a name left out; never one of the names, which nothing parsed rests on.
  export const resting = (t: T): number => new Set(t.flatMap(x => x.resting)).size

  const objectsSaid = (t: T): string => {
    const one = t.length === 1
    return `${t.length} ${one ? "object" : "objects"} on this device could not be read and ${one ? "was" : "were"} left out (${resting(t)} resting on ${one ? "it" : "them"})`
  }

  const chainsSaid = (cs: readonly Chain[]): string =>
    cs.length === 1
      ? `the chain ${cs[0]?.chain ?? ""} could not be read, so what refers into it is unpriced until it reads`
      : `${cs.length} chains could not be read, so what refers into them is unpriced until they read`

  // A copy is said to need the owner only where the owner can do something for it: a reset that writes over it. A row
  // with no cure is a word about the copy, never a call.
  const rowsSaid = (rs: readonly Row[]): string => {
    const asking = rs.filter(r => r.cure === "Reset")
    const telling = rs.filter(r => r.cure === "None")
    return [
      ...(asking.length === 0 ? [] : [asking.length === 1 ? `this device's copy of ${asking[0]?.chain ?? ""} needs you` : `${asking.length} of this device's copies need you`]),
      ...(telling.length === 0 ? [] : [telling.length === 1 ? `a word on this device's copy of ${telling[0]?.chain ?? ""}` : `a word on ${telling.length} of this device's copies`]),
    ].join("; ")
  }

  // The one line: what was left out of what was read, then what could not be read at all, then what this device keeps.
  export const said = (l: Left): string => {
    const parts = [
      ...(l.objects.length === 0 ? [] : [objectsSaid(l.objects)]),
      ...(l.chains.length === 0 ? [] : [chainsSaid(l.chains)]),
      ...(l.rows.length === 0 ? [] : [rowsSaid(l.rows)]),
    ]
    const line = parts.join("; ")
    return line.charAt(0).toUpperCase() + line.slice(1)
  }

  export const decoder: d.Decoder<T> = d.arr(d.obj<Excluded>({ name: d.str, why: d.str, resting: d.arr(d.str) }))
  export const leftDecoder: d.Decoder<Left> = d.obj<Left>({
    objects: decoder,
    chains: d.arr(d.obj<Chain>({ chain: d.str, why: d.str })),
    rows: d.arr(d.obj<Row>({ chain: d.str, why: d.str, cure: d.alt(d.lit("Reset"), d.lit("None")) })),
  })
}
export default excluded
