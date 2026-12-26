// What a reading of what this device holds left out (Prodrome SPEC law 44): each object that is no object, why, and the
// objects resting on it, left out with it; and each chain that did not read at all, so what refers into it is unpriced.
// A reader tells what it left out (`Told`); the worker's core joins what each told (`Left`; `app/wasm/src/left_out.rs`,
// which holds every sentence). The page draws the notices, and Settings lists the details.

import d from "../wire/decoder"

export namespace excluded {
  // `cure`: "Reset" where a reset from the box lets go of the object, as of one the box refused.
  export type Excluded = { readonly name: string; readonly why: string; readonly resting: readonly string[]; readonly cure: "Reset" | null }
  export type T = readonly Excluded[]
  export type Chain = { readonly chain: string; readonly why: string }
  // What a reader says of a copy this device keeps; the core finds the sentence and whether a reset cures it.
  export type Cause =
    | { readonly type: "Word"; readonly chain: string; readonly why: string }
    | { readonly type: "Behind"; readonly chain: string }
    | { readonly type: "Unread"; readonly chain: string; readonly why: string }
    | { readonly type: "Aside"; readonly chain: string; readonly what: string }
    | { readonly type: "Stranded"; readonly chain: string; readonly acts: number }
  // What one reading could not read.
  export type Told = { readonly objects: T; readonly chains: readonly Chain[]; readonly rows: readonly Cause[] }

  // What the person must know or can act on. `copy` is what a reset takes from the box again; `of` is the person's word for it.
  export type Refused = { readonly type: "Refused"; readonly name: string; readonly why: string; readonly resting: number; readonly copy: string; readonly of: string }
  export type Reset = { readonly type: "Reset"; readonly copy: string; readonly words: string }
  export type Notice = Refused | Reset | { readonly type: "Told"; readonly words: string }
  export type Detail = { readonly name: string; readonly why: string; readonly resting: readonly string[] }
  // `said`: the notices in one line, empty when there are none.
  export type Left = { readonly said: string; readonly notices: readonly Notice[]; readonly details: readonly Detail[] }

  export const NONE: T = []
  export const NOTHING: Told = { objects: NONE, chains: [], rows: [] }
  export const UNTOLD: Left = { said: "", notices: [], details: [] }

  export const told = (objects: T, chains: readonly Chain[] = [], rows: readonly Cause[] = []): Told => ({ objects, chains, rows })

  // A copy the box answered for with an earlier epoch than one this device holds, if it did.
  export const behind = (chain: string, back: boolean): Told => told(NONE, [], back ? [{ type: "Behind", chain }] : [])

  export const decoder: d.Decoder<T> = d.arr(d.obj<Excluded>({ name: d.str, why: d.str, resting: d.arr(d.str), cure: d.optional(d.lit("Reset")) }))
  export const leftDecoder: d.Decoder<Left> = d.obj<Left>({
    said: d.str,
    notices: d.arr(
      d.sum<Notice, "type">("type", {
        Refused: { name: d.str, why: d.str, resting: d.num, copy: d.str, of: d.str },
        Reset: { copy: d.str, words: d.str },
        Told: { words: d.str },
      }),
    ),
    details: d.arr(d.obj<Detail>({ name: d.str, why: d.str, resting: d.arr(d.str) })),
  })
}
export default excluded
