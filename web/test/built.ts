import { createRequire } from "node:module"

/** What `scripts/web-test.sh` built, by the variable it names it with. A missing one fails the test, never skips it. */
export const built = (name: string): string => {
  const v = process.env[name]
  if (v === undefined || v === "") throw new Error(`${name} is unset — run scripts/web-test.sh`)
  return v
}

/** A module's build for node. `createRequire`, because that glue is CommonJS and reads its `.wasm` off disk. */
export const required = (name: string, glue: string): unknown => createRequire(import.meta.url)(`${built(name)}/nodejs/${glue}.js`)
