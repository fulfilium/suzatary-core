#!/usr/bin/env bash
# The production code a change adds or removes, in non-whitespace characters and in lines,
# blank and comment lines excluded. Rust is `app/*/src` up to each file's first `#[cfg(test)]`;
# TypeScript is `web/src` outside `generated/` and `.d.ts`. Informational; the last line is the
# two together, before and after.
#
#   scripts/size.sh [<base>]   HEAD against <base>
#                              (default: its merge-base with origin/master)
set -euo pipefail

root=$(git rev-parse --show-toplevel)
# The default base is where the change forks from master; on GitHub, which has no `origin/master`,
# it is the tip of the pull request's base branch.
base_of() {
  if [ -n "${GITHUB_BASE_REF:-}" ]; then
    git -C "$root" fetch -q --depth=1 origin "$GITHUB_BASE_REF" && git -C "$root" rev-parse FETCH_HEAD
  else
    git -C "$root" merge-base HEAD origin/master
  fi
}
base=${1:-$(base_of)}

files() { (cd "$1" && find "$2" -type f -print0); }

rust() {
  local f t
  while IFS= read -r -d '' f; do
    t=$(grep -n '^#\[cfg(test)\]' "$1/$f" | head -1 | cut -d: -f1 || true)
    if [ -n "$t" ]; then head -n $((t - 1)) "$1/$f"; else cat "$1/$f"; fi
  done < <(files "$1" app | grep -zE '/src/.*\.rs$') |
    { grep -vE '^\s*$|^\s*//' || true; }
}

web() {
  files "$1" web/src | { grep -zE '\.ts$' || true; } | { grep -zvE '\.d\.ts$|/generated/' || true; } |
    (cd "$1" && xargs -0 cat) | { grep -vE '^\s*$|^\s*(//|\*|/\*)' || true; }
}

# Characters without whitespace are the primary figure: no formatter's line width moves them.
lines() { wc -l | tr -d ' '; }
chars() { tr -d '[:space:]' | wc -c | tr -d ' '; }

# Both trees are archives, which hold tracked files alone: a lane of the gate removes from the work
# tree what its steps do not read.
trees=$(mktemp -d)
trap 'rm -rf "$trees"' EXIT
now=$trees/now then=$trees/then
mkdir "$now" "$then"
git -C "$root" archive HEAD app web | tar -x -C "$now"
git -C "$root" archive "$base" app web | tar -x -C "$then"

delta() { local d=$(($1 - $2)); [ "$d" -ge 0 ] && echo "+$d" || echo "$d"; }
measure() {
  local is was
  is=$("$1" "$now" | "$2") was=$("$1" "$then" | "$2")
  echo "$is ($(delta "$is" "$was"))"
}
echo "size: rust $(measure rust chars) characters, $(measure rust lines) lines;" \
  "web $(measure web chars) characters, $(measure web lines) lines, of production code against ${base:0:8}"
total() { { rust "$1"; web "$1"; } | lines; }
is=$(total "$now") was=$(total "$then")
echo "source lines without tests: $was -> $is ($(delta "$is" "$was"))"
