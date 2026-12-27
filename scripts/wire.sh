#!/usr/bin/env bash
# Generates the browser's wire into web/src/wire/generated/ (git-ignored): wire.ts (the types of
# app/api/src/wire.rs and core's wire/, via ts-rs), payload.ts (their decoders), pages.ts (each
# page's host contract), core.ts and answers.ts (what the core in the tab says and is told as JSON,
# `app/wasm/src/surface.rs`, and the decoders of what it says), machines.ts and spoken.ts (the same, of what the device host reads) and viewtree.ts, prosopon.ts, components.ts, sourcefield.ts and tileshost.ts (the framework's own, from its flake input: what a host
# and a program exchange, the second with the application's types as parameters, the third the types of `components`, the fourth those of the source field).
# The wire is declared once, in Rust.
#
# `$SUZATARY_WIRE_TS` names a directory holding them already (`nix build .#suzatary-web-ts`);
# without it this runs the derivation's own `cargo test` into a scratch directory, and takes the framework's two files
# from `nix build .#suzatary-framework-ts`.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [[ -n "${SUZATARY_WIRE_TS:-}" ]]; then
  echo "==> the wire's TypeScript from $SUZATARY_WIRE_TS (nix build .#suzatary-web-ts)"
  wire_dir="$SUZATARY_WIRE_TS"
else
  wire_dir="$(mktemp -d)"
  trap 'rm -rf "$wire_dir"' EXIT
  echo "==> generating the wire's TypeScript (cargo test -p suzatary-api, suzatary-pages and suzatary-wasm; no .#suzatary-web-ts supplied)"
  if ! ( cd app && TS_RS_EXPORT_DIR="$wire_dir" cargo test -p suzatary-api --lib -- wire::tests::generates &&
    TS_RS_EXPORT_DIR="$wire_dir" cargo test -p suzatary-pages --test boundary -- generates &&
    TS_RS_EXPORT_DIR="$wire_dir" cargo test -p suzatary-wasm --lib -- surface::generates ) >&2; then
    echo "wire.sh: generating the TypeScript failed — run inside 'nix develop .#triage', or set SUZATARY_WIRE_TS" >&2
    exit 1
  fi
  cp -t "$wire_dir" "$(nix build "$root#suzatary-framework-ts" --no-link --print-out-paths)"/{viewtree,prosopon,components,sourcefield,tileshost}.ts
fi
generated=web/src/wire/generated
rm -rf "$generated"
mkdir -p "$generated"
for file in wire.ts payload.ts pages.ts core.ts answers.ts machines.ts spoken.ts viewtree.ts prosopon.ts components.ts sourcefield.ts tileshost.ts; do
  test -s "$wire_dir/$file" || {
    echo "wire.sh: $wire_dir/$file is missing or empty" >&2
    exit 1
  }
  cp "$wire_dir/$file" "$generated/$file"
  chmod u+w "$generated/$file"
done
