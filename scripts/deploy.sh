#!/usr/bin/env bash
# A deploy is a commit to the user repository moving its flake.lock, which the units run. This
# script is the one thing that moves it: it builds the train's tool from this checkout and runs
# `train deploy` (app/tooling/src/deploy.rs), which holds the steps, the refusals and the waits.
#
#   scripts/deploy.sh <rev>                     pin the app at <rev> (full id: a first-parent commit of the input's branch, or the one whose `Source:` trailer names it)
#   scripts/deploy.sh <rev> --ref <branch>      the same on another branch of the input; the pin carries ?ref=<branch>
#   scripts/deploy.sh <rev> --instance <file>   also commit <file> over the served instance, so config and code land and revert as one
#   scripts/deploy.sh <rev> --flake <file>      also commit <file> as the user repository's flake.nix; <rev> resolves in its input
#
# TERM, HUP and INT exit non-zero, so the deploy is reverted or recorded as any failure. After a
# SIGKILL, `git -C <user repository> log -1` says where it stopped, and the timers and the watcher
# it paused stay stopped: `systemctl --user start` the units its "paused" line names.
#
# Environment (seconds unless named):
#   SUZATARY_APP_URL                 where /api/about answers; default: `app_url` in suzatary-web's instance
#   SUZATARY_DEPLOY_INTERVAL         between two looks of a wait (5; the restarted units' 3)
#   SUZATARY_DEPLOY_ROOTS_TIMEOUT    the roots run (600); the fetch and the shell have no timeout
#   SUZATARY_DEPLOY_UNITS_TIMEOUT    the restarted units to run the new app (600)
#   SUZATARY_DEPLOY_RUNS_TIMEOUT     the runs under way of another app to end before the move (1800)
#   SUZATARY_DEPLOY_CACHE_TIMEOUT    the publication run filling the binary cache (3600)
#   SUZATARY_DEPLOY_CACHE_APPEAR     such a run to appear (120); past either the deploy moves nothing
#   SUZATARY_DEPLOY_CACHE_POLL       between two questions about that run (10)
#   SUZATARY_DEPLOY_FETCH_RETRY      between two fetches after the run succeeded (20)
#   SUZATARY_DEPLOY_FETCH_BOUND      those fetches, until the daemon forgets the first miss (300)
#   SUZATARY_DEPLOY_PUBLICATIONS     owner/name whose publication runs are asked; default: the input's github.com URL
#   SUZATARY_DEPLOY_JOURNEYS         the core journeys once the units run the new app (480; past it the run is out of time and reverts), or off for a rehearsal
#   SUZATARY_DEPLOY_REVERT_TIMEOUT   the revert's relink (600), its own bound so a failed forward wait never shortens it
#   SUZATARY_DEPLOY_TOOL             a built `train` to run in place of the one this checkout builds
#   XDG_RUNTIME_DIR                  required: `systemctl --user` answers EMPTY without it
set -euo pipefail
# The deploy fetches and checks the next app while the units serve the last one: background work.
. "$(dirname "${BASH_SOURCE[0]}")/background.sh"
background "$0" "$@"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tool="${SUZATARY_DEPLOY_TOOL:-}"
if [[ -z "$tool" ]]; then
  # Built by Nix, rooted under .git: the box has no cargo outside .#triage, and the publication
  # run puts this output in the binary cache.
  out="$(nix build "$root#suzatary-tooling" --print-out-paths \
    --out-link "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)/train/deploy-tool")" ||
    { echo "deploy: the train's tool (.#suzatary-tooling) did not build (above). Nothing moved." >&2; exit 1; }
  tool="$out/bin/train"
fi
SUZATARY_SCRIPTS="$root/scripts" exec "$tool" deploy "$@"
