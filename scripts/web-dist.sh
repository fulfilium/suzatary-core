#!/usr/bin/env bash
# The deployed frontend: the pure `.#suzatary-web` derivation, never the checkout's `web/dist`,
# which any dev command overwrites in place.
#
#   scripts/web-dist.sh   print the store path of the built frontend
set -euo pipefail

repo="${SUZATARY_REPO:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
# shellcheck source=scripts/roots.sh
. "$repo/scripts/roots.sh"

linked web-dist "$repo#suzatary-web"
