#!/usr/bin/env bash
# Everything a unit's start needs from an app tree, built and rooted under one prefix: the one
# list, which the roots run, scripts/deploy.sh and the gate's live half all run.
#
#   scripts/app-builds.sh [--cached] <app> <prefix>
#   scripts/app-builds.sh --held <app>
#
# <app> is the tree's store path. Links: <prefix>src (rooted first), <prefix>bin, <prefix>train (the train's tool, which the data push runs), <prefix>dist,
# <prefix>plugins, and <prefix>shell (the operator's shell as a profile, current generation only).
# --cached: the app, the web bundle and the plugins come from a binary cache (`--max-jobs 0`),
# never a build here (publication.yml fills the cache), and one no cache holds exits 75, no
# verdict; the operator's shell is not made, since `nix develop` builds its environment here and
# no cache carries its unfree package. Each --cached run asks the cache again: Nix otherwise
# remembers a miss for an hour, and a deploy fetches again once the publication run filled it.
# --held: <app> is any flake reference. Exits 0 when the store or a binary cache holds what
# --cached would fetch, and 75 when something would be built; fetches and builds nothing.
set -euo pipefail

# The flake outputs a unit's start needs, each with the name of its link.
outputs=(suzatary:bin suzatary-tooling:train suzatary-web:dist suzatary-plugins:plugins)

if [[ "${1:-}" == --held && "$#" -eq 2 ]]; then
  names=("${outputs[@]%:*}")
  # Quoted: bash 5.2 reads an unquoted `&` in a replacement as the matched text.
  said="$(nix build "${names[@]/#/"$2#"}" --dry-run 2>&1)" || { echo "$said" >&2; exit 1; }
  [[ "$said" != *'will be built'* ]] || exit 75
  exit 0
fi

# Without --cached a failed build is the build's own red. The roots unit runs this file alone from
# the store, never with --cached, so it sources nothing.
missed() { return 1; }
fetched=()
if [[ "${1:-}" == --cached ]]; then
  fetched=(--max-jobs 0)
  # shellcheck source=scripts/nix-out.sh
  . "$(dirname "${BASH_SOURCE[0]}")/nix-out.sh"
  shift
fi
if [[ "$#" -ne 2 ]]; then
  echo "usage: scripts/app-builds.sh [--cached] <app> <prefix> | --held <app>" >&2
  exit 64
fi
app="$1"
at="$2"

mkdir -p "$(dirname "$at")"
nix-store --add-root "${at}src" --indirect -r "$app" >/dev/null
if [[ ! -e "$app/nix/app-input.nix" ]]; then
  echo "app-builds: $app predates deploys by lock: its scripts write under their own code root. Nothing built." >&2
  exit 1
fi
system="$(nix eval --impure --raw --expr builtins.currentSystem)"
for output in "${outputs[@]}"; do
  installable="$app#${output%:*}"
  nix build "$installable" -o "$at${output#*:}" "${fetched[@]}" --print-out-paths || missed "$installable"
done
((${#fetched[@]})) && exit 0
nix develop "$app#devShells.$system.triage" --profile "${at}shell" --command true
# A profile grows a generation per build and roots every one; keep the current.
nix profile wipe-history --profile "${at}shell"
