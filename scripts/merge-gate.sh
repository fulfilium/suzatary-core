#!/usr/bin/env bash
# The merge gate: every step a branch passes before it reaches master. Every step runs even after
# a failure; the gate fails if any step failed. The train's tool runs it (`train merge-gate`,
# app/tooling/src/steps), built from this checkout: the step table, which steps a run or a change
# runs, the lanes, the heavy steps' turns, the kept passes and the report. This file holds the
# steps' commands, which the tool runs in a bash that sourced it, and the launcher at its end.
#
# Two halves, each step in exactly one:
#   tree     a function of the checked-out tree alone; runs with SUZATARY_INSTANCE naming nothing.
#   live     the tests that read the owner's data tree, so on the box only. SUZATARY_INSTANCE names
#            its instance file, and the file's `data` key the data root (SUZATARY_DATA_TREE).
#
# In `nix develop .#triage -c`:
#   scripts/merge-gate.sh               every half
#   scripts/merge-gate.sh --no-live     the tree half (--only-live: the live half)
#   scripts/merge-gate.sh --full ...    every step and every unit, no pass read
#   scripts/merge-gate.sh --nightly ... --full, every zone and the live half's web suite whole
#   scripts/merge-gate.sh --no-live --steps fmt,doc   those steps alone
#   scripts/merge-gate.sh --list        every step: half, reads beside the tree, lane, reads (needs cargo alone)
#   scripts/merge-gate.sh --affected <rev> --no-live --steps a,b
#                                       each of those steps that reads a path HEAD changes from <rev>,
#                                       or reads beside the tree, with the path (needs cargo alone)
#   scripts/merge-gate.sh --unread --no-live --steps a,b
#                                       each tracked path outside app/ that none of those steps reads
#
# SUZATARY_GATE_RUN names a stub run in each step's place; its passes are keyed by its bytes.
#
# Exit 0 green, 1 red, 64 usage, 75 when the gate did not start (too little disk, a key it could
# not name, another gate in this checkout, a tool not on PATH).
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
: "${SUZATARY_WASM:=optimised}"
# shellcheck source=scripts/nix-out.sh
. "$root/scripts/nix-out.sh"

target_dir="${CARGO_TARGET_DIR:-$root/app/target}"

# The manifest goes right after the subcommand, never after a `--`, which would hand it to
# clippy-driver instead of cargo.
# shellcheck disable=SC2329
cargo_app() { cargo "$1" --manifest-path app/Cargo.toml "${@:2}"; }
# The tree's own binary run with these arguments, built once for every step that runs it, with the
# workspace's features (as app-build.sh builds the fixture).
# shellcheck disable=SC2329
tree_app() {
  cargo_app build -q --workspace --bin suzatary && "$target_dir/debug/suzatary" "$@"
}

# `--all-targets` leaves out the `test = false` targets, and beside it cargo drops a `--test
# <name>`, so they are linted in a second run, by name.
# shellcheck disable=SC2329
clippy_all() {
  cargo_app clippy -q --workspace --all-targets "$@" -- -D warnings &&
    cargo_app clippy -q --workspace --test guards --test script-guards --test fence --test plugin "$@" -- -D warnings
}

# Every test executable the tree half runs and the e2e fixture, in one step; `--workspace`
# everywhere, since a `-p` resolves other features and rebuilds wasmtime and the wit crates.
# The cli's tests that need `fixture`, in app-build.sh --fixture's feature set.
fixture_tests=(--test all --features suzatary/fixture --features suzatary-secretary/nothing)
# shellcheck disable=SC2329
build_once() {
  cargo_app test -q --workspace --no-run &&
    cargo_app test -q --workspace --no-run --test guards --test fence --test plugin &&
    cargo_app test -q --workspace --no-run "${fixture_tests[@]}" &&
    scripts/app-build.sh --fixture >/dev/null
}
# The plugin host's fences against hostile components (app/plugin/tests/fence.rs); loopback only.
# shellcheck disable=SC2329
suzatary_fence() {
  { [[ -n "${SUZATARY_FENCE_PLUGINS:-}" ]] || SUZATARY_FENCE_PLUGINS="$(nix_out suzatary-plugin-fence)"; } &&
    export SUZATARY_FENCE_PLUGINS
}
# units_test <step> <cargo test argument>...: the step's executables in the pool, whose last times
# are kept beside the passes, so a train's gate hands them to the runs after it.
# shellcheck disable=SC2329
units_test() {
  local host code=0
  host="$(rustc -vV | sed -n 's/^host: //p')"
  local -x SUZATARY_TEST_POOL SUZATARY_TEST_DURATIONS="$kept_dir/durations/$1"
  SUZATARY_TEST_POOL="$(mktemp -d "$logs/pool.XXXXXX")"
  cargo_app test -q --workspace --no-fail-fast "${@:2}" \
    --config "target.$host.runner=['$root/scripts/test-units.sh']" || code=$?
  "$root/scripts/test-units.sh" --wait "$SUZATARY_TEST_POOL" || code=$?
  return "$code"
}
# Doc tests run apart and whole: rustdoc runs a merged doc test in one process under a runner.
# shellcheck disable=SC2329
rust_test() {
  local code=0
  units_test test --tests || code=$?
  cargo_app test -q --workspace --no-fail-fast --doc || code=$?
  return "$code"
}
# shellcheck disable=SC2329
rust_test_fixture() { units_test test-fixture "${fixture_tests[@]}"; }
# shellcheck disable=SC2329
plugin_check() { tree_app plugin check "$(nix_out suzatary-plugins)/ics"; }
# Exported to the lane's later steps; Nix builds them, outside the cargo lock. The dependency
# builds the store holds are rooted too: no output holds them.
# shellcheck disable=SC1091,SC2329
web_inputs() {
  local deps
  web_outputs || return
  for deps in suzatary-wasm-deps suzatary-wasm-libs suzatary-views-wasm-libs suzatary-model-deps; do nix_held "$deps" >/dev/null || true; done
  . scripts/web-inputs.sh
}
# shellcheck disable=SC2329
web_outputs() {
  local o v outs=()
  for o in ${web_builds[$SUZATARY_WASM]}; do outs+=("${o#*=}"); done
  nix_outs "${outs[@]}" || return
  for o in ${web_builds[$SUZATARY_WASM]}; do
    v="$(nix_out "${o#*=}")" || return
    export "${o%%=*}=$v"
  done
}
# content_digest <dir>: a hash of the names and bytes of the files under <dir>, through links, so
# a rebuild with the same files has the same one though its store path is another.
content_digest() {
  (cd -P "$1" && find -L . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum | sha256sum | cut -d' ' -f1)
}
# One zone on a train (UTC+14, where a test reading the device's zone fails most hours), all nightly.
# shellcheck disable=SC2329
web_units() { if ((nightly)); then scripts/web-test.sh; else SUZATARY_WEB_ZONES=Pacific/Kiritimati scripts/web-test.sh; fi; }
# shellcheck disable=SC2329
e2e_scenes() {
  local scenes=() unit
  for unit in ${SUZATARY_GATE_UNITS:-}; do scenes+=("$(basename "$unit" .test.ts)"); done
  # A kept build-web left no bundle in this checkout.
  [[ ! -e "$logs/build-web.kept" ]] || scripts/build-web.sh >/dev/null || return
  SUZATARY_E2E_DURATIONS="$kept_dir/durations/e2e" scripts/web-e2e.sh "${scenes[@]}"
}
# HEAD's public tree, projected once and exported as SUZATARY_DEPLOY_TREE, which the leak guard
# reads before anything builds it. Unset until the projection succeeds, so a reader after a failed one fails.
# shellcheck disable=SC2329
public_project() {
  unset SUZATARY_DEPLOY_BIN SUZATARY_DEPLOY_TREE
  SUZATARY_DEPLOY_TREE="$(scripts/public-tree.sh --store HEAD)" && export SUZATARY_DEPLOY_TREE
}
# The projected tree (the one `public_project` exported), built as the roots run builds it.
# Exports SUZATARY_DEPLOY_BIN by store path, never `gate-roots/public-bin`, a link every
# checkout's gate moves. Unset until the build succeeds, so a reader after a failed one fails.
# shellcheck disable=SC2329
public_build() {
  local tree="$SUZATARY_DEPLOY_TREE"
  unset SUZATARY_DEPLOY_BIN
  scripts/app-builds.sh "${cached[@]}" "$tree" "$(git rev-parse --path-format=absolute --git-common-dir)/gate-roots/public-" &&
    SUZATARY_DEPLOY_BIN="$(nix build "$tree#suzatary" --no-link "${fetched[@]}" --print-out-paths ||
      missed "$tree#suzatary")/bin/suzatary" &&
    export SUZATARY_DEPLOY_BIN
}
# shellcheck disable=SC2329
public_tree() { public_project && public_build; }
# shellcheck disable=SC2329
nix_web() { nix_out suzatary-web >/dev/null; }
# shellcheck disable=SC2329
nix_module() {
  nix build --no-link ".#checks.$(nix eval --impure --raw --expr builtins.currentSystem).suzatary-module"
  nix build --no-link ".#checks.$(nix eval --impure --raw --expr builtins.currentSystem).suzatary-units"
  nix build --no-link ".#checks.$(nix eval --impure --raw --expr builtins.currentSystem).apk-profile"
  # The publication's two jobs build the train's tool from the flake, so a change that breaks it fails here.
  nix build --no-link .#suzatary-tooling
}
# shellcheck disable=SC2329
deployed_shape() { scripts/deployed-shape.sh "${cached[@]}"; }
# shellcheck disable=SC2329
changelog_entry() {
  local base head=HEAD added
  # The tree read by the release cut's own code: what it refuses, a cut refuses.
  tree_app release dry-cut --tree . || return 1
  base="$(git merge-base HEAD origin/master 2>/dev/null)" ||
    { echo "changelog: skipped: no origin/master to compare with"; return 0; }
  # On master (the nightly), the range is the train since the release before HEAD.
  if [[ "$base" == "$(git rev-parse HEAD)" ]]; then
    base="$(git log --first-parent --skip=1 --format='%H %(trailers:key=Release,valueonly,separator=)' HEAD |
      awk 'NF > 1 && !found { print $1; found = 1 }')"
    [[ -n "$base" ]] || { echo "changelog: skipped: HEAD is origin/master, and no release is before it"; return 0; }
  fi
  # A release commit (`Release:` trailer) folds the fragments, so read the commit before it.
  if [[ -n "$(git log -1 --format='%(trailers:key=Release,valueonly)' HEAD | sed '/^$/d')" ]]; then
    head=HEAD^
  fi
  if ! git diff --quiet "$base" "$head" -- CHANGELOG.md; then
    echo "changelog: only a release writes CHANGELOG.md; put the entry in changelog.d/<branch>.md" >&2
    return 1
  fi
  if git diff --quiet "$base" "$head" -- app/ web/; then
    echo "changelog: no app/ or web/ change since $(git rev-parse --short "$base")"
    return 0
  fi
  added="$(git diff --name-only --diff-filter=A "$base" "$head" -- ':(glob)changelog.d/*.md' | paste -sd' ' -)"
  if [[ -z "$added" ]]; then
    echo "changelog: app/ or web/ changed and no changelog.d/<branch>.md was added (AGENTS.md)" >&2
    return 1
  fi
  echo "changelog: $added rides the change"
}

# The live half's instance file, exported to the command; a step with none skips, naming the path.
# shellcheck disable=SC2329
on_instance() (
  instance="${SUZATARY_INSTANCE:-$root/instance.toml}"
  [[ -f "$instance" ]] || { echo "skipped: no instance file at $instance"; exit 0; }
  SUZATARY_INSTANCE="$instance" "$@"
)
# HEAD's public tree's fixture binary, which publication.yml pushes.
# shellcheck disable=SC2329
public_fixture() {
  local tree
  tree="$(scripts/public-tree.sh --store HEAD)" &&
    SUZATARY_FIXTURE="$(nix build "$tree#suzatary-fixture" "${fetched[@]}" --print-out-paths \
      --out-link "$(git rev-parse --path-format=absolute --git-common-dir)/gate-roots/public-fixture" ||
      missed "$tree#suzatary-fixture")" &&
    export SUZATARY_FIXTURE
}
# shellcheck disable=SC1091,SC2329
web_live() (
  web_outputs && . scripts/web-inputs.sh || exit
  if ((nightly)); then
    scripts/web-test.sh
  else
    SUZATARY_GATE_UNITS="${live_web_units[*]}" web_units
  fi
)
# HEAD's bundle in web/dist, and its fixture in $SUZATARY_FIXTURE.
# shellcheck disable=SC1091,SC2329
live_bundle() {
  web_outputs && . scripts/web-inputs.sh && public_fixture && scripts/build-web.sh >/dev/null
}
# The quiet lane's steps run alone, so nothing else of the gate runs beside their waits.
# shellcheck disable=SC2329
pages_live() (
  instance="${SUZATARY_INSTANCE:-$root/instance.toml}"
  [[ -f "$instance" ]] || { echo "pages-live: the scenes skipped: no instance file at $instance"; exit 0; }
  live_bundle && SUZATARY_E2E_TRACE_REQUESTS=1 SUZATARY_E2E_LIVE="$instance" scripts/web-e2e.sh "${live_scenes[@]}"
)
# The core journeys over a copy of the stores, against HEAD's bundle and binary; a deploy runs them
# at its end instead, against the bundle the units serve.
# shellcheck disable=SC2329
journeys_live() (
  live_bundle && before="$(scripts/before-web.sh)" &&
    SUZATARY_E2E_BEFORE="$before" "$train" journeys
)
# push-dry and public-check run $SUZATARY_DEPLOY_BIN in a subshell, so a missing binary fails the
# step, not the lane. Dry: it commits nothing and reaches no remote.
# shellcheck disable=SC2329
push_dry() (
  "$(nix_out suzatary-tooling)/bin/train" data-push dry --with "${SUZATARY_DEPLOY_BIN:?deploy-build made no binary}"
)
# As a publish checks it, the deployed app the matcher, so no leaking tree lands and none weakens it.
# shellcheck disable=SC2329
public_check() (
  bin="$(scripts/app-bin.sh --deployed)/bin/suzatary" || exit
  SUZATARY_BIN="$bin" \
    scripts/public-tree.sh --check --strict "${SUZATARY_DEPLOY_TREE:?public-project made no tree}"
)

# outputs_now: one tree entry per web-inputs output as it stands, for the steps kept by them.
# shellcheck disable=SC2329
outputs_now() {
  local var dir
  web_outputs >/dev/null || return
  for var in "${!output_at[@]}"; do
    dir="${!var}" && [[ -d "$dir" ]] || return
    printf '100644 blob %s\t%s\n' "$(content_digest "$dir")" "${output_at[$var]}" || return
  done
}

# The target scripts/context.sh shares. SUZATARY_GATE_TOOL names a built tool: the guards' gate in a
# throwaway checkout, which holds no app/.
train="${SUZATARY_GATE_TOOL:-$(git rev-parse --path-format=absolute --git-common-dir)/train/tool-check/debug/train}"

# Sourced by the tool for a step, the gate ends here.
(return 0 2>/dev/null) && return 0

# The steps build and test for the box itself: background work, whoever started the gate.
. "$root/scripts/background.sh"
background "$root/scripts/merge-gate.sh" "$@"
cd "$root" || exit 1
if [[ -z "${SUZATARY_GATE_TOOL:-}" ]]; then
  cargo build --quiet --locked -p suzatary-tooling --manifest-path app/Cargo.toml --target-dir "${train%/debug/train}" ||
    { echo "merge-gate.sh: the train's tool (app/tooling) did not build (above). Not starting." >&2; exit 75; }
fi
exec "$train" merge-gate "$@"
