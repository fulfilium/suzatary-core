#!/usr/bin/env bash
# The Prosopon example application (`app/prosopon-example`) in a browser, with no deployment behind it: no box, no
# tailnet, no model. It builds the program to wasm, bundles its page (`web/src/example/main.ts`, which reaches the
# framework in `web/src/prosopon/` alone) and serves both on this machine's loopback.
#
#   scripts/prosopon-example.sh [<port>]      build into a new directory and serve it (default port 8788)
#   scripts/prosopon-example.sh build <dir>   build into <dir> and stop (what `nix build .#prosopon-example` runs)
#
# `nix run .#prosopon-example` is the same without a checkout's shell: nix builds the two inputs below and serves the
# result. This script needs `esbuild` and `node` on PATH (`nix develop .#triage`) and nix for its inputs, unless the
# caller passes them:
#   $SUZATARY_EXAMPLE_WASM   the program's module: `web/example.js` and `web/example_bg.wasm` (`.#prosopon-example-wasm`)
#   $SUZATARY_EXAMPLE_TS     the framework's generated types: `viewtree.ts` and `prosopon.ts` (`.#prosopon-example-ts`)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

input() {
  local var="$1" out="$2" built
  if [[ -z "${!var:-}" ]]; then
    . "$root/scripts/nix-out.sh"
    echo "==> resolving $out (nix build .#$out; no $var supplied)" >&2
    built="$(nix_out "$out")"
    printf -v "$var" '%s' "$built"
  fi
}

build() {
  local out="$1"
  input SUZATARY_EXAMPLE_WASM prosopon-example-wasm
  input SUZATARY_EXAMPLE_TS prosopon-example-ts
  mkdir -p web/src/wire/generated "$out"
  cp "$SUZATARY_EXAMPLE_TS/viewtree.ts" "$SUZATARY_EXAMPLE_TS/prosopon.ts" web/src/wire/generated/
  chmod u+w web/src/wire/generated/viewtree.ts web/src/wire/generated/prosopon.ts
  echo "==> esbuild web/src/example/main.ts -> $out/main.js"
  esbuild web/src/example/main.ts --bundle --minify --format=esm --target=es2022 --external:./example.js --outfile="$out/main.js"
  cp "$SUZATARY_EXAMPLE_WASM/web/example.js" "$SUZATARY_EXAMPLE_WASM/web/example_bg.wasm" web/example/index.html web/example/serve.mjs "$out/"
  chmod u+w "$out"/*
}

if [[ "${1:-}" == "build" ]]; then
  [[ $# -eq 2 ]] || { echo "usage: scripts/prosopon-example.sh build <dir>" >&2; exit 64; }
  build "$2"
else
  [[ $# -le 1 ]] || { echo "usage: scripts/prosopon-example.sh [<port>]" >&2; exit 64; }
  site="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-example.XXXXXX")"
  build "$site"
  exec node "$site/serve.mjs" "$site" "${1:-8788}"
fi
