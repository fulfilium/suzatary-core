#!/usr/bin/env bash
# Move a library's pin where Nix cannot download it: the new revision in every file that holds the
# old one, its narHash and lastModified in flake.lock as `nix flake lock` writes them, its source in
# the Nix store, and app/Cargo.lock as cargo settles it.
#
#   scripts/pin.sh <library> <rev>
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if [[ $# -ne 2 || ! $2 =~ ^[0-9a-f]{40}$ ]]; then
  echo "usage: scripts/pin.sh <an input of flake.nix> <a commit's 40 hex digits>" >&2
  exit 2
fi
lib=$1 new=$2

node=$(jq -ce --arg lib "$lib" '.nodes[.nodes[.root].inputs[$lib] // empty] | select(.locked.type == "github")' flake.lock) ||
  { echo "pin.sh: flake.lock has no GitHub input $lib" >&2; exit 2; }
read -r owner repo old < <(jq -r '.locked | "\(.owner) \(.repo) \(.rev)"' <<<"$node")
facts=$(scripts/fetch-input.sh "$owner" "$repo" "$new")
read -r nar time store <<<"$facts"

# The one thing here that only Nix can write: a node for an input the library did not have, or whose
# pin moved with the library's. Refused before anything is written.
if jq -e '.flake != false' <<<"$node" >/dev/null &&
  ! jq -e --argjson node "$node" --slurpfile lock flake.lock '($node.inputs // {}) as $ours |
      .nodes as $nodes | (.nodes[.root].inputs // {}) as $theirs | ($theirs | keys) == ($ours | keys) and
      all($ours | to_entries[] | select(.value | type == "string");
        $lock[0].nodes[.value].locked == $nodes[$theirs[.key]].locked)' "$store/flake.lock" >/dev/null; then
  echo "pin.sh: $lib's inputs changed at $new: run \`nix flake lock\` where GitHub's tarballs download" >&2
  exit 1
fi

# The records keep the revision they named; Cargo.lock is cargo's to write, below.
git grep -lzF "$old" -- . ':!memory' ':!CHANGELOG.md' ':!changelog.d' ':!app/Cargo.lock' | xargs -0 sed -i "s/$old/$new/g"

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
jq --arg lib "$lib" --arg nar "$nar" --argjson time "$time" \
  '.nodes[.nodes[.root].inputs[$lib]].locked += {narHash: $nar, lastModified: $time}' flake.lock >"$tmp"
cat "$tmp" >flake.lock

nix develop .#triage -c cargo metadata --manifest-path app/Cargo.toml --format-version 1 >/dev/null
