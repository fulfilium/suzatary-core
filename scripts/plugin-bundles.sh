#!/usr/bin/env bash
# Each bundle of the public plugins repository that the instance names, fetched from the binary
# cache and rooted at `<prefix>plugin-<name>`, which holds the bundle as `<bundle>/`, where `suzatary plugin` reads it (`--fetched
# <prefix>`). `--max-jobs 0`: the box compiles no plugin, and a bundle no cache holds fails here.
#
#   scripts/plugin-bundles.sh <suzatary> <prefix> [<instance>]
#
# `nix build` runs from `/`: inside a store-path flake source it roots that source, not the bundle.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
  echo "usage: scripts/plugin-bundles.sh <suzatary> <prefix> [<instance>]" >&2
  exit 64
fi
bin="$1" prefix="$2"
fetches="$("$bin" ${3:+--instance "$3"} plugin fetches)"
mkdir -p "${prefix%/*}"
while read -r link output; do
  [[ -n "$link" ]] || continue
  (cd / && nix build "$output" --max-jobs 0 -o "$prefix$link" --print-out-paths >/dev/null)
done <<<"$fetches"
