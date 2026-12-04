#!/usr/bin/env bash
# The one record of how long each part of a step took, for the runners that deal their parts out
# longest first (`test-units.sh`, `web-e2e.sh`). A record is a file of `<name><TAB><milliseconds>`
# lines, one per part. `weigh` reads it; `keep` writes it, and drops a part that no longer exists.
#
#   durations.sh weigh <record>          names (and any fields after a TAB) on stdin
#       prints `<ms><TAB><name>[<TAB>fields]` per line, `inf` for a name the record lacks
#   durations.sh keep <record> <live>    new `<name><TAB><ms>` lines on stdin; <live> lists every
#       name that exists now. The record becomes the new times, then the old ones, of live names.
set -euo pipefail

case "${1:-}" in
  weigh)
    awk -F'\t' 'FILENAME == ARGV[1] { ms[$1] = $2; next }
      { print ($1 in ms ? ms[$1] : "inf") "\t" $0 }' <(cat "$2" 2>/dev/null || true) -
    ;;
  keep)
    record="$2"
    mkdir -p "$(dirname "$record")"
    { cat; cat "$record" 2>/dev/null || true; } |
      awk -F'\t' 'FILENAME == ARGV[1] { live[$0] = 1; next } ($1 in live) && !seen[$1]++' "$3" - \
        >"$record.part"
    mv "$record.part" "$record"
    ;;
  *)
    echo "usage: durations.sh weigh <record> | keep <record> <live>" >&2
    exit 2
    ;;
esac
