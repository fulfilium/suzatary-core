// What a reader tells that its reading of what this device holds left out (Prodrome SPEC law 44). The worker's core joins
// what each reader told, and holds every sentence (`app/wasm/src/left_out.rs`).

import type { FailedChain } from "../wire/generated/wire"
import type { Cause, Left, LeftObject, Told } from "../wire/generated/core"

export namespace excluded {
  export const NONE: LeftObject[] = []
  export const NOTHING: Told = { objects: NONE, chains: [], rows: [] }
  export const UNTOLD: Left = { said: "", notices: [], details: [] }

  export const told = (objects: LeftObject[], chains: FailedChain[] = [], rows: Cause[] = []): Told => ({ objects, chains, rows })

  // A copy the box answered for with an earlier epoch than one this device holds, if it did.
  export const behind = (chain: string, back: boolean): Told => told(NONE, [], back ? [{ type: "Behind", chain }] : [])
}
export default excluded
