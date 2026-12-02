#!/usr/bin/env bash
# The merge gate's cargo runner. Cargo runs one test executable at a time while the other cores
# idle, so each starts in a pool (SUZATARY_TEST_POOL) of at most nproc and cargo goes on; a member
# not in SUZATARY_GATE_UNITS, when the gate names units, is not run. `--wait` prints each run's
# output in the order started and exits 101 when one failed or ended with no exit code.
#
#   SUZATARY_TEST_POOL=<dir> cargo test --workspace --config "target.<host>.runner=['scripts/test-units.sh']"
#   scripts/test-units.sh --wait <dir>
set -euo pipefail

if [[ "${1:-}" == --wait ]]; then
  pool="$2" code=0
  for cmd in "$pool"/*.cmd; do
    [[ -e "$cmd" ]] || continue
    run="${cmd%.cmd}" pid="$(cat "${cmd%.cmd}.pid")"
    while [[ ! -e "$run.code" ]] && kill -0 "$pid" 2>/dev/null; do sleep 1; done
    cat "$run.out"
    if [[ ! -e "$run.code" ]]; then
      echo "test-units: $(cat "$cmd") ended with no exit code" >&2
      code=101
    elif [[ "$(cat "$run.code")" != 0 ]]; then
      echo "test-units: $(cat "$cmd") exited $(cat "$run.code")" >&2
      code=101
    fi
  done
  exit "$code"
fi

if [[ -n "${CARGO_PKG_NAME:-}" && -n "${SUZATARY_GATE_UNITS:-}" && " $SUZATARY_GATE_UNITS " != *" $CARGO_PKG_NAME "* ]]; then
  echo "test-units: not run: the inputs of $CARGO_PKG_NAME's tests did not move since they passed"
  exit 0
fi

pool="$SUZATARY_TEST_POOL" cores="$(nproc)"
running() {
  local pid n=0
  for pid in "$pool"/*.pid; do
    [[ -e "$pid" && ! -e "${pid%.pid}.code" ]] && kill -0 "$(cat "$pid")" 2>/dev/null && n=$((n + 1))
  done
  echo "$n"
}
while (($(running) >= cores)); do sleep 0.2; done
# Cargo runs its runner once at a time, so the count names each run in the order it started.
runs=("$pool"/*.cmd)
[[ -e "${runs[0]}" ]] || runs=()
run="$pool/$(printf '%05d' "${#runs[@]}")"
echo "${CARGO_PKG_NAME:-?} $1" >"$run.cmd"
{ "$@" >"$run.out" 2>&1 && echo 0 >"$run.code.part" || echo $? >"$run.code.part"; mv "$run.code.part" "$run.code"; } </dev/null >/dev/null 2>&1 &
echo "$!" >"$run.pid"
