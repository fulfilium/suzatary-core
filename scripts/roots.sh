# shellcheck shell=bash
# Sourced. `$roots`: the directory of links that keep what a script built from the store's
# collection. The units' module sets SUZATARY_ROOTS; without it the links go to `roots-dev`, so a
# dev checkout cannot repoint what the units run.
roots="${SUZATARY_ROOTS:-${XDG_STATE_HOME:-$HOME/.local/state}/suzatary/roots-dev}"
mkdir -p "$roots"

# linked <name> <nix build argument>...: builds, links the output as `$roots/<name>` and prints
# its store path alone; stderr says whether it was built, and how long that took.
# A link, not --no-link: the daemon collects when the disk is short, between a build and its use.
linked() {
  local link="$roots/$1" before start out elapsed status=built
  shift
  before="$(readlink -f "$link" 2>/dev/null || true)"
  start="$(date +%s.%N)"
  out="$(nix build "$@" -o "$link" --print-out-paths)" || return
  elapsed="$(awk -v s="$start" -v e="$(date +%s.%N)" 'BEGIN { printf "%.1f", e - s }')"
  [[ "$before" != "$out" ]] || status=resolved
  printf '%s: %s in %ss\n' "$(basename "$0" .sh)" "$status" "$elapsed" >&2
  printf '%s\n' "$out"
}
