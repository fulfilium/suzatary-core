#!/usr/bin/env bash
# Draws one page of the test world as a picture and prints its path: the gallery
# (web/e2e/shots.test.ts) taken for that page at one width and theme, so a session that
# changes what a page draws can read the PNG, change, and draw again.
#
#   scripts/look.sh <page> [phone|wide] [light|dark]     defaults phone, light
#
# <page> is a shot's name in the gallery (an unknown name makes the gallery list them). It
# rebuilds the web bundle and the fixture binary only when their sources moved, and keeps the
# picture in $SUZATARY_LOOK_DIR (default app/target/look), overwritten by the next draw of
# the same page: copy it to keep it.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [[ "${SUZATARY_SHELL:-}" != triage ]]; then
  exec nix develop .#triage -c "$root/scripts/look.sh" "$@"
fi

page="${1:-}"
width="${2:-phone}"
theme="${3:-light}"
if [[ -z "$page" || $# -gt 3 ]]; then
  echo "usage: scripts/look.sh <page> [phone|wide] [light|dark]" >&2
  exit 64
fi
case "$width" in phone | wide) ;; *) echo "look.sh: the width is phone or wide, not '$width'" >&2; exit 64 ;; esac
case "$theme" in light | dark) ;; *) echo "look.sh: the theme is light or dark, not '$theme'" >&2; exit 64 ;; esac

out="${SUZATARY_LOOK_DIR:-$root/app/target/look}"
mkdir -p "$out"
log="$(mktemp "${TMPDIR:-/tmp}/suzatary-look-log.XXXXXX")"

if [[ ! -f web/dist/app.js ]] || [[ -n "$(find web/src web/static -type f -newer web/dist/app.js 2>/dev/null | head -1)" ]]; then
  scripts/build-web.sh >"$log" 2>&1 || { tail -n 40 "$log" >&2; exit 1; }
fi
fixture_bin="$(scripts/app-build.sh --fixture 2>>"$log")" || { tail -n 40 "$log" >&2; exit 1; }

if ! SUZATARY_FIXTURE_BIN="$fixture_bin" SUZATARY_SHOTS="$out" SUZATARY_SHOTS_ONLY="$page" \
  SUZATARY_E2E_SCENES="^shots: $width( cards)?, $theme(, small fixes)?\$" SUZATARY_E2E_SHARDS=1 SUZATARY_E2E_FIXTURES="read proposed planned unrooted split weighted apart stall" scripts/web-e2e.sh shots >>"$log" 2>&1; then
  sed -n '/^✖ failing tests/,/^==> the fixture servers, as this run/p' "$log" >&2
  echo "look.sh: the whole log is $log" >&2
  exit 1
fi

picture="$out/$width-$theme-$page.png"
[[ -f "$picture" ]] || { echo "look.sh: the gallery drew no $picture" >&2; tail -n 40 "$log" >&2; exit 1; }
echo "$picture"
