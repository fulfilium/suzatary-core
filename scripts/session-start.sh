#!/usr/bin/env bash
# The SessionStart hook of a cloud session: prefetches the flake's inputs, then warms the builds
# in the background. Without --run it returns at once and runs itself detached. The last line of
# app/target/session-start.log says when the work ended, so a session can wait for it.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
log="$root/app/target/session-start.log"

if [[ "${1:-}" != --run ]]; then
  mkdir -p "$root/app/target"
  : >"$log"
  setsid nohup "$root/scripts/session-start.sh" --run >>"$log" 2>&1 </dev/null &
  exit 0
fi

status=0
trap 'echo "session-start: finished $(date -u +%Y-%m-%dT%H:%M:%SZ), status $status"' EXIT

cd "$root"
"$root/scripts/prefetch-inputs.sh" || { status=$?; exit "$status"; }

# The Nix outputs scripts/web-test.sh resolves, and the cargo builds it and `cargo test -p` run:
# each selects its own features, so the workspace build does not cover the last four.
nix build --no-link .#suzatary-wasm .#suzatary-views-wasm .#suzatary-typst-wasm &
wasm=$!
(cd app && nix develop "$root#triage" -c bash -c '
  set -e
  cargo build --workspace --tests
  cargo test -p suzatary-api --lib --no-run
  cargo test -p suzatary-pages --test boundary --no-run
  cargo test -p viewtree --features host --test contract --no-run
  cargo test -p prosopon --test contract --no-run
  cargo build -p suzatary-todo --example vector_json') || status=$?
wait "$wasm" || status=$?
exit "$status"
