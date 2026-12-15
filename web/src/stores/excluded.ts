// What a reading of what this device holds left out (Prodrome SPEC law 44): each object that is no object, why, and the
// objects resting on it, left out with it; and each chain that did not read at all, so what refers into it is unpriced.
// A reader tells what it left out (`Told`); the worker's core joins what each told and says it in one line
// (`app/wasm/src/left_out.rs`, which holds every sentence), and the page draws that (`Left`).

import d from "../wire/decoder"

export namespace excluded {
  // `cure`: "Reset" where a reset from the box lets go of the object, as of one the box refused.
  export type Excluded = { readonly name: string; readonly why: string; readonly resting: readonly string[]; readonly cure: "Reset" | null }
  export type T = readonly Excluded[]
  // An object left out as the line draws it: `cure` names the copy whose reset from the box lets go of it.
  export type Left1 = { readonly name: string; readonly why: string; readonly resting: readonly string[]; readonly cure: { readonly copy: string } | null }
  export type Chain = { readonly chain: string; readonly why: string }
  // What a reader says of a copy this device keeps; the core finds the sentence and whether a reset cures it.
  export type Cause =
    | { readonly type: "Word"; readonly chain: string; readonly why: string }
    | { readonly type: "Behind"; readonly chain: string }
    | { readonly type: "Unread"; readonly chain: string; readonly why: string }
    | { readonly type: "Aside"; readonly chain: string; readonly what: string }
  // What one reading could not read.
  export type Told = { readonly objects: T; readonly chains: readonly Chain[]; readonly rows: readonly Cause[] }

  // A copy of a chain this device keeps that cannot be used as it is, and whether resetting it from the box is the way out.
  export type Row = { readonly chain: string; readonly why: string; readonly cure: "Reset" | "None" }
  // What every reader left out, and the one line that says it, empty when nothing was left out.
  export type Left = { readonly objects: readonly Left1[]; readonly chains: readonly Chain[]; readonly rows: readonly Row[]; readonly said: string }

  export const NONE: T = []
  export const NOTHING: Told = { objects: NONE, chains: [], rows: [] }
  export const UNTOLD: Left = { objects: [], chains: [], rows: [], said: "" }

  export const told = (objects: T, chains: readonly Chain[] = [], rows: readonly Cause[] = []): Told => ({ objects, chains, rows })

  // A copy the box answered for with an earlier epoch than one this device holds, if it did.
  export const behind = (chain: string, back: boolean): Told => told(NONE, [], back ? [{ type: "Behind", chain }] : [])

  export const decoder: d.Decoder<T> = d.arr(d.obj<Excluded>({ name: d.str, why: d.str, resting: d.arr(d.str), cure: d.optional(d.lit("Reset")) }))
  export const leftDecoder: d.Decoder<Left> = d.obj<Left>({
    objects: d.arr(d.obj<Left1>({ name: d.str, why: d.str, resting: d.arr(d.str), cure: d.optional(d.obj<{ readonly copy: string }>({ copy: d.str })) })),
    chains: d.arr(d.obj<Chain>({ chain: d.str, why: d.str })),
    rows: d.arr(d.obj<Row>({ chain: d.str, why: d.str, cure: d.alt(d.lit("Reset"), d.lit("None")) })),
    said: d.str,
  })
}
export default excluded
