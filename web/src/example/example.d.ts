// The example's wasm module (`app/prosopon-example`), copied beside the bundle by `scripts/prosopon-example.sh`: declared
// so `tsc` resolves `import("./example.js")` while esbuild keeps it external.

import type run from "../prosopon/run"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The program, as the host's `run.Module` reads it. */
export class ExamplePage implements run.Module {
  constructor(flags: string)
  first(): Uint8Array
  input(json: string): Uint8Array | undefined
  reply(json: string, text: Uint8Array): Uint8Array | undefined
  event(id: number, on: number, words: string): Uint8Array | undefined
  effects(): string
  subs(): string
  asked(handle: number): string | undefined
  let_go(handle: number): void
  free(): void
}
