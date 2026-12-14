#!/usr/bin/env bash
# The box's gates on core's master: the nightly gate, and the live half of the merge queue's heads.
#
#   nightly [--instance <file>]
#                    the live half, full, on origin/master; a red one files a todo
#   live [--dry] [--watch] [--instance <file>]
#                    core's merge queue polled: the live half of the head the poller names, and a
#                    status `live` on each head; no lock but while it judges (the tool's `live`)
#   admit <pr> <commit>
#                    at a terminal: the maintainer read <pr> at its head <commit>, so `live` may run
#                    a queue head that merges it
#   release          the release of what origin/master holds, cut by the maintainer in a clean
#                    clone of the public repository before a deploy (app/tooling/src/release.rs)
#   core-settings [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]
#                    core's repository settings, set once by the operator at a terminal
#   adopt-signatures device signatures adopted on the fetcher, after a deploy that signs
#
# `--instance <file>` gates the live half against that instance file in place of SUZATARY_INSTANCE
# and the checkout's `instance.toml` link, for a changed file (a key renamed, say). The stores stay
# those of the data tree the file's `data` key names; a directory with no git repository or no
# declared store is refused before anything runs.
#
# Run inside `nix develop .#triage`, from a clean checkout; it never touches the data repository.
#
# Verdicts go to .git/train/gates/, keyed by half and tree, the live half's also by a digest of the
# owner's stores read before the run, and only the train's tool reads or writes them.
#
# Every verb is the tool's (app/tooling).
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
  echo "usage: scripts/train.sh nightly [--instance <file>] | live [--dry] [--watch] [--instance <file>] | admit <pr> <commit> | release | core-settings [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>] | adopt-signatures" >&2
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

# The train's tool, built from this checkout before anything else into its own target under .git,
# so a change to the tool is gated by it; under a test seam, apart, with seams.
case "${1:-}" in
  nightly | live | admit | release | core-settings | adopt-signatures)
    tool="$(git rev-parse --path-format=absolute --git-common-dir)/train/tool" features=()
    if [[ -n "${!SUZATARY_TRAIN_*}" ]]; then tool+=-seams && features=(--features seams); fi
    # Every verb but `nightly` takes no lock, so none builds into the target whose binary a locked
    # train execs.
    [[ "$1" == nightly ]] || tool+=-live
    # The account's cargo home, whatever HOME the train was handed: another registry path makes every
    # dependency dirty, and the next build compiles them all again.
    account="$(getent passwd "$(id -u)" | cut -d: -f6)" || account="$HOME"
    build=(env CARGO_HOME="${CARGO_HOME:-$account/.cargo}" cargo build --quiet --locked -p suzatary-tooling
      --manifest-path "$scripts/../app/Cargo.toml" --target-dir "$tool" "${features[@]}")
    # The nightly builds under the train's lock, so no build reads a checkout a running train is
    # gating; it waits.
    # `-o`: the build is not handed the lock's descriptor, so nothing it leaves behind holds it.
    built=0
    if [[ "$1" == nightly ]]; then
      flock -o -n -E 75 "$state/lock" "${build[@]}" || built=$?
      if ((built == 75)); then
        say "a train is running here: the nightly gate waits for it"
        built=0 && flock -o "$state/lock" "${build[@]}" || built=$?
      fi
      ((built != 75)) \
        || die "another scripts/train.sh is running in this checkout ($(cat "$state/lock.holder" 2>/dev/null)); wait for it to finish."
    else
      "${build[@]}" || built=$?
    fi
    ((built == 0)) || die "the train's tool (app/tooling) did not build (above). Nothing ran."
    tool+=/debug/train
    ;;
esac

case "${1:-}" in
  nightly | live | admit | release | core-settings | adopt-signatures)
    SUZATARY_SCRIPTS="$scripts" exec "$tool" "$@" ;;
  *) usage ;;
esac
