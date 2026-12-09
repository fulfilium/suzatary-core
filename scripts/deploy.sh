#!/usr/bin/env bash
# A deploy is a commit to the user repository moving its flake.lock, which the units run. This
# script is the one thing that moves it.
#
#   scripts/deploy.sh <rev>                     pin the app at <rev> (full id: a first-parent commit of the input's branch, or the one whose `Source:` trailer names it)
#   scripts/deploy.sh <rev> --ref <branch>      the same on another branch of the input; the pin carries ?ref=<branch>
#   scripts/deploy.sh <rev> --instance <file>   also commit <file> over the served instance, so config and code land and revert as one
#   scripts/deploy.sh <rev> --flake <file>      also commit <file> as the user repository's flake.nix; <rev> resolves in its input
#
# Only the branch's first-parent chain went through a gate. A carried instance is read once; the
# move refuses if the live instance was committed again while the build ran.
#
# It compiles none of the app. It fetches every output a unit start needs (scripts/app-builds.sh
# --cached, rooted under `deploy-`) from the binary cache publication.yml fills; where the cache
# lacks one, it waits, bounded, for that commit's publication run, asked through `gh`, which alone
# tells a run under way from a failed one, and fetches again. A failed, missing or unfinished run
# moves nothing and is named. Then it runs the live half: <rev>'s own
# `merge-gate.sh --only-live --full` under SUZATARY_GATE_BUILDS=cache, in <rev>'s own `.#triage`
# shell, in a worktree of the deploy's mirror at exactly the commit the lock will name, against the
# stores the units serve. A red live half, or one that gives no verdict, moves nothing, and the
# deploy says which. Then app-builds.sh makes the operator's shell, which no cache carries. A live
# instance the new binary refuses to `verify`, or a plugin bundle it does not admit by the digests
# the instance pins (scripts/plugin-bundles.sh fetches those of the plugins repository, rooted under `admit-`), moves
# nothing. The previous app stays rooted under
# `previous-` until success. The `deploy-` and `admit-` links are removed before the first fetch and after success.
#
# The lock is committed through the deploy's own index under safe-push's push lock, then checked
# out, so suzatary-roots.path only ever sees a committed state. If the units do not move to the
# new app, a `Revert "Deploy <rev>"` commit undoes it. Both commits are pushed last.
#
# TERM, HUP and INT exit non-zero, so the deploy is reverted or recorded as any failure. After a
# SIGKILL, `git -C <user repository> log -1` says where it stopped.
#
# Wait on the roots run's start time, not `Result` alone: a `Result=success` can be left over
# from the previous run. Only a run started at or after the commit, finished with success and
# linking the locked app, lets the units restart.
#
# It try-restarts every unit in suzatary-app.target's ConsistsOf; a stopped one stays down. A
# timer's oneshot reads the lock at each start. No run of one app overlaps a unit of the other:
# before the move it waits for each run of another app to end, stops every timer and the mail
# watcher (which starts the triage), looks once more, and starts them again before any push,
# however it ends; it then prints each one's state and ends non-zero if one is not running. A kill
# it cannot catch (SIGKILL) leaves them stopped: `systemctl --user start` the units its "paused"
# line names.
#
# A bound is the seconds a wait slept between its looks, plus the limit of a look that ran it out.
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
#   SUZATARY_DEPLOY_REVERT_TIMEOUT   the revert's relink (600), its own bound so a failed forward wait never shortens it
#   XDG_RUNTIME_DIR                  required: `systemctl --user` answers EMPTY without it
set -euo pipefail
# The deploy fetches and checks the next app while the units serve the last one: background work.
. "$(dirname "${BASH_SOURCE[0]}")/background.sh"
background "$0" "$@"

cache_timeout="${SUZATARY_DEPLOY_CACHE_TIMEOUT:-3600}"
cache_appear="${SUZATARY_DEPLOY_CACHE_APPEAR:-120}"
cache_poll="${SUZATARY_DEPLOY_CACHE_POLL:-10}"
fetch_retry="${SUZATARY_DEPLOY_FETCH_RETRY:-20}"
fetch_bound="${SUZATARY_DEPLOY_FETCH_BOUND:-300}"
roots_timeout="${SUZATARY_DEPLOY_ROOTS_TIMEOUT:-600}"
units_timeout="${SUZATARY_DEPLOY_UNITS_TIMEOUT:-600}"
runs_timeout="${SUZATARY_DEPLOY_RUNS_TIMEOUT:-1800}"
revert_timeout="${SUZATARY_DEPLOY_REVERT_TIMEOUT:-600}"
interval="${SUZATARY_DEPLOY_INTERVAL:-5}"
units_interval="${SUZATARY_DEPLOY_INTERVAL:-3}"

trap 'exit 143' TERM
trap 'exit 129' HUP
trap 'exit 130' INT

die() {
  printf 'deploy: %b\n' "$*" >&2
  exit 1
}
say() { printf 'deploy: %s\n' "$*" >&2; }
# again <bound> <interval>: false once the wait's `slept` reached <bound>; else sleeps <interval>
# and adds it to `slept`, which each wait declares, at 0, as its own.
again() {
  ((slept < $1)) || return 1
  sleep "$2"
  slept=$((slept + $2))
}
usage() {
  echo "usage: scripts/deploy.sh <rev> [--instance <file>] [--flake <file>] [--ref <branch>]   (rev: a full 40-character commit id)" >&2
  exit 64
}

(($#)) && [[ "$1" =~ ^[0-9a-f]{40}$ ]] || usage
rev="$1"
shift
carried="" carried_flake="" ref=""
while (($#)); do
  (($# >= 2)) || usage
  case "$1" in
    --instance) [[ -z "$carried" ]] || usage; carried="$2" ;;
    --flake) [[ -z "$carried_flake" ]] || usage; carried_flake="$2" ;;
    --ref) [[ -z "$ref" && -n "$2" ]] || usage; ref="$2" ;;
    *) usage ;;
  esac
  shift 2
done
say "bounds: the binary cache ${cache_timeout}s, each of three looks for a run of another app ${runs_timeout}s, the roots run ${roots_timeout}s, the restarted units ${units_timeout}s, a revert's relink ${revert_timeout}s; the fetch has none"
# Removed on every exit, signals included.
scratch="$(mktemp -d)"
beside="" live_tree=""
cleanup() {
  rm -rf "$scratch"
  [[ -z "$beside" ]] || rm -f "$beside"
  [[ -z "$live_tree" ]] || git -C "$mirror" worktree remove --force "$live_tree" 2>/dev/null || true
}
# The timers and the watcher the deploy stopped, started again when it ends. Each start is tried
# whatever the others did, and no signal cuts the starts short. False when one is not running
# again, after saying which and how to start it.
paused=() paused_at=0 unstarted=()
resume() {
  local unit state signals
  ((${#paused[@]})) || return 0
  signals="$(trap -p TERM HUP INT)"
  trap '' TERM HUP INT
  for unit in "${paused[@]}"; do
    systemctl --user start "$unit" || true
  done
  for unit in "${paused[@]}"; do
    state="$(systemctl --user show -p ActiveState --value "$unit" 2>/dev/null)" || state=unknown
    say "$unit is $state"
    [[ "$state" == active || "$state" == activating ]] || unstarted+=("$unit")
  done
  say "${paused[*]} were paused for $((SECONDS - paused_at))s"
  paused=()
  eval "$signals"
  ((${#unstarted[@]} == 0)) && return 0
  say "${unstarted[*]} did not start again; run: systemctl --user start ${unstarted[*]}"
  return 1
}
trap 'status=$?; cleanup; resume || exit 1; exit "$status"' EXIT
# A carried file is read once, here: what is checked is what is committed.
if [[ -n "$carried" ]]; then
  cat "$carried" >"$scratch/instance.toml" 2>/dev/null || die "no readable instance file at $carried to carry. Nothing moved."
  carried="$scratch/instance.toml"
fi
if [[ -n "$carried_flake" ]]; then
  cat "$carried_flake" >"$scratch/flake.nix" 2>/dev/null || die "no readable flake at $carried_flake to carry. Nothing moved."
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_input="$here/nix/app-input.nix"
lock_read() { nix eval --raw --file "$app_input" --argstr lock "$1" "${@:2}"; }
declared() { nix eval --raw --file "$app_input" --argstr flake "$scratch/flake.nix" ${ref:+--argstr ref "$ref"} "$@"; }

[[ -n "${XDG_RUNTIME_DIR:-}" ]] \
  || die "XDG_RUNTIME_DIR is unset, so systemctl --user would answer empty; export XDG_RUNTIME_DIR=/run/user/$(id -u). Nothing moved."

unit_env="$(systemctl --user show -p Environment --value suzatary-web.service)" \
  || die "could not read suzatary-web's environment from systemctl --user. Nothing moved."
read -ra pairs <<<"$unit_env"
user="" unit_instance="" roots=""
for pair in "${pairs[@]}"; do
  case "$pair" in
    SUZATARY_USER_REPO=*) user="${pair#*=}" ;;
    SUZATARY_INSTANCE=*) unit_instance="${pair#*=}" ;;
    SUZATARY_ROOTS=*) roots="${pair#*=}" ;;
  esac
done
[[ -n "$user" && -n "$roots" ]] \
  || die "suzatary-web carries no SUZATARY_USER_REPO or SUZATARY_ROOTS: the box runs a module from before the lock deploys; rebuild it first. Nothing moved."

consists="$(systemctl --user show -p ConsistsOf --value suzatary-app.target)" \
  || die "could not read suzatary-app.target from systemctl --user. Nothing moved."
read -ra app_units <<<"$consists"
((${#app_units[@]})) \
  || die "no unit is part of suzatary-app.target: the box runs a NixOS module from before a deploy restarted every unit that runs the app. The NixOS configuration pins the module by its own suzatary input, apart from the user repository's lock: update that input to this rev or later, then run nixos-rebuild switch. Nothing moved."

[[ -d "$user/.git" ]] || die "no user repository at $user (a clone of its own). Nothing moved."
lock="$user/flake.lock"
[[ -f "$lock" ]] || die "$user has no flake.lock naming the app. Nothing moved."
git_dir="$(git -C "$user" rev-parse --absolute-git-dir)"
exec 8>"$git_dir/suzatary-deploy.lock"
flock --nonblock 8 || die "another deploy is running in $user. Nothing moved."
pending="$(git -C "$user" status --porcelain -- flake.lock flake.nix)"
[[ -z "$pending" ]] \
  || die "$user has uncommitted changes to its flake, which a deploy commit would sweep up. Nothing moved:\n$pending"

[[ -r "$unit_instance" ]] \
  || die "suzatary-web names no readable instance file (${unit_instance:-none}). Nothing moved."
# Must be tracked, so the deploy commit can hold it and a revert can put it back.
instance_rel="" instance_blob=""
track_carried() {
  instance_rel="$(realpath --relative-to="$(realpath "$user")" "$(realpath "$unit_instance")")"
  [[ "$instance_rel" != ../* ]] && git -C "$user" ls-files --error-unmatch -- "$instance_rel" >/dev/null 2>&1 \
    || die "the instance suzatary-web serves, $unit_instance, is not a file $user tracks, so a deploy cannot carry it. Nothing moved."
  pending="$(git -C "$user" status --porcelain -- "$instance_rel")"
  [[ -z "$pending" ]] \
    || die "$user has uncommitted changes to $instance_rel, which the carried file would overwrite. Nothing moved:\n$pending"
  # The old web may save settings into it during the build; the move checks this blob again.
  instance_blob="$(git -C "$user" rev-parse "HEAD:$instance_rel")"
}
[[ -z "$carried" ]] || track_carried

[[ -n "$carried_flake" ]] || cp "$user/flake.nix" "$scratch/flake.nix"
cp "$user/flake.lock" "$scratch/flake.lock"
flake_blob="$(git -C "$user" rev-parse "HEAD:flake.nix")" \
  || die "$user tracks no flake.nix declaring the app. Nothing moved."

# Asked of the branch itself in a mirror: Nix's fetch answers from its own cache any rev it has
# ever fetched.
remote="$(declared remote)" || die "could not read the suzatary input the flake declares. Nothing moved."
branch="$(declared branch)" || die "could not read the branch the flake declares. Nothing moved."
mirror="$git_dir/suzatary-followed.git"
"$here/scripts/followed.sh" fetch "$mirror" "$remote" "$branch" \
  || die "could not fetch $branch from $remote. Nothing moved."
# awk reads the whole log to the end (scripts/followed.sh says why).
first_parent() {
  "$here/scripts/followed.sh" check "$mirror" "$remote" "$branch" "$1" 2>/dev/null
}
trailer_of() {
  git -C "$mirror" log --first-parent --format="%H%x09%(trailers:key=$1,valueonly,separator=%x09)" \
    "refs/heads/$branch" | awk -F'\t' -v rev="$2" '{ for (i = 2; i <= NF; i++) if ($i == rev && !n++) print $1 }'
}
if first_parent "$rev"; then
  core="$rev"
else
  core="$(trailer_of Source "$rev")" || die "could not read the log of $branch of $remote. Nothing moved."
  skipped="$(trailer_of Skipped "$rev")" || die "could not read the log of $branch of $remote. Nothing moved."
  [[ -z "$skipped" ]] \
    || die "$rev was skipped by publish, never published (${skipped:0:12} of $branch names it in a Skipped: trailer): its tree did not pass the leak guard, so it cannot go live. Deploy a later rev. Nothing moved."
  [[ -n "$core" ]] \
    || die "$rev is neither a commit of the first-parent chain of $branch of $remote nor a source a commit of it names in a Source: trailer: only a commit the branch took, or a landed commit scripts/train.sh published, goes live (a fix not yet landed: --ref <its branch>; a user repository whose flake.nix still declares another repository: --flake). Nothing moved."
  say "${rev:0:12} is published as ${core:0:12} of $remote"
fi
# A tree without it predates deploys by lock; its scripts would write under a read-only code root.
git -C "$mirror" cat-file -e "$core:nix/app-input.nix" 2>/dev/null \
  || die "$rev predates deploys by lock (${core:0:12} has no nix/app-input.nix); deploy a later rev. Nothing moved."

# The instance the new app reads: a carried file is put beside the live one, so its relative
# paths resolve alike, until `verify` has read it.
checked="$unit_instance"
place_carried() {
  beside="$(dirname "$unit_instance")/.deploy-instance-$$.toml"
  cp "$carried" "$beside"
  checked="$beside"
}
[[ -z "$carried" ]] || place_carried

# The worktree has one path, so cargo's fingerprints, which name it, hold from one deploy to the
# next; the target lives beside it. Every variable a gate's steps read is the shell's, never the
# caller's (as scripts/train.sh refuses one), but the instance and the target.
live_half() {
  local status=0 drop=() name
  live_tree="$git_dir/suzatary-deploy-live"
  git -C "$mirror" worktree remove --force "$live_tree" 2>/dev/null || true
  rm -rf "$live_tree"
  git -C "$mirror" worktree prune
  git -C "$mirror" worktree add --quiet --detach "$live_tree" "$core" \
    || die "could not write ${core:0:12} out to run its live half. Nothing moved."
  for name in ${!SUZATARY_@} ${!CARGO@} ${!RUST@} ${!PROPTEST_@} ${!TYPST@} NODE_OPTIONS LD_PRELOAD LD_LIBRARY_PATH LIBRARY_PATH; do
    drop+=(-u "$name")
  done
  say "running the live half of ${core:0:12} against the stores of $checked (no verdict is kept from another run)"
  (cd "$live_tree" && env "${drop[@]}" SUZATARY_INSTANCE="$checked" CARGO_TARGET_DIR="$git_dir/suzatary-deploy-target" \
    SUZATARY_GATE_BUILDS=cache nix develop .#triage --command scripts/merge-gate.sh --only-live --full) >&2 || status=$?
  case "$status" in
    0) say "the live half of ${core:0:12} is green" ;;
    1) die "the live half of ${core:0:12} is RED (its failing steps above), so ${rev:0:12} does not go live. Nothing moved." ;;
    *) die "the live half of ${core:0:12} gave NO VERDICT (merge-gate.sh exited $status, above), so ${rev:0:12} does not go live. Nothing moved." ;;
  esac
}

# Computed beside the user repository: locking it in place would copy its tracked files, the
# stores among them, into the Nix store.
pin="$(declared --argstr rev "$core" pinned)" || die "could not pin the input the flake declares. Nothing moved."
nix flake lock --override-input suzatary "$pin" "path:$scratch" \
  || die "nix would not pin $pin; see its message above. Nothing moved."

app="$(lock_read "$scratch/flake.lock" source.outPath)" \
  || die "could not read the app the new lock names. Nothing moved."

publications="${SUZATARY_DEPLOY_PUBLICATIONS:-}"
if [[ -z "$publications" && "$remote" =~ ^https://github\.com/([^/]+)/([^/]+)$ ]]; then
  publications="${BASH_REMATCH[1]}/${BASH_REMATCH[2]%.git}"
fi
# fetch: 0 once every output is in the store, 75 when a cache lacks one, else nix's own failure.
fetch() { "$here/scripts/app-builds.sh" --cached "$app" "$roots/deploy-"; }
# A run of either event: a commit no push run built (inside a train's push, or on a --ref branch)
# is built by a dispatched one.
published() {
  local run url="" detail=""
  [[ -n "$publications" ]] \
    || die "no binary cache holds the builds of ${rev:0:12}, and no publication run fills it: $remote is not on GitHub (see SUZATARY_DEPLOY_PUBLICATIONS). Nothing moved."
  say "no binary cache holds every build of ${rev:0:12} yet: waiting for the publication run of ${core:0:12} in $publications (at most ${cache_timeout}s)"
  run="$("$here/scripts/publication-run.sh" gh "$publications" any "$core" "$cache_appear" "$cache_timeout" "$cache_poll")"
  read -r run url detail <<<"$run"
  case "$run" in
    success) say "the publication run of ${core:0:12} succeeded ($url): fetching its builds" ;;
    unbuilt) die "the publication run of ${core:0:12} failed in its build step ($url). Nothing moved." ;;
    failed) die "the publication run of ${core:0:12} ended $detail ($url) without filling the binary cache. Re-run it (gh run rerun ${url##*/} --repo $publications --failed), then deploy again. Nothing moved." ;;
    none) die "no publication run of ${core:0:12} appeared within ${cache_appear}s. Start one (gh workflow run publication.yml --repo $publications --ref master -f commit=$core), then deploy again. Nothing moved." ;;
    running) die "the publication run of ${core:0:12} was still $detail after ${cache_timeout}s ($url). Deploy again once it has ended. Nothing moved." ;;
    unasked) die "could not ask GitHub for the publication run of ${core:0:12} (gh's words above). Nothing moved." ;;
  esac
}
# A failed, reverted or killed deploy leaves its links, and the comparison below must see only this one's.
rm -f "$roots"/deploy-* "$roots"/admit-*
status=0
fetch || status=$?
case "$status" in
  0) say "the binary cache held every build of ${rev:0:12}" ;;
  75)
    published
    # The first fetch's miss stays in the nix-daemon's narinfo cache for its own TTL, and an
    # untrusted user cannot lower that per fetch, so the fetch is repeated until the TTL passes.
    slept=0 status=0
    fetch || status=$?
    while ((status == 75)) && again "$fetch_bound" "$fetch_retry"; do
      say "the binary cache still lacks a build of ${rev:0:12}, perhaps from the nix-daemon's memory of the first miss: fetching again after ${slept}s of at most ${fetch_bound}s"
      status=0
      fetch || status=$?
    done
    case "$status" in
      0) ;;
      75) die "the publication run of ${core:0:12} succeeded, but the binary cache still lacked a build of ${rev:0:12} after ${fetch_bound}s of fetching every ${fetch_retry}s. The host's narinfo-cache-negative-ttl is $(nix config show narinfo-cache-negative-ttl 2>/dev/null || echo unknown) seconds: a miss stays remembered that long (docs/OPERATOR.md). Nothing moved." ;;
      *) die "could not fetch the builds of ${rev:0:12}; see nix's message above. Nothing moved." ;;
    esac
    ;;
  *) die "could not fetch the builds of ${rev:0:12}; see nix's message above. Nothing moved." ;;
esac

live_half

# Every output but the shell is in the store, so this builds the operator's shell alone.
"$here/scripts/app-builds.sh" "$app" "$roots/deploy-" \
  || die "the operator's shell of ${rev:0:12} did not build; see nix's message above. Nothing moved."

# Each plugin the instance declares runs the bundle its table pins: those of the public plugins
# repository come from the binary cache, rooted under `admit-` so that `deploy-` holds only what the
# roots run also builds, and every bundle is held to its digests and to the host's
# laws over its tapes by the new binary. A bundle that is not the bytes the instance pins moves
# nothing, unless only its component was built again at the contract the running bundle has: the
# binary then writes the instance with that digest, and the deploy carries it as an --instance file.
admit_plugins() {
  local said repinned="$scratch/instance-repinned.toml"
  "$here/scripts/plugin-bundles.sh" "$roots/deploy-bin/bin/suzatary" "$roots/admit-" "$checked" \
    || die "a plugin bundle the instance names could not be fetched from the binary cache (above). Nothing moved."
  said="$(SUZATARY_REPO="$app" "$roots/deploy-bin/bin/suzatary" --instance "$checked" plugin admit \
    --components "$roots/deploy-plugins" --fetched "$roots/admit-" \
    --live "$roots/lock-" --repin-to "$repinned" 2>&1)" \
    || die "${rev:0:12} refuses a plugin bundle the instance names, in its own words:\n$said\nNothing moved. Pin each table to the digests \`nix run .#plugin-check -- <its bundle>\` prints, and pass the instance with --instance <file>."
  say "the plugins' bundles are admitted: $said"
  [[ -s "$repinned" ]] || return 0
  if [[ -z "$carried" ]]; then
    carried="$scratch/instance.toml"
    track_carried
  fi
  cp "$repinned" "$carried"
  place_carried
  say "the instance is carried with the components re-pinned above"
}

# `verify` writes nothing. An instance or store the new app refuses would crash-loop every unit
# once the web restarted.
status=0
said="$(SUZATARY_REPO="$app" "$roots/deploy-bin/bin/suzatary" --instance "$checked" verify 2>&1)" || status=$?
((status != 0)) || admit_plugins
((status == 0)) \
  || die "${rev:0:12} refuses the ${carried:+carried }instance ${carried:-$unit_instance} or one of the stores it names, in its own words:\n$said\nNothing moved. A refusal of the instance (a section or plugin world ${rev:0:12} does not read) means the instance must change in the same deploy: write what ${rev:0:12} reads and pass it with --instance <file>. A store that is not in the form ${rev:0:12} reads needs its migration first; a store finding needs clearing first."
say "${rev:0:12} reads ${carried:-$unit_instance} and the stores it names"

# The library's `verify` reports a `.gitignore` that does not name `.writes` only once a hold has
# written `.writes`, so before the first hold of the new pin it passes whatever the files say; the
# new binary's own check of every store's `.gitignore` is the proof that the migration ran.
# It is asked again once the timers stop, since a run of the older app can begin a store until then.
# It reads the instance that will be served, so the carried copy beside the live one.
migrated() {
  local said
  said="$(SUZATARY_REPO="$app" "$roots/deploy-bin/bin/suzatary" --instance "$checked" migrate-ignores --check 2>&1)" \
    || die "a store's .gitignore is not in its present form, in ${rev:0:12}'s words:\n$said\nNothing moved. Bring them first: SUZATARY_REPO=$app $(readlink -f "$roots/deploy-bin")/bin/suzatary --instance ${carried:-$unit_instance} migrate-ignores"
}
migrated

# Read by the binary just built: the deployed one may not have the verb yet.
if [[ -n "${SUZATARY_APP_URL:-}" ]]; then
  url="$SUZATARY_APP_URL"
else
  url="$(SUZATARY_REPO="$app" "$roots/deploy-bin/bin/suzatary" --instance "$checked" \
    instance get web.app_url)" || url=""
  [[ -n "$url" ]] || die "no app_url in ${carried:-$unit_instance}; set SUZATARY_APP_URL. Nothing moved."
fi
about="${url%/}/api/about"

# Microseconds, because a run that began earlier in the same second as the commit read the OLD lock.
active="" result="" started_us=0 started=""
read_roots() {
  local out line
  out="$(systemctl --user show suzatary-roots.service --timestamp=us+utc \
    -p LoadState -p ActiveState -p Result -p ExecMainStartTimestamp)" \
    || die "could not read suzatary-roots.service from systemctl --user."
  active="" result="" started=""
  while IFS= read -r line; do
    case "$line" in
      LoadState=*) [[ "${line#*=}" == loaded ]] || die "suzatary-roots.service is ${line#*=}, not loaded." ;;
      ActiveState=*) active="${line#*=}" ;;
      Result=*) result="${line#*=}" ;;
      ExecMainStartTimestamp=*) started="${line#*=}" ;;
    esac
  done <<<"$out"
  case "$started" in
    "" | n/a) started_us=0 ;;
    *)
      started_us="$(date -d "$started" +%s%6N)" \
        || die "could not read suzatary-roots' start time \"$started\"."
      ;;
  esac
}
busy() { [[ "$active" == activating || "$active" == deactivating || "$active" == reloading ]]; }
# A start while the unit is active is coalesced into a run that read some other lock.
idle() {
  local slept=0
  read_roots
  while busy; do
    say "a suzatary-roots run is under way; waiting for it ($1)"
    again "$roots_timeout" "$interval" \
      || die "a suzatary-roots run was still under way after ${roots_timeout}s ($1)."
    read_roots
  done
}

# await_run <epoch-us>: false when no run started at or after it finished in time.
await_run() {
  local slept=0
  while :; do
    read_roots
    if ((started_us >= $1)) && ! busy; then
      return 0
    fi
    again "$roots_timeout" "$interval" || return 1
  done
}

# A profile's generation links (`*-link`) are its profile's, not builds.
builds() {
  local link
  for link in "$roots/$1"*; do
    [[ -e "$link" || -L "$link" ]] || continue
    [[ "$link" == *-link ]] || printf '%s\n' "${link#"$roots/$1"}"
  done
}

record() {
  flock "$git_dir/suzatary-push.lock" git -C "$user" push --quiet \
    || say "the user repository would not push; run: git -C $user push"
}

# NO RUN OF ONE APP OVERLAPS A UNIT OF THE OTHER. A Prodrome before 85e5083 writes a store without
# moving the mark of its last hold, which a handle of a later one that has read the store trusts:
# such a reader would read none of the write until the store's next write, and the app's memo
# would keep that stale history under the new heads until then.
# The nightly gate's binary is its checkout's, so it is waited for by name.
# drained <when> <what then>: once no run of another app is under way, within the bound; else the
# deploy ends, saying what happens then.
drained() {
  local listed unit others slept=0
  while :; do
    listed="$(systemctl --user list-units --type=service --state=activating,active,deactivating \
      --plain --no-legend 'suzatary-*.service')" \
      || die "could not list the running units from systemctl --user. Nothing moved."
    others=()
    while read -r unit _; do
      [[ -n "$unit" && "$unit" != suzatary-roots.service && " ${app_units[*]} " != *" $unit "* ]] \
        || continue
      if [[ "$unit" == suzatary-nightly-gate.service ]]; then
        others+=("$unit")
      elif [[ -e "$roots/${unit%.service}-app" && "$(readlink -f "$roots/${unit%.service}-app")" != "$app" ]]; then
        others+=("$unit")
      fi
    done <<<"$listed"
    ((${#others[@]} == 0)) && return 0
    say "waiting for ${others[*]}, a run of another app, to end $1"
    again "$runs_timeout" "$interval" \
      || die "${others[0]} still ran after ${runs_timeout}s $1: let it end (journalctl --user -u ${others[0]}) or stop it (systemctl --user stop ${others[0]}), then run scripts/deploy.sh $rev again. $2"
  done
}
# Wait first, so nothing is stopped for a wait that cannot end; stop; then look once more, since
# the old watcher or a timer can start a run between the wait's end and the stop.
pause() {
  local listed unit state stopping=()
  drained "before the move" "Nothing moved, and nothing was stopped."
  listed="$(systemctl --user list-units --type=timer --state=active --plain --no-legend 'suzatary-*.timer')" \
    || die "could not list the timers from systemctl --user. Nothing moved."
  while read -r unit _; do [[ -z "$unit" ]] || stopping+=("$unit"); done <<<"$listed"
  state="$(systemctl --user show -p ActiveState --value suzatary-mail-idle.service)" \
    || die "could not read suzatary-mail-idle from systemctl --user. Nothing moved."
  [[ "$state" != active && "$state" != activating ]] || stopping+=(suzatary-mail-idle.service)
  ((${#stopping[@]})) || return 0
  paused=("${stopping[@]}") paused_at=$SECONDS
  systemctl --user stop "${paused[@]}" || die "could not stop ${paused[*]}. Nothing moved."
  say "paused ${paused[*]} until the deploy ends; if it is killed, run: systemctl --user start ${paused[*]}"
  drained "after the stop" "Nothing moved; the paused units start again."
  migrated
}
pause
# Every read of the instance before the commit is done.
[[ -z "$beside" ]] || { rm -f "$beside"; beside=""; }

previous_rev="$(lock_read "$lock" revision)" || die "could not read the rev $lock names. Nothing moved."
previous_ref="$(lock_read "$lock" lockedRef)" || die "could not read the branch $lock pinned. Nothing moved."
[[ "$previous_ref" == "$branch" ]] || previous_rev="$previous_rev --ref $previous_ref"
idle "before moving the lock"
for name in $(builds lock-); do
  nix-store --add-root "$roots/previous-$name" --indirect -r "$(readlink -f "$roots/lock-$name")" >/dev/null \
    || die "could not root the previous app's $name. Nothing moved."
done

deployed=""
# Each path, its source, and the blob it was when read (to refuse a lost change).
moves=(flake.lock) froms=("$scratch/flake.lock") befores=("")
instance_moved=""
if [[ -n "$carried" ]] && ! cmp -s "$carried" "$unit_instance"; then
  moves+=("$instance_rel") froms+=("$carried") befores+=("$instance_blob")
  instance_moved=yes
fi
if ! cmp -s "$scratch/flake.nix" "$user/flake.nix"; then
  moves+=(flake.nix) froms+=("$scratch/flake.nix") befores+=("$flake_blob")
fi
# Through an index of its own; the working tree is not written, so a file the path unit watches
# never holds a state no commit holds. Arguments are `git commit`'s message options.
commit_moves() {
  local dir i ok=""
  dir="$(mktemp -d)" || return 1
  if GIT_INDEX_FILE="$dir/index" git -C "$user" read-tree HEAD; then
    ok=yes
    for i in "${!moves[@]}"; do
      GIT_INDEX_FILE="$dir/index" git -C "$user" update-index --add \
        --cacheinfo "100644,${blobs[i]},${moves[i]}" || ok=""
    done
    [[ -z "$ok" ]] || GIT_INDEX_FILE="$dir/index" git -C "$user" commit --quiet "$@" || ok=""
  fi
  rm -rf "$dir"
  [[ -n "$ok" ]]
}
# The roots run builds only a recorded pin (scripts/followed.sh). Recorded last before the lock
# moves, so every refusal above moved nothing.
record_pin() {
  "$here/scripts/followed.sh" pin "$mirror" "$core" "$branch" \
    || die "could not record the pin of ${core:0:12} in $mirror. Nothing moved."
}
if [[ "$(cat "$scratch/flake.lock")" == "$(cat "$lock")" && "${#moves[@]}" -eq 1 ]]; then
  say "the lock already names ${rev:0:12}: deploying it again"
  record_pin
else
  exec 9>"$git_dir/suzatary-push.lock"
  flock 9
  for i in "${!moves[@]}"; do
    [[ -n "${befores[i]}" ]] || continue
    now_blob="$(git -C "$user" rev-parse "HEAD:${moves[i]}")"
    pending="$(git -C "$user" status --porcelain -- "${moves[i]}")"
    [[ "$now_blob" == "${befores[i]}" && -z "$pending" ]] \
      || die "${moves[i]} moved while ${rev:0:12} built, and the carried file was made from the one before it; carrying it would lose this change:\n$(git -C "$user" diff "${befores[i]}" -- "${moves[i]}")\nNothing moved. Make the carried file again from the one as it stands, and deploy again."
  done
  blobs=()
  for i in "${!moves[@]}"; do
    blob="$(git -C "$user" hash-object -w -- "${froms[i]}")" \
      || die "could not store ${moves[i]} in $user. Nothing moved."
    blobs+=("$blob")
  done
  record_pin
  commit_moves -m "Deploy $rev" \
    || die "the deploy of ${rev:0:12} would not commit; see git's message above. Nothing moved but the pin of ${rev:0:12}, which the roots run admits only once a lock names it."
  deployed="$(git -C "$user" rev-parse HEAD)"
  git -C "$user" checkout HEAD -- "${moves[@]}" \
    || die "committed Deploy ${rev:0:12} but could not check ${moves[*]} out into $user."
  flock --unlock 9
  say "committed Deploy ${rev:0:12} in $user"
fi

# Until the units run the new app, a failure reverts in a commit of its own, and the roots run
# is stopped, since a run still building the new rev would link it when it ends.
live=""
# Carries the previous instance when this deploy carried one: the old binary refuses the new
# file. A rev that migrated a store is fixed forward.
go_back() {
  if [[ -n "$instance_moved" && -n "$deployed" ]]; then
    printf 'to go back, run: git -C %s show %s^:%s >/tmp/instance-before.toml && scripts/deploy.sh %s --instance /tmp/instance-before.toml (unless this rev migrated a store: then fix forward)' \
      "$user" "${deployed:0:12}" "$instance_rel" "$previous_rev"
  else
    printf 'to go back, run: scripts/deploy.sh %s (unless this rev migrated a store: then fix forward)' "$previous_rev"
  fi
}
undo() {
  local status="$1"
  [[ "$status" -ne 0 && -z "$finished" ]] || return 0
  # A second signal must not cut the record short.
  trap '' TERM HUP INT
  # Once the units restarted, they run the new app, so the log keeps it.
  if [[ -n "$live" ]]; then
    resume || late=yes
    [[ -z "$deployed" ]] || record
    say "${restarted[*]:-no unit} restarted onto ${rev:0:12}, but the deploy stopped before it was checked; re-run scripts/deploy.sh $rev to finish the about-check, or $(go_back)"
    return 0
  fi
  [[ -n "$deployed" ]] || return 0
  systemctl --user stop suzatary-roots.service \
    || say "could not stop suzatary-roots; a run of ${rev:0:12} may still link it"
  exec 9>"$git_dir/suzatary-push.lock"
  flock 9 || say "could not take the push lock; reverting without it"
  reverted=yes
  blobs=()
  for moved in "${moves[@]}"; do
    blob="$(git -C "$user" rev-parse "$deployed^:$moved")" || reverted=""
    blobs+=("$blob")
  done
  if [[ -n "$reverted" ]] \
    && commit_moves -m "Revert \"Deploy $rev\"" \
      -m "The units never ran it: the deploy stopped before restarting them."; then
    git -C "$user" checkout HEAD -- "${moves[@]}" \
      || say "could not check ${moves[*]} out into $user; they are the revert's in HEAD"
    say "reverted the deploy of ${rev:0:12} in a new commit"
  else
    say "the revert would not commit; see git's message above"
  fi
  flock --unlock 9 || true
  # In a subshell, so a wait that dies still leaves the revert to be pushed: the record is the
  # one thing a failed deploy must not lose.
  if (
    roots_timeout="$revert_timeout"
    previous="$(lock_read "$lock" source.outPath)"
    epoch="$(date +%s%6N)"
    idle "the revert's run"
    systemctl --user start --no-block suzatary-roots.service || true
    await_run "$epoch" || die "no suzatary-roots run started after the revert finished within ${roots_timeout}s."
    [[ "$result" == success && "$(readlink -f "$roots/app")" == "$previous" ]] \
      || die "the revert's run ended Result=$result and roots/app is $(readlink -f "$roots/app"), not $previous."
  ); then
    say "roots/app is the previous app again, and every unit still runs it"
  else
    say "no run relinked the previous app; see journalctl --user -u suzatary-roots"
  fi
  resume || late=yes
  record
}
late="" finished=""
trap 'status=$?; cleanup; undo "$status" || true; resume || late=yes; [[ -z "$late" ]] || exit 1; exit "$status"' EXIT

# The epoch is the commit: a run that started before it read another lock.
epoch_us="$(date +%s%6N)"
idle "a run the write of the lock started"
systemctl --user start --no-block suzatary-roots.service \
  || die "the lock names ${rev:0:12} but suzatary-roots would not start; no unit was restarted."

say "waiting for a suzatary-roots run started after the move to finish"
await_run "$epoch_us" \
  || die "no suzatary-roots run started after the move finished within ${roots_timeout}s; no unit was restarted."
[[ "$result" == success ]] \
  || die "the suzatary-roots run started $started ended Result=$result; no unit was restarted. See journalctl --user -u suzatary-roots."
[[ "$(readlink -f "$roots/app")" == "$app" ]] \
  || die "the roots run succeeded but links $(readlink -f "$roots/app"), not $app, the app the lock names; no unit was restarted."
# The run uses the system module's copy of app-builds.sh, which may list another set. A
# difference is a finding, never a deploy.
[[ "$(builds lock-)" == "$(builds deploy-)" ]] \
  || die "the roots run built $(builds lock- | paste -sd ' '), the deploy $(builds deploy- | paste -sd ' '): an output only one side builds is built cold; no unit was restarted."
for name in $(builds deploy-); do
  [[ "$(readlink -f "$roots/lock-$name")" == "$(readlink -f "$roots/deploy-$name")" ]] \
    || die "the roots run linked lock-$name to $(readlink -f "$roots/lock-$name"), not $(readlink -f "$roots/deploy-$name"), which the deploy built; no unit was restarted."
done
rm -f "$roots"/deploy-* "$roots"/admit-*
say "suzatary-roots run started $started linked $app and exactly the builds the deploy made"

# The old server, until it restarts, can start a triage run on new mail, and a run started before
# the link resolved the old app; one started since runs the new app and is not waited for.
drained "after the link, before the units restart" "The deploy is reverted."

# Every running unit is tried before a refusal fails the deploy, so one refusal never leaves the
# others on the old app.
restarted=() refused=()
live=yes
for unit in "${app_units[@]}"; do
  [[ " ${paused[*]} " != *" $unit "* ]] || continue
  state="$(systemctl --user show -p ActiveState --value "$unit")" \
    || die "could not read $unit from systemctl --user."
  case "$state" in
    active | activating | reloading) ;;
    *)
      say "left $unit $state: it reads the new app when it next starts"
      continue
      ;;
  esac
  if systemctl --user try-restart "$unit"; then
    restarted+=("$unit")
    say "restarted $unit"
  else
    refused+=("$unit")
  fi
done
((${#refused[@]} == 0)) \
  || die "${rev:0:12} is built and linked, but ${refused[*]} would not restart, so it does not run ${rev:0:12}; see journalctl --user -u ${refused[0]}."
say "waiting for $about"
# One wait: the links below share the about-check's bound.
slept=0
code=000
while :; do
  # curl's 28: the look ran out its --max-time.
  code="$(curl --silent --output /dev/null --write-out '%{http_code}' --max-time 5 "$about")" \
    || { (($? != 28)) || slept=$((slept + 5)); }
  [[ "$code" == 200 ]] && break
  again "$units_timeout" "$units_interval" \
    || die "$about did not answer 200 within ${units_timeout}s after the restart (last: $code); see journalctl --user -u suzatary-web; $(go_back)."
done

# The timers and the watcher start again before any push.
watcher=()
[[ " ${paused[*]} " != *" suzatary-mail-idle.service "* ]] || watcher=(suzatary-mail-idle.service)
resume || late=yes
# A watcher that did not start roots no app: it is named above, not waited for.
[[ " ${unstarted[*]} " != *" suzatary-mail-idle.service "* ]] || watcher=()

# Each unit's wrapper roots the app it runs as <unit>-app (nix/services.nix `resolveApp`).
for unit in "${restarted[@]}" "${watcher[@]}"; do
  until [[ "$(readlink -f "$roots/${unit%.service}-app" || true)" == "$app" ]]; do
    again "$units_timeout" "$units_interval" \
      || die "$unit restarted but runs $(readlink -f "$roots/${unit%.service}-app" || echo nothing), not $app, the app the lock names; see journalctl --user -u $unit."
  done
done

for pair in app-bin-serving:lock-bin web-dist-serving:lock-dist; do
  link="${pair%%:*}" built="${pair#*:}"
  [[ "$(readlink -f "$roots/$link")" == "$(readlink -f "$roots/$built")" ]] \
    || die "suzatary-web answers but serves $(readlink -f "$roots/$link"), not $(readlink -f "$roots/$built"), the roots run's build."
done

# Every store's record of heads, written by the new binary once the units are up: a store with no
# record lists objects/ at every read until its next hold, and a record an older binary left is
# made true.
SUZATARY_REPO="$app" "$roots/lock-bin/bin/suzatary" --instance "$unit_instance" prodrome record \
  || { say "not every store's heads were recorded (above); run: scripts/app-bin.sh --deployed prodrome record"; late=yes; }

record
rm -f "$roots"/previous-*
finished=yes
say "${rev:0:12} is live; $about answers 200 from the build the lock names"
[[ -z "$late" ]] || die "${rev:0:12} is live, but a paused unit did not start again or a store's heads were not recorded (above)."
