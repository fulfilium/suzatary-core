#!/usr/bin/env bash
# Fetch one GitHub revision by git, as a cloud session's proxy refuses the tarball Nix downloads;
# put its source in the Nix store, and print what a flake.lock says of it, and where it stands:
# narHash, lastModified, store path.
#
#   scripts/fetch-input.sh <owner> <repo> <rev>
set -euo pipefail

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
git init -q --bare "$dir/git"
git -C "$dir/git" fetch -q --depth 1 "https://github.com/$1/$2" "$3"
mkdir "$dir/source"
# `archive`, as GitHub makes the tarball with it: it honours the export attributes, a checkout not.
git -C "$dir/git" archive FETCH_HEAD | tar -x -C "$dir/source"
nar=$(nix hash path "$dir/source")
time=$(git -C "$dir/git" log -1 --format=%ct FETCH_HEAD)
store=$(nix store add --name source "$dir/source")
echo "$nar $time $store"
