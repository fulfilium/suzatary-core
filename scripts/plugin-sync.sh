#!/usr/bin/env bash
# `suzatary plugin sync`: every `[[plugins]]` source into the cache tier, and every actor's
# proposals filed in the Inbox. Run by suzatary-plugins.service. Binary and components are
# rooted, so a collection cannot take them between build and read.
#
# It ends by removing the health of connections and devices that are gone.
#
# No lock of its own: each plugin store, the Inbox and the health register is written under its
# own lock, and a second run changes nothing.
set -euo pipefail

REPO="${SUZATARY_REPO:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
cd "$REPO"

# shellcheck source=scripts/roots.sh
. scripts/roots.sh

BIN="$(scripts/app-bin.sh)"
PLUGINS="$(nix build "$REPO#suzatary-plugins" -o "$roots/plugins" --print-out-paths)"
scripts/plugin-bundles.sh "$BIN/bin/suzatary" "$roots/"

exec "$BIN/bin/suzatary" plugin sync --components "$PLUGINS" --fetched "$roots/" "$@"
