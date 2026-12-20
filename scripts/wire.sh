#!/usr/bin/env bash
# Generates the browser's wire into web/src/wire/generated/ (git-ignored): wire.ts (the types of
# app/api/src/wire.rs and core's wire/, via ts-rs), payload.ts (their decoders), pages.ts (each
# page's host contract) and every contract file of the framework (viewtree.ts, prosopon.ts, components.ts, sourcefield.ts, and any it adds), from its flake
# input: what a host and a program exchange, with the application's types as parameters, and the types of its parts.
# The wire is declared once, in Rust.
#
# `$SUZATARY_WIRE_TS` names a directory holding them already (`nix build .#suzatary-web-ts`);
# without it this runs the derivation's own `cargo test` into a scratch directory, and takes the framework's files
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
  echo "==> generating the wire's TypeScript (cargo test -p suzatary-api; no .#suzatary-web-ts supplied)"
  if ! ( cd app && TS_RS_EXPORT_DIR="$wire_dir" cargo test -p suzatary-api --lib -- wire::tests::generates &&
    TS_RS_EXPORT_DIR="$wire_dir" cargo test -p suzatary-pages --test boundary -- generates ) >&2; then
    echo "wire.sh: generating wire.ts failed — run inside 'nix develop .#triage', or set SUZATARY_WIRE_TS" >&2
    exit 1
  fi
  cp -t "$wire_dir" "$(nix build "$root#suzatary-framework-ts" --no-link --print-out-paths)"/*.ts
fi
generated=web/src/wire/generated
rm -rf "$generated"
mkdir -p "$generated"
# Every file the wire holds, so a contract file the framework adds reaches the build with no edit here; the three of
# ours must be there.
for file in wire.ts payload.ts pages.ts; do
  test -s "$wire_dir/$file" || {
    echo "wire.sh: $wire_dir/$file is missing or empty" >&2
    exit 1
  }
done
for path in "$wire_dir"/*.ts; do
  test -s "$path" || {
    echo "wire.sh: $path is empty" >&2
    exit 1
  }
  cp "$path" "$generated/"
  chmod u+w "$generated/$(basename "$path")"
done
