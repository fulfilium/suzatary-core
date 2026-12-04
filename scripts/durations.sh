#!/usr/bin/env bash
# One record of each part's time in a step, `<name><TAB><ms>` per line, for the runners that start
# the longest first. `weigh <record>` prints `<ms><TAB><line>` for each stdin line led by a name
# (`inf` when the record lacks it); `keep <record> <live>` puts the stdin times before the old ones
# and keeps only the names listed in the file <live>.
set -euo pipefail

case "${1:-}" in
  weigh)
    awk -F'\t' 'FILENAME == ARGV[1] { ms[$1] = $2; next }
      { print ($1 in ms ? ms[$1] : "inf") "\t" $0 }' <(cat "$2" 2>/dev/null || true) -
    ;;
  keep)
    mkdir -p "$(dirname "$2")"
    { cat; cat "$2" 2>/dev/null || true; } |
      awk -F'\t' 'FILENAME == ARGV[1] { live[$0] = 1; next } ($1 in live) && !seen[$1]++' "$3" - >"$2.part"
    mv "$2.part" "$2"
    ;;
  *)
    echo "usage: durations.sh weigh <record> | keep <record> <live>" >&2
    exit 2
    ;;
esac
