#!/usr/bin/env bash
# The push of a public store's clone: what the box wrote there committed with its pictures drawn
# again, every commit origin lacks read by door 2 (`public-scan.sh`), then pushed; a range the
# scan refuses is never pushed.
#
#   scripts/roadmap-push.sh <clone> <branch> <directory> [<subject> [<trailer>...]]
#
# The store is <directory> of the clone (`.` where the clone is the store), and the clone follows
# <branch> of its `origin`, as `suzatary instance public` prints them. The push joins
# origin/<branch> and pushes to it.
#
# Without a subject the commit is the box's ordinary writes, under a fixed subject of its own: a
# public commit's message holds nothing a private caller wrote. Commits as a fixed identity, never
# a person's, since door 2 reads each commit's author. Pushes with the credential git already
# holds for the clone's `origin`. The store's upkeep row (`todo keep`) is open while the scan
# refuses, naming each hit's `file:line` (never the word), and the next pass with something to push
# that door 2 does not refuse completes it (a quiet pass runs no app). Exits 1 when the scan refused;
# 2 when something else stopped it, the row's write included.
set -euo pipefail

say() { printf 'roadmap-push: %s\n' "$*" >&2; }
die() {
  say "$1"
  exit "${2:-2}"
}
(($# >= 3)) || die "usage: roadmap-push.sh <clone> <branch> <directory> [<subject> [<trailer>...]]" 64
clone="$1" branch="$2" directory="$3" subject="The box's writes"
(($# < 4)) || subject="$4"
shift $(($# >= 4 ? 4 : 3))
store="$clone/$directory"
upstream="origin/$branch"
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin="${SUZATARY_BIN:-}"
[[ -n "$bin" ]] || bin="$("$scripts/app-bin.sh" --deployed)/bin/suzatary" \
  || die "there is no deployed app to draw the pictures with."
# shellcheck source=public-identity.sh
source "$scripts/public-identity.sh"
export "${public_identity[@]}"
git=(git -C "$clone")
# The same repository, its paths read from the store's directory.
tree=(git -C "$store")

# The paths a push carries: the objects, the pinned lock and the release plan the binary reads
# beside a store (`releases.toml`), and the objects of a dialectic store in `claims/` when the
# directory exists. That store's lock and heads cache stay local, and no picture is drawn for it.
# `.gitignore` is `ignore()`'s.
carried=(objects flake.lock releases.toml claims/objects)

# One pusher at a time per clone: the land and the data push both come here.
exec 9>"$("${git[@]}" rev-parse --path-format=absolute --git-dir)/suzatary-push.lock"
flock 9

draw() {
  "$bin" prodrome draw --store "$store" >/dev/null || die "the store did not draw (above)."
  "${tree[@]}" add -- roadmap.svg roadmap-dark.svg
}

# The store's own `.gitignore`, staged where it changed: a public charter's, and nothing else.
ignore() {
  "${tree[@]}" diff --quiet -- .gitignore && return 0
  case "$(cat "$store/.gitignore")" in
    $'/.heads\n/.lock\n/_site\n/.writes') "${tree[@]}" add -- .gitignore ;;
    *) die "the clone's .gitignore is not a public store's own, so nothing is committed: look at it." ;;
  esac
}

commit() {
  local path
  for path in "${carried[@]}"; do
    [[ ! -e "$store/$path" ]] || "${tree[@]}" add -- "$path"
  done
  ignore
  "${git[@]}" diff --cached --quiet && return 0
  draw
  local message="$subject"
  (($# == 0)) || message+=$'\n\n'"$(printf '%s\n' "$@")"
  "${git[@]}" commit --quiet -m "$message" || die "the clone did not commit (a hook?)."
}

# A join is a door the store does not own, so its heads are recorded under the store's lock
# after it. The record is owed from the merge until it is done: a pass whose record failed leaves
# the merge unfinished or the clone moved to origin's commit, and the next pass records first,
# before it can find nothing to push.
owed="$("${git[@]}" rev-parse --path-format=absolute --git-path suzatary-record-owed)"
record() {
  "$bin" prodrome record --store "$store" >/dev/null \
    || die "the joined store's heads were not recorded (above); the next pass records them."
  rm -f "$owed"
}

# Origin's commits joined in: objects only ever add, so only the pictures can conflict, and the
# draw of the joined store settles them. The merge stops before its commit even with no conflict,
# since git can merge two pictures as text into one that no draw gives, and door 2 reads every
# commit. A clone that is only behind moves to origin's commit and makes none.
join() {
  "${git[@]}" merge-base --is-ancestor "$upstream" HEAD && return 0
  : >"$owed"
  if ! "${git[@]}" merge --quiet --ff --no-commit "$upstream" >/dev/null 2>&1; then
    local here conflicted
    here="$("${tree[@]}" rev-parse --show-prefix)"
    conflicted="$("${git[@]}" diff --name-only --diff-filter=U | grep -vxF -e "${here}roadmap.svg" -e "${here}roadmap-dark.svg" || true)"
    if [[ -n "$conflicted" ]]; then
      "${git[@]}" merge --abort
      die "$upstream conflicts with the clone in $(paste -sd' ' <<<"$conflicted"), which a store never does: look at the clone."
    fi
  fi
  record
  draw
  "${git[@]}" diff --cached --quiet && [[ ! -e "$("${git[@]}" rev-parse --git-path MERGE_HEAD)" ]] && return 0
  "${git[@]}" commit --quiet --no-edit -m "Join $upstream" || die "the join did not commit."
}

json() {
  local text="${1//\\/\\\\}"
  printf '"%s"' "${text//\"/\\\"}"
}

# The row of this store's push on the instance's upkeep chain, by the store it is about.
row="publicpush$(printf '%s' "$store" | sha256sum | cut -c1-8)"
# kept <what was read> <the row's verdict, as JSON>. `doortwo<8 hex>` rows are completed with it.
kept() {
  printf '{"read":%s,"said":{"%s":%s},"cleared":[{"prefix":"doortwo","digits":8}]}\n' "$(json "$1")" "$row" "$2" |
    "$bin" todo keep >&2
}
passed() {
  kept "Door 2 refuses nothing that $store holds." '"holds"' || die "the push's upkeep todo could not be completed (above)."
}
# refused <door 2's stderr>: the range stays unpushed until a person mends the clone, and the
# instance's upkeep chain says where.
refused() {
  local hits upkeep detail
  hits="$(sed -nE 's/^public-scan: [0-9]+-[0-9a-f]{12}: ([^ ]+:[0-9]+)$/\1/p' "$1" | LC_ALL=C sort -u)"
  upkeep="$("$bin" instance get --or-empty upkeep.chain)" || die "door 2 refused, and the upkeep chain could not be read."
  [[ -n "$upkeep" ]] || die "door 2 refused, and the instance names no [upkeep] chain to say so on."
  detail="The clone at \`$clone\` holds commits its origin lacks, and door 2 refused them at $(sed 's/.*/`&`/' <<<"$hits" | paste -sd, - | sed 's/,/, /g'). Nothing is pushed from it until they are mended there."
  kept "" \
    "{\"broken\":{\"body\":\"Door 2 refused the push of a public store's clone.\",\"detail\":$(json "$detail")}}" ||
    die "door 2 refused, and its todo could not be filed (above)."
  die "door 2 refused a commit of $upstream..HEAD (above), so nothing is pushed; todo:$upkeep/$row says where." 1
}

[[ ! -e "$owed" ]] || record
# Read against the local $upstream, so a quiet pass reaches no remote and draws nothing.
if [[ -z "$("${tree[@]}" status --porcelain --untracked-files=all -- "${carried[@]}" .gitignore)" &&
  -z "$("${git[@]}" rev-list "$upstream"..HEAD)" ]]; then
  say "nothing to push"
  exit 0
fi
"${git[@]}" fetch --quiet origin "$branch" || die "the store's origin could not be fetched."
commit "$@"
said="$(mktemp)"
trap 'rm -f "$said"' EXIT
for _ in 1 2 3; do
  join
  [[ "$("${git[@]}" rev-parse HEAD)" != "$("${git[@]}" rev-parse "$upstream")" ]] \
    || { say "nothing to push"; passed; exit 0; }
  code=0
  SUZATARY_BIN="$bin" "$scripts/public-scan.sh" --store "$directory" "$clone" "$upstream"..HEAD 2>"$said" || code=$?
  cat "$said" >&2
  case "$code" in
    0) ;;
    1) refused "$said" ;;
    *) die "door 2 could not read $upstream..HEAD (above), so nothing is pushed." ;;
  esac
  if "${git[@]}" push --quiet origin HEAD:"$branch"; then
    say "pushed $("${git[@]}" rev-parse --short HEAD)"
    passed
    exit 0
  fi
  "${git[@]}" fetch --quiet origin "$branch" || die "the store's origin could not be fetched after a refused push."
done
die "origin moved under three pushes in a row; push again."
