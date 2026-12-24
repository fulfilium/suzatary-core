# suzatary-wasm

The browser's module: the Prodrome's exports, instantiated at this application's schemas, with
the evaluator. The tab and the box therefore give the same answers for the same objects.

## Use

- One class per schema (for example `Todos.fromKeeper(rows)`) reads the objects once; each method
  answers one question about them, and `append` writes the Prodrome's own `Change` into them.
- A refusal is a JavaScript exception, never a panic. There is no clock: every instant is an
  argument.
- `web/src/stores/core.ts` loads it lazily; `scripts/web-inputs.sh` builds it.

## Depends on

The model crates up to `suzatary-api` (`suzatary-inbox` and `suzatary-lines` with `wasm`),
the library's data, DAG, term, evaluator, todo, memo and reading crates, and `prodrome-wasm-exports`.

## Develop

Build with `nix build .#suzatary-wasm`; `scripts/web-test.sh` runs `web/test/wasm.test.ts`
against the built module.
