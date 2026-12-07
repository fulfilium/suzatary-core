#!/usr/bin/env bash
# The box's gates on core's master: the nightly gate, and the live half of the merge queue's heads.
#
#   nightly          both halves, full, on origin/master; a red one files a todo
#   live [--dry] [--watch]
#                    core's merge queue polled: the live half of the head the poller names, and a
#                    status `live` on each head; no lock but while it judges (the tool's `live`)
#   live --ruleset [--timeout <minutes>]
#                    the queue's ruleset, for scripts/core-settings.sh
#   admit <pr> <commit>
#                    at a terminal: the maintainer read <pr> at its head <commit>, so `live` may run
#                    a queue head that merges it
#   release          the release of what origin/master holds, cut by the maintainer in a clean
#                    clone of the public repository before a deploy (app/tooling/src/release.rs)
#
# Run inside `nix develop .#triage`, from a clean checkout; it never touches the data repository.
#
# Verdicts go to .git/train/gates/, keyed by half and tree, the live half's also by a digest of the
# owner's stores read before the run, and only the train's tool reads or writes them.
#
# `nightly`, `live`, `admit` and `release` are the tool's; `nightly-report` is its child, under its lock.
#
# Test seams: the SUZATARY_TRAIN_ names of the tool's `TRAIN_READS`; a stub gate's verdicts are
# keyed by its own bytes, so a stub's green is never a real one.
set -euo pipefail
# A train builds and tests for the box itself: all of it is background work, tool and gate included.
. "$(dirname "${BASH_SOURCE[0]}")/background.sh"
background "$0" "$@"

die() {
  printf 'train: %b\n' "$*" >&2
  exit 1
}
say() { printf 'train: %s\n' "$*" >&2; }
usage() {
  echo "usage: scripts/train.sh nightly | live [--dry] [--watch] | live --ruleset [--timeout <minutes>] | admit <pr> <commit> | release" >&2
  exit 64
}

# Before anything: a missing git or flock would read as no checkout or another train.
needs() {
  local tool
  for tool; do
    command -v "$tool" >/dev/null \
      || die "$tool is not on PATH; the .#triage shell (flake.nix) carries every tool this script calls. Nothing ran."
  done
}
needs git flock cargo getent
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git rev-parse --show-toplevel)" || die "not inside a git checkout."
cd "$root"
# In .git, never in the tree.
state="$(git rev-parse --path-format=absolute --git-common-dir)/train"
mkdir -p "$state"

# Sets `app_bin`: SUZATARY_TRAIN_BIN, else the deployed app.
app_bin=""
resolve_app() {
  if [[ -n "${SUZATARY_TRAIN_BIN:-}" ]]; then
    app_bin="$SUZATARY_TRAIN_BIN"
  else
    app_bin="$("$scripts/app-bin.sh" --deployed)/bin/suzatary" \
      || die "there is no deployed app to read the tree with (scripts/deploy.sh <rev> first)."
  fi
}

# A red step's screenshots and server output, `<step>-<commit12>`, beside the logs (merge-gate.sh).
evidence_dir="$state/logs/evidence"
halves=(tree live)

# The failing steps of <commit>'s red halves, from the gate's summary rows, filed once per tree on
# the instance's [upkeep] chain, or on none when it names none.
report_nightly() {
  local commit="$1" h v steps=() logs=() scenes=() step detail id upkeep out
  shift
  for h in "${halves[@]}"; do v="$("$tool" table read "$commit" --half "$h" --full)" || die "the verdict table could not be read (above)."; say "$h half: $v"; done
  (($#)) || { say "the nightly gate passed origin/master ${commit:0:12}"; return 0; }
  for h; do
    # The tool's words, of the whole logs: its files, the steps with a `FAILED` row and the red
    # scenes (`<file>: <scene>`), never an assertion, which can quote the page.
    out="$("$tool" failing "$h" "$commit" --logs)" \
      || die "the logs of the $h half could not be listed (above): no todo names this night's red."
    [[ -z "$out" ]] || mapfile -t -O "${#logs[@]}" logs <<<"$out"
    out="$("$tool" failing "$h" "$commit" --steps)" \
      || die "the failed steps of the $h half could not be read (above): no todo names this night's red."
    [[ -z "$out" ]] || mapfile -t -O "${#steps[@]}" steps <<<"$out"
    out="$("$tool" failing "$h" "$commit" --scenes)" \
      || die "the red scenes of the $h half could not be read (above): no todo names this night's red."
    [[ -z "$out" ]] || mapfile -t -O "${#scenes[@]}" scenes <<<"$out"
  done
  ((${#steps[@]})) || steps=("$@")
  detail="The gate's logs are in ${logs[*]}."
  ((${#scenes[@]} == 0)) || detail+=" The red scenes: $(printf '`%s`, ' "${scenes[@]}" | sed 's/, $//')."
  for step in "${steps[@]}"; do
    [[ ! -d "$evidence_dir/$step-${commit:0:12}" ]] \
      || detail+=" The $step step's screenshots and servers' output are on the box in \`${evidence_dir#"$root/"}/$step-${commit:0:12}\`."
  done
  id="nightly$(git rev-parse --short=8 "$commit^{tree}")"
  resolve_app
  upkeep="$("$app_bin" instance get --or-empty upkeep.chain)" \
    || die "the nightly gate is red (${steps[*]}), and its [upkeep] chain could not be read (above)."
  if [[ -z "$upkeep" ]]; then
    say "red: ${steps[*]}; the instance names no [upkeep] chain, so no todo is filed"
  elif "$app_bin" todo show --chain "$upkeep" "$id" >/dev/null 2>&1; then
    say "red: $id already names this tree's failing steps on $upkeep"
  else
    "$app_bin" todo add --chain "$upkeep" --actor assistant --priority 55 "$id" \
      --body "The nightly gate is red on master ${commit:0:12}: ${steps[*]}." \
      --detail "$detail" \
      --rationale "A step red on master either let a broken change land or no longer reads the data, and every later train inherits it." >&2 \
      || die "the nightly gate is red (${steps[*]}), and the todo naming it could not be filed (above). The logs are in $state/logs/."
    say "red: filed todo:$upkeep/$id for ${steps[*]}"
  fi
  return 1
}

# The train's tool, built from this checkout before anything else into its own target under .git,
# so a change to the tool is gated by it; under a test seam, apart, with seams.
case "${1:-}" in
  nightly | live | admit | release | nightly-report)
    tool="$(git rev-parse --path-format=absolute --git-common-dir)/train/tool" features=()
    if [[ -n "${!SUZATARY_TRAIN_*}" ]]; then tool+=-seams && features=(--features seams); fi
    # `live`, `admit` and `release` take no lock, so they never build into the target whose binary a locked
    # train execs.
    case "$1" in live | admit | release) tool+=-live ;; esac
    # The account's cargo home, whatever HOME the train was handed: another registry path makes every
    # dependency dirty, and the next build compiles them all again.
    account="$(getent passwd "$(id -u)" | cut -d: -f6)" || account="$HOME"
    build=(env CARGO_HOME="${CARGO_HOME:-$account/.cargo}" cargo build --quiet --locked -p suzatary-tooling
      --manifest-path "$scripts/../app/Cargo.toml" --target-dir "$tool" "${features[@]}")
    # A child of the tool runs the tool its parent built. The nightly builds under the train's
    # lock, so no build reads a checkout a running train is gating; it waits.
    # `-o`: the build is not handed the lock's descriptor, so nothing it leaves behind holds it.
    built=0
    if [[ -n "${SUZATARY_LOCK_HOLDER:-}" ]]; then
      :
    elif [[ "$1" == live || "$1" == admit || "$1" == release ]]; then
      "${build[@]}" || built=$?
    else
      flock -o -n -E 75 "$state/lock" "${build[@]}" || built=$?
      if ((built == 75)) && [[ "$1" == nightly ]]; then
        say "a train is running here: the nightly gate waits for it"
        built=0 && flock -o "$state/lock" "${build[@]}" || built=$?
      fi
      ((built != 75)) \
        || die "another scripts/train.sh is running in this checkout ($(cat "$state/lock.holder" 2>/dev/null)); wait for it to finish."
    fi
    ((built == 0)) || die "the train's tool (app/tooling) did not build (above). Nothing ran."
    tool+=/debug/train
    ;;
esac

case "${1:-}" in
  nightly-report)
    [[ -n "${SUZATARY_LOCK_HOLDER:-}" ]] || exec "$tool" locked "$1" -- "$scripts/train.sh" "$@"
    shift && report_nightly "$@"
    ;;
  nightly | live | admit | release) SUZATARY_SCRIPTS="$scripts" exec "$tool" "$@" ;;
  *) usage ;;
esac
