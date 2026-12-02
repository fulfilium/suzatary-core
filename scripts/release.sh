#!/usr/bin/env bash
# The release of what origin/master holds, cut by the maintainer on the box before a deploy.
#
#   scripts/release.sh
#
# In order, each step skipped where the repository it writes already holds its result, so running
# it again repairs a release cut short:
#   1. origin/master's newest release (a `Release:` trailer) is recorded on the roadmap if it is not.
#   2. The pull requests merged since the last release are read from GitHub: each commit of
#      master's first-parent chain after the newest one that moved app/release.toml, matched to the
#      pull request whose merge commit it is. Their `Completes:` and `Advances:` lines name todos,
#      each placed on the roadmap or the deployment's upkeep chain; an id found in neither stops it.
#   3. `suzatary release cut` folds changelog.d/ into CHANGELOG.md and writes app/release.toml on
#      origin/master, committed as `release: <version>` and tagged `v<version>`, both pushed to
#      origin in one atomic push that origin refuses if master moved.
#   4. Each `Completes:` todo is recorded done where it is found (an upkeep one with its pull
#      request in the note, a roadmap one with the release alone), the roadmap's pin is moved to the
#      release, and one roadmap commit names it in `Shipped:` and the advanced roadmap todos in
#      `Advances:`, read by door 2 and pushed (scripts/roadmap-push.sh).
#
# The release commit and the tag carry the fixed public identity (scripts/public-identity.sh), and
# scripts/public-scan.sh reads the commit and the tag before the push: a hit stops the release.
# The release commit names roadmap todos alone. Run inside `nix develop .#triage`, in a clean clone
# of the public repository (`origin`), with the instance that mounts the roadmap; `gh` logged in.
# Test seams, read by the train's guards too: SUZATARY_TRAIN_BIN (the app), SUZATARY_TRAIN_PIN
# (moves the roadmap's pin: `<clone> <rev>`) and SUZATARY_TRAIN_GH (gh).
set -euo pipefail

die() {
  printf 'release: %b\n' "$*" >&2
  exit 1
}
say() { printf 'release: %s\n' "$*" >&2; }
(($# == 0)) || die "usage: scripts/release.sh"
gh="${SUZATARY_TRAIN_GH:-gh}"
for tool in git flock "$gh"; do
  command -v "$tool" >/dev/null || die "$tool is not on PATH; run it inside nix develop .#triage. Nothing ran."
done
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=public-identity.sh
source "$scripts/public-identity.sh"
root="$(git rev-parse --show-toplevel)" || die "run it inside a clone of the public repository."
cd "$root"
[[ -z "$(git status --porcelain)" ]] \
  || die "the clone has changes, and a release commits what origin/master holds: commit or stash them first:\n$(git status --short)"
# As configured, before any `insteadOf` rewrites it.
url="$(git config --get remote.origin.url)" || die "the clone has no origin."
[[ "$url" =~ github\.com[:/]([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)$ ]] \
  || die "origin ($url) is not a GitHub repository, so no pull request can be read."
slug="${BASH_REMATCH[1]%.git}"
git fetch --quiet --tags origin master || die "origin could not be fetched."
scratch="$(mktemp -d)"
return_to="$(git symbolic-ref --quiet --short HEAD || git rev-parse HEAD)"
trap 'rm -rf "$scratch"; git checkout --quiet "$return_to" 2>/dev/null || true' EXIT

# The app of origin/master, which cuts and records.
master="$(git rev-parse origin/master)"
if [[ -n "${SUZATARY_TRAIN_BIN:-}" ]]; then
  bin="$SUZATARY_TRAIN_BIN"
elif out="$(SUZATARY_APP_REV="$master" "$scripts/app-bin.sh")"; then
  bin="$out/bin/suzatary"
else
  say "no cache holds ${master:0:12}'s app: the deployed one runs in its place"
  bin="$("$scripts/app-bin.sh" --deployed)/bin/suzatary" || die "there is no deployed app either (scripts/deploy.sh <rev> first)."
fi
roadmap="$("$bin" release store)" || die "the deployment's plan store could not be found (above)."
[[ -n "$roadmap" ]] || die "the deployment mounts no roadmap, so no release is cut."
git -C "$roadmap" fetch --quiet origin master || die "the roadmap's origin could not be fetched."

trailer_of() { git log -1 --format="%(trailers:key=$2,valueonly,separator= )" "$1" | sed '/^$/d'; }

# Whether a commit of the roadmap at <ref> names <rev> in its `Shipped:` trailer (awk reads to the
# end, so git log never dies of a closed pipe).
shipped() {
  git -C "$roadmap" log --format='%(trailers:key=Shipped,valueonly,separator=%x2C)' "$2" \
    | awk -v rev="$1" '$0 == rev { f = 1 } END { exit !f }'
}

# The newest commit of <rev>'s first-parent chain that moved app/release.toml: the last release.
released_at() {
  git log --first-parent -1 --format=%H "$1" -- app/release.toml
}

# merged <from> <to>: `<pr> <Completes|Advances> <todo>` for each todo a pull request merged on the
# first-parent chain from..to names, in order. A word that is no todo id stops the release.
merged() {
  local commit n body line word words=()
  for commit in $(git rev-list --first-parent --reverse "$1..$2"); do
    n="$("$gh" api "repos/$slug/commits/$commit/pulls" --jq ".[] | select(.merge_commit_sha == \"$commit\") | .number")" \
      || die "GitHub could not say which pull request merged ${commit:0:12} (above). Nothing is released."
    if [[ -z "$n" ]]; then
      say "${commit:0:12} is the merge of no pull request, so it completes nothing"
      continue
    fi
    body="$("$gh" api "repos/$slug/pulls/$n" --jq '.body // ""')" \
      || die "GitHub could not give #$n's description (above). Nothing is released."
    while IFS= read -r line; do
      line="${line%$'\r'}"
      [[ "$line" =~ ^[[:space:]]*(Completes|Advances):[[:space:]]*(.*)$ ]] || continue
      local kind="${BASH_REMATCH[1]}"
      IFS=$' \t,' read -r -a words <<<"${BASH_REMATCH[2]}"
      for word in "${words[@]}"; do
        [[ -n "$word" ]] || continue
        [[ "$word" =~ ^[a-z0-9_-]+$ ]] \
          || die "#$n's $kind: line names \"$word\", which is not a todo id: mend its description, then release again. Nothing is released."
        echo "$n $kind $word"
      done
    done <<<"$body"
  done
}

# The ids of <kind> in a merged file, each once, in order.
ids() { awk -v kind="$2" '$2 == kind && !seen[$3]++ { print $3 }' "$1"; }

# Each id on the roadmap at <store>, one a line; an id found nowhere stops the release.
on_roadmap() {
  local store="$1" placed
  shift
  (($#)) || return 0
  placed="$("$bin" release known --store "$store" "$@")" \
    || die "a Completes: or Advances: todo is on neither the roadmap nor the upkeep chain (above). Nothing is released."
  awk '$1 == "roadmap" { print $2 }' <<<"$placed"
}

pin() {
  if [[ -n "${SUZATARY_TRAIN_PIN:-}" ]]; then
    "$SUZATARY_TRAIN_PIN" "$roadmap" "$1"
  else
    (cd "$roadmap" && nix flake lock --update-input suzatary)
  fi || die "the roadmap's pin could not be moved (above)."
  grep -q "\"rev\": \"$1\"" "$roadmap/flake.lock" \
    || die "the roadmap's flake.lock does not pin ${1:0:12}: master moved since, so run scripts/release.sh again."
}

# The release at <rev> recorded on the roadmap, where it is not yet.
record() {
  local rev="$1" version base todos=() notes=() n kind todo advances
  version="$(trailer_of "$rev" Release)"
  shipped "$rev" origin/master && return 0
  if ! shipped "$rev" HEAD; then
    base="$(released_at "$rev^")"
    merged "$base" "$rev^" >"$scratch/recorded"
    while read -r n kind todo; do
      [[ "$kind" == Completes ]] || continue
      todos+=("$todo")
      notes+=(--note "$todo=PR #$n, $version")
    done <"$scratch/recorded"
    if ((${#todos[@]})); then
      "$bin" release complete --release "$version" "${todos[@]}" "${notes[@]}" >&2 \
        || die "the todos $version completed are not all recorded done (above): run scripts/release.sh again."
    fi
    pin "$rev"
  fi
  advances="$(trailer_of "$rev" Advances)"
  SUZATARY_BIN="$bin" "$scripts/roadmap-push.sh" "$roadmap" "Ship $version" \
    "Release: $version" "Shipped: $rev" ${advances:+"Advances: $advances"} >&2 \
    || die "$version is recorded in the roadmap's clone and not pushed (above): run scripts/release.sh again."
  printf 'recorded: %s on the roadmap\n' "$version"
}

newest="$(git log --first-parent --format='%H %(trailers:key=Release,valueonly,separator=)' origin/master \
  | awk 'NF > 1 && !found { print $1; found = 1 }')"
[[ -z "$newest" ]] || record "$newest"

base="$(released_at origin/master)"
[[ -n "$base" ]] || die "origin/master holds no app/release.toml, so it has no last release."
if [[ "$base" == "$master" ]]; then
  printf 'nothing to release: origin/master %s is the release %s\n' "${master:0:12}" \
    "$(sed -n 's/^version = "\(.*\)"$/\1/p' app/release.toml)"
  exit 0
fi
merged "$base" "$master" >"$scratch/merged"
mapfile -t completes < <(ids "$scratch/merged" Completes)
mapfile -t advances < <(ids "$scratch/merged" Advances)

# The cut reads the roadmap as its origin publishes it now, written out, and names that commit.
tasks="$(git -C "$roadmap" rev-parse --verify origin/master)"
mkdir -p "$scratch/roadmap"
git -C "$roadmap" archive "$tasks" | tar -x -C "$scratch/roadmap" || die "the roadmap at ${tasks:0:12} could not be written out."
# Into files, not a substitution: a refusal must stop this shell.
on_roadmap "$scratch/roadmap" "${completes[@]}" >"$scratch/public"
on_roadmap "$scratch/roadmap" "${advances[@]}" >"$scratch/advanced"
mapfile -t public <"$scratch/public"
mapfile -t public_advances <"$scratch/advanced"

git checkout --quiet --detach "$master"
last="$(sed -n 's/^version = "\(.*\)"$/\1/p' app/release.toml)"
[[ -n "$last" ]] || die "app/release.toml at ${master:0:12} names no version."
args=(--last "$last")
for todo in "${public[@]}"; do args+=(--completes "$todo"); done
out="$("$bin" release cut --tree "$root" --store "$scratch/roadmap" "${args[@]}")" \
  || die "the release could not be cut (above). Nothing is released."
version="$(sed -n 's/.*"version":"\([^"]*\)".*/\1/p' <<<"$out")"
[[ -n "$version" ]] || die "suzatary release cut printed no version: $out"
! git ls-remote --exit-code --tags origin "refs/tags/v$version" >/dev/null \
  || die "origin has v$version already, a tag no release on master names: move or delete it, then release again. Nothing is released."
git add -- CHANGELOG.md app/release.toml && git rm -rq --cached --ignore-unmatch -- changelog.d
trailers=("Release: $version")
((${#public[@]} == 0)) || trailers+=("Completes: ${public[*]}")
((${#public_advances[@]} == 0)) || trailers+=("Advances: ${public_advances[*]}")
trailers+=("Tasks: $tasks")
# Both objects carry the public identity alone, whatever the machine's git configuration holds.
env "${public_identity[@]}" git -c commit.gpgSign=false commit --quiet -m "release: $version" \
  -m "$(printf '%s\n' "${trailers[@]}")" \
  || die "the release $version did not commit (a hook?). Nothing is released."
env "${public_identity[@]}" git -c tag.gpgSign=false tag --force --annotate --message "Suzatary $version" "v$version" HEAD >/dev/null
# The release commit (files, message, identity) and the tag's text, as a pull request's commits are.
SUZATARY_BIN="$bin" "$scripts/public-scan.sh" --tag "v$version" "$root" "$master..HEAD" >&2 || {
  git tag --delete "v$version" >/dev/null
  die "the leak guard did not clear the release $version (above: a hit, or a scan that did not run whole). Nothing is released."
}
if ! git push --quiet --atomic origin HEAD:refs/heads/master "refs/tags/v$version"; then
  git tag --delete "v$version" >/dev/null
  die "origin refused master and v$version (did master move?): run scripts/release.sh again. Nothing is released."
fi
released="$(git rev-parse HEAD)"
git fetch --quiet origin master
printf 'released: %s, master is %s, tagged v%s\n' "$version" "$released" "$version"
record "$released"
printf 'next, by the maintainer, now: the deploy waits for the publication run to fill the binary cache, and builds none of the app\n  scripts/deploy.sh %s\n' "$released"
