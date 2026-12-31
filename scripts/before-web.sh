#!/usr/bin/env bash
# The newest release's web bundle: `.#suzatary-web` at the newest `v<version>` tag on origin,
# built by Nix and kept as a root in the git directory, so a second ask builds nothing. Journey 6 of
# web/e2e/journeys.test.ts loads it where `SUZATARY_E2E_BEFORE` names no bundle, and gate-store.yml
# keeps a copy for the journeys lane. A deploy names the bundle the box served until the move, which
# can be of an older release than the newest tag.
#
#   scripts/before-web.sh          the bundle's store path
#   scripts/before-web.sh --tag    the tag alone
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

tag="$(git ls-remote --tags --refs --sort=-v:refname origin 'v*' | sed -n '1s|.*refs/tags/||p')"
[[ -n "$tag" ]] || { echo "before-web.sh: origin holds no v* tag" >&2; exit 1; }
if [[ "${1:-}" == --tag ]]; then
  echo "$tag"
  exit 0
fi
# A shallow fetch into a whole clone cuts its history off at the tag.
depth=()
[[ "$(git rev-parse --is-shallow-repository)" != true ]] || depth=(--depth=1)
git fetch --quiet "${depth[@]}" origin "refs/tags/$tag:refs/tags/$tag"
rev="$(git rev-parse "$tag^{commit}")"
nix build --print-out-paths --out-link "$(git rev-parse --absolute-git-dir)/before-web" \
  "git+file://$PWD?rev=$rev&shallow=1#suzatary-web"
