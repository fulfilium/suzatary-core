#!/usr/bin/env bash
# The leak guard over a pull request, run by the maintainer on the box before a merge: each commit
# the pull request adds to master (its files, its message and its author and committer) and the
# pull request's title and description, read by scripts/public-scan.sh against this deployment's
# private terms. Prints where each hit is, never what it holds: `<n>-<commit>: <file>:<line>`
# (`message:<line>` or `identity:<line>` for a commit's text) or `pull-request:
# description:<line>`, the title being line 1.
#
#   scripts/pr-scan.sh [--admit <path>]... <pr>
#
# Run it in a clone of the repository whose pull request it is (`origin`), with the instance file
# that the lists sit beside. `--admit`, taken at a terminal alone, admits a file the scan reads as
# opaque, as public-scan.sh does. Exits as public-scan.sh: 0 clean, 1 a hit, 2 the scan did not run
# whole, and 2 never says the pull request is clean.
set -euo pipefail

usage() {
  echo "usage: scripts/pr-scan.sh [--admit <path>]... <pr>" >&2
  exit 2
}
admits=()
while [[ "${1:-}" == --admit ]]; do
  (($# >= 2)) || usage
  admits+=(--admit "$2")
  shift 2
done
(($# == 1)) && [[ "$1" =~ ^[1-9][0-9]*$ ]] || usage
pr="$1"
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git rev-parse --show-toplevel)" || {
  echo "pr-scan: run it inside a clone of the repository whose pull request it is" >&2
  exit 2
}
head="refs/pr-scan/$pr"
git -C "$repo" fetch --quiet --no-tags origin master "+refs/pull/$pr/head:$head" || {
  echo "pr-scan: could not fetch master and pull request $pr from origin, so nothing is scanned" >&2
  exit 2
}
# The commits master lacks, whatever the branch merged from master on the way.
exec "$scripts/public-scan.sh" "${admits[@]}" "$repo" "origin/master..$head" "$pr"
