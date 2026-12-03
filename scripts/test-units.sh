#!/usr/bin/env bash
# The merge gate's cargo runner. Cargo runs one test executable at a time, in package order, while
# the other cores idle; so the runner only queues each run with its directory and environment, and
# `--wait` starts them nproc at a time, longest first by their last times in SUZATARY_TEST_DURATIONS
# (an untimed one first, else in the order queued), keeps the new times there, prints each run's
# output in the order queued, and exits 101 when one failed or ended with no exit code. A member not
# in SUZATARY_GATE_UNITS, when the gate names units, is not queued.
#
#   SUZATARY_TEST_POOL=<dir> cargo test --workspace --config "target.<host>.runner=['scripts/test-units.sh']"
#   SUZATARY_TEST_DURATIONS=<file> scripts/test-units.sh --wait <dir>
set -euo pipefail

if [[ "${1:-}" != --wait ]]; then
  if [[ -n "${CARGO_PKG_NAME:-}" && -n "${SUZATARY_GATE_UNITS:-}" && " $SUZATARY_GATE_UNITS " != *" $CARGO_PKG_NAME "* ]]; then
    echo "test-units: not run: the inputs of $CARGO_PKG_NAME's tests did not move since they passed"
    exit 0
  fi
  pool="$SUZATARY_TEST_POOL"
  # Cargo runs its runner once at a time, so the count names each run in the order queued; the
  # `.cmd`, written last, marks a run queued whole.
  runs=("$pool"/*.cmd)
  [[ -e "${runs[0]}" ]] || runs=()
  run="$pool/$(printf '%05d' "${#runs[@]}")"
  printf '%s\0' "$@" >"$run.argv"
  env -0 >"$run.env"
  pwd >"$run.dir"
  # The times are kept by package and executable, without the hash cargo appends to its name.
  echo "${CARGO_PKG_NAME:-?} $(basename "$1" | sed 's/-[0-9a-f]\{16\}$//')" >"$run.cmd"
  exit 0
fi

pool="$2" durations="${SUZATARY_TEST_DURATIONS:-}" cores="$(nproc)" code=0
running() {
  local pid n=0
  for pid in "$pool"/*.pid; do
    [[ -e "$pid" && ! -e "${pid%.pid}.code" ]] && kill -0 "$(cat "$pid")" 2>/dev/null && n=$((n + 1))
  done
  echo "$n"
}
queued() { for cmd in "$pool"/*.cmd; do [[ ! -e "$cmd" ]] || printf '%s\t%s\n' "$(cat "$cmd")" "${cmd%.cmd}"; done; }
# `sort -s` keeps the order queued among equal times, and every untimed run is `inf`.
mapfile -t order < <(queued | awk -F'\t' 'FILENAME == ARGV[1] { last[$2] = $1; next }
  { print ($1 in last ? last[$1] : "inf") "\t" $2 }' <(cat "$durations" 2>/dev/null) - |
  sort -t$'\t' -k1,1gr -s | cut -f2)

for run in "${order[@]}"; do
  while (($(running) >= cores)); do sleep 0.2; done
  mapfile -d '' -t argv <"$run.argv"
  mapfile -d '' -t environment <"$run.env"
  {
    started=$SECONDS
    (cd "$(cat "$run.dir")" && exec env -i "${environment[@]}" "${argv[@]}") >"$run.out" 2>&1 &&
      echo 0 >"$run.code.part" || echo $? >"$run.code.part"
    echo $((SECONDS - started)) >"$run.time"
    mv "$run.code.part" "$run.code"
  } </dev/null >/dev/null 2>&1 &
  echo "$!" >"$run.pid"
done

while IFS=$'\t' read -r name run; do
  pid="$(cat "$run.pid")"
  while [[ ! -e "$run.code" ]] && kill -0 "$pid" 2>/dev/null; do sleep 1; done
  cat "$run.out"
  if [[ ! -e "$run.code" ]]; then
    echo "test-units: $name ended with no exit code" >&2
    code=101
  elif [[ "$(cat "$run.code")" != 0 ]]; then
    echo "test-units: $name exited $(cat "$run.code")" >&2
    code=101
  fi
done < <(queued)

if [[ -n "$durations" ]]; then
  mkdir -p "$(dirname "$durations")"
  { queued | while IFS=$'\t' read -r name run; do
      [[ ! -e "$run.time" ]] || printf '%s\t%s\n' "$(cat "$run.time")" "$name"
    done
    cat "$durations" 2>/dev/null || true; } | awk -F'\t' '!seen[$2]++' >"$durations.part"
  mv "$durations.part" "$durations"
fi
exit "$code"
