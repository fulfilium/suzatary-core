#!/usr/bin/env bash
# The production code a change adds or removes, in non-whitespace characters and in lines,
# blank and comment lines excluded. Rust is `app/*/src` up to each file's first `#[cfg(test)]`;
# TypeScript is `web/src` outside `generated/` and `.d.ts`. Informational; the last line is the
# two together, before and after.
#
#   scripts/size.sh [<base>]   the working tree against <base>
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
if [ -n "$(git -C "$root" ls-files --deleted -- app web/src)" ]; then
  echo "size: tracked source is missing from the work tree" >&2
  exit 1
fi

# The tracked files under a path, NUL-separated: a built or vendored copy in the work tree is no
# production code. The archive of the base holds tracked files alone.
files() {
  if [ -e "$1/.git" ]; then git -C "$1" ls-files -z -- "$2"; else (cd "$1" && find "$2" -type f -print0); fi
}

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

then=$(mktemp -d)
trap 'rm -rf "$then"' EXIT
git -C "$root" archive "$base" app web | tar -x -C "$then"

delta() { local d=$(($1 - $2)); [ "$d" -ge 0 ] && echo "+$d" || echo "$d"; }
measure() {
  local now was
  now=$("$1" "$root" | "$2") was=$("$1" "$then" | "$2")
  echo "$now ($(delta "$now" "$was"))"
}
echo "size: rust $(measure rust chars) characters, $(measure rust lines) lines;" \
  "web $(measure web chars) characters, $(measure web lines) lines, of production code against ${base:0:8}"
total() { { rust "$1"; web "$1"; } | lines; }
now=$(total "$root") was=$(total "$then")
echo "source lines without tests: $was -> $now ($(delta "$now" "$was"))"
