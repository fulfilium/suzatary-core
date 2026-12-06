#!/usr/bin/env bash
# The SessionStart hook of a cloud session (.claude/settings.json): puts the flake's inputs in the
# Nix store, then builds in the background what the session's first test run would build.
#
#   scripts/session-start.sh          returns at once; the work runs detached
#   scripts/session-start.sh --run    the work, in the foreground
#
# The log is app/target/session-start.log, and its last line is `session-start: finished <time>`
# when the work ends, so a session waits with
#   until grep -q '^session-start: finished' app/target/session-start.log; do sleep 10; done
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

# The wasm modules are what scripts/web-test.sh builds with Nix; the same outputs, so it finds
# them in the store. The cargo build is the one `cargo test -p <crate>` continues from.
nix build --no-link .#suzatary-wasm .#suzatary-views-wasm .#suzatary-typst-wasm &
wasm=$!
(cd app && nix develop "$root#triage" -c cargo build --workspace --tests) || status=$?
wait "$wasm" || status=$?
exit "$status"
