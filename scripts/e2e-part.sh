#!/usr/bin/env bash
# Part <k> of <n> of the browser suite's files, or those that read the page's clock to bound a task
# (`timed:<k>/<n>`: the same files in each of the n, which `web-e2e.sh` divides by scene), or the core journeys, web/e2e/journeys.test.ts, which run apart on the build a deploy
# ships (`journeys`), or the gallery, web/e2e/shots.test.ts, which is too long for one lane and so
# runs as `gallery:<pattern>`: the scenes whose names match the pattern (`web-e2e.sh` hands it to
# $SUZATARY_E2E_SCENES). One name a line (`list` for web/e2e/list.test.ts). Dealt largest first to the
# lightest part by bytes, so every machine deals the same parts.
#
#   scripts/e2e-part.sh <k>/<n> | timed:<k>/<n> | journeys | gallery:<pattern> [<name>...]   from the repository's root; 64 on a bad part
set -euo pipefail

part="${1:-}"
if [[ "$part" != journeys && "$part" != gallery:?* ]] && { [[ ! "$part" =~ ^(timed:)?([1-9][0-9]*)/([1-9][0-9]*)$ ]] || ((BASH_REMATCH[2] > BASH_REMATCH[3])); }; then
  echo "e2e-part.sh: a part is <k>/<n> or timed:<k>/<n> with 1 <= k <= n, journeys or gallery:<pattern>, not '$part'" >&2
  exit 64
fi
shift
names=("$@")
if ((${#names[@]} == 0)); then
  for file in web/e2e/*.test.ts; do names+=("$(basename "$file" .test.ts)"); done
fi
untimed=()
for name in "${names[@]}"; do
  if [[ "$name" == journeys ]]; then
    [[ "$part" != journeys ]] || echo "$name"
  elif [[ "$name" == shots ]]; then
    [[ "$part" != gallery:* ]] || echo "$name"
  elif grep -qF 'performance.now()' "web/e2e/$name.test.ts"; then
    [[ "$part" != timed:* ]] || echo "$name"
  else
    untimed+=("$name")
  fi
done
[[ "$part" != timed:* && "$part" != journeys && "$part" != gallery:* ]] || exit 0
[[ "$part" =~ ^([1-9][0-9]*)/([1-9][0-9]*)$ ]]
k="${BASH_REMATCH[1]}" n="${BASH_REMATCH[2]}"
for name in "${untimed[@]}"; do echo "$(wc -c <"web/e2e/$name.test.ts") $name"; done |
  LC_ALL=C sort -k1,1rn -k2,2 |
  awk -v k="$k" -v n="$n" '{
    least = 1
    for (i = 2; i <= n; i++) if (load[i] + 0 < load[least] + 0) least = i
    load[least] += $1
    if (least == k) print $2
  }'
