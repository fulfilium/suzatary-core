#!/usr/bin/env bash
# The merge gate: every step a branch passes before it reaches master. Every step runs even
# after a failure; the gate fails if any step failed.
#
# A lane's steps run in order, a half's lanes side by side. A `heavy` step waits until no other
# heavy step runs. The `quiet` lane runs last, alone: the browser suite's waits are budgets
# judged on an idle machine.
#
# Two halves, each step in exactly one:
#   tree     a function of the checked-out tree alone; runs with SUZATARY_INSTANCE naming nothing.
#   live     the tests that read the owner's data tree, so on the box only.
#
# Each step says what it reads beside the tree (`--list`'s second column): `nothing`, or any of
# `stores` (the owner's stores), `history` (the commits since the merge base) and `runners` (Nix
# outputs GitHub's runners or the publication run may have built); a tree step that reads the
# history is unkept. The train hands the live half SUZATARY_GATE_DATA, a digest of the stores
# taken before the run, which is in the key of every kept live step and of no other.
#
# A pass is kept in .git/gate/<step>/<key>, the key hashing HEAD's tree entries outside the
# step's `all-but:` paths, the environment the steps read, and proptest's saved
# counterexamples. No step may leave out flake.nix or flake.lock, nor scripts/ but by naming in
# `runs` the scripts it runs. Passes are read and kept only for a clean checkout still at HEAD
# when the gate ends. `together` steps run together (one writes what another reads outside the
# tree). `unkept` steps run every time.
#
# In `nix develop .#triage -c`:
#   scripts/merge-gate.sh               every half
#   scripts/merge-gate.sh --no-live     the tree half (--only-live: the live half)
#   scripts/merge-gate.sh --full ...    every step and every unit, no pass read
#   scripts/merge-gate.sh --nightly ... --full, every zone and the live half's web suite whole
#   scripts/merge-gate.sh --no-live --steps fmt,doc   those steps alone
#   scripts/merge-gate.sh --list        every step: half, reads beside the tree, lane, reads (needs no shell)
#   scripts/merge-gate.sh --affected <rev> --no-live --steps a,b
#                                       each of those steps that reads a path HEAD changes from <rev>,
#                                       or reads beside the tree, with the path (needs no shell)
#
# --steps runs only the named steps (an unknown name is 64); name a step's writers beside it.
#
# Units: `crates` (each workspace member, reading its own and its dependencies' directories) and
# `files:<dir>` (each test file, reading what its imports reach), named in SUZATARY_GATE_UNITS.
# Where the graph cannot be read, the step runs whole.
#
# The web units and the bundle are kept by the content of what they load, not by the Rust that
# builds it: web-inputs' outputs (`output_at`) join the tree as entries named by their content, a
# unit reads the entries its imports and files name (build-web and nix-web, all of them), and
# web-inputs keeps them beside its pass. A step so kept (`keyed_by_outputs`) is planned as it
# starts; an output it cannot name runs it whole.
#
# SUZATARY_GATE_RUN names a stub run in each step's place; its passes are keyed by its bytes.
#
# Exit 0 green, 1 red, 64 usage, 75 when the gate did not start (too little disk, a key it could
# not name, another gate in this checkout, a tool not on PATH).
set -uo pipefail

usage() {
  echo "usage: scripts/merge-gate.sh [--full | --nightly] [--no-live | --only-live] [--steps <name>[,<name>...]] (in any order) | --list | --affected <rev> [--no-live | --only-live] [--steps ...]" >&2
  exit 64
}
arguments=("$@")
halves=(tree live) list=0 full=0 nightly=0 half="" only="" affected="" given=$#
while (($#)); do
  case "$1" in
    --full) ((!full)) || usage; full=1 ;;
    --nightly) ((!full)) || usage; full=1 nightly=1 ;;
    --no-live | --only-live) [[ -z "$half" ]] || usage; half="$1" ;;
    --steps) [[ -z "$only" && -n "${2:-}" ]] || usage; only="$2"; shift ;;
    --list) list=1 ;;
    --affected) [[ -z "$affected" && -n "${2:-}" ]] || usage; affected="$2"; shift ;;
    *) usage ;;
  esac
  shift
done
case "$half" in --no-live) halves=(tree) ;; --only-live) halves=(live) ; ;; esac
((!list || (given == 1))) || usage
[[ -z "$affected" ]] || ((!full)) || usage
# --list and --affected read the declarations and run nothing.
planning=0
[[ -z "$affected" ]] && ((!list)) || planning=1
# Unset after reading so no key names it: the order changes no verdict.
case "${SUZATARY_GATE_SERIAL:-}" in
  "") lanes=weighted ;;
  1) lanes=serial ;;
  *) echo "merge-gate.sh: SUZATARY_GATE_SERIAL is 1 or unset, not $SUZATARY_GATE_SERIAL" >&2; exit 64 ;;
esac
unset SUZATARY_GATE_SERIAL
# `cache` (the train, for a gate on GitHub's runners): the public tree's builds come from the
# binary cache its publication run filled, and one no cache holds is an error, never a build on the box.
case "${SUZATARY_GATE_BUILDS:-}" in
  "") cached=() fetched=() ;;
  cache) cached=(--cached) fetched=(--max-jobs 0) ;;
  *) echo "merge-gate.sh: SUZATARY_GATE_BUILDS is cache or unset, not $SUZATARY_GATE_BUILDS" >&2; exit 64 ;;
esac
unset SUZATARY_GATE_BUILDS
case "${SUZATARY_WASM:=optimised}" in
  optimised | development) ;;
  *) echo "merge-gate.sh: SUZATARY_WASM is optimised or development, not $SUZATARY_WASM" >&2; exit 64 ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# The steps build and test for the box itself: background work, whoever started the gate.
if ((!planning)); then
  . "$root/scripts/background.sh"
  background "$root/scripts/merge-gate.sh" "${arguments[@]}"
fi
cd "$root" || exit 1

# Every tool the steps call is the .#triage shell's: a missing one stops the gate here, not at
# its step an hour in. A stub run calls only what it names.
if ((!planning)); then
  tools=(git flock)
  [[ -n "${SUZATARY_GATE_RUN:-}" ]] || tools+=(nix nix-store setsid setpriv script curl cargo rustfmt
    cargo-clippy mold node esbuild tsc chromium brotli typst pdftotext gitleaks actionlint notmuch gpg journalctl)
  for tool in "${tools[@]}"; do
    command -v "$tool" >/dev/null \
      || { echo "merge-gate.sh: $tool is not on PATH; the .#triage shell (flake.nix) carries every tool the steps call. Not starting." >&2; exit 75; }
  done
  # One gate per checkout: two would race on the target, web/dist, the generated wire, the roots.
  lock="$(git rev-parse --absolute-git-dir)/merge-gate.lock"
  exec 8>>"$lock"
  flock -n 8 || { echo "merge-gate.sh: another gate runs in this checkout: $(cat "$lock")" >&2; exit 75; }
  echo "pid $$, started $(date -u +%FT%TZ)" >"$lock"
  heavy_lock="$(git rev-parse --path-format=absolute --git-common-dir)/merge-gate-heavy.lock"
fi

# The `all` modules that find the owner's data tree through instance::ENV.
live_modules=(accounts context_headroom live_blocks perf_fold_chain)

# shellcheck source=scripts/groups.sh
. "$root/scripts/groups.sh"
group_grace=5
logs="$(mktemp -d)"
# The tree a key is read from: HEAD's, and for a step keyed by outputs, with their entries added.
tree_file="$logs/tree"
trap 'group_stop "${groups[@]}"; rm -rf "$logs"' EXIT
selected() { [[ " ${halves[*]} " == *" $1 "* ]]; }
chosen() { selected "${s_half[$1]}" && { [[ -z "$only" ]] || [[ ",$only," == *",${s_name[$1]},"* ]]; }; }

kept_dir="$(git rev-parse --path-format=absolute --git-common-dir)/gate"
[[ -z "${SUZATARY_GATE_RUN:-}" ]] || kept_dir+="/other-$(git hash-object "$SUZATARY_GATE_RUN")"

# $SUZATARY_GATE_EVIDENCE/<step>-<commit>: what a red step left in $SUZATARY_E2E_SHOTS
# (screenshots, the fixture servers' output). It holds a deployment's page text, so only this user
# reads it, a green step's is removed, and the newest `evidence_kept` stay.
evidence_kept=10
if [[ -n "${SUZATARY_GATE_EVIDENCE:-}" ]] && ((!planning)); then
  mkdir -p "$SUZATARY_GATE_EVIDENCE" && chmod 700 "$SUZATARY_GATE_EVIDENCE" || exit 75
  evidence_head="$(git rev-parse HEAD)" && evidence_head="${evidence_head:0:12}" || exit 75
fi
evidence() {
  local dir="$SUZATARY_E2E_SHOTS"
  if (($2 == 0)); then rm -rf "$dir"; return; fi
  rmdir --ignore-fail-on-non-empty "$dir" 2>/dev/null
  [[ -d "$dir" ]] || return 0
  chmod -R go= "$dir"
  # NUL-separated whole paths: a checkout's path may hold a space.
  find "$SUZATARY_GATE_EVIDENCE" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\0' | sort -zrn |
    tail -zn +$((evidence_kept + 1)) | while IFS= read -r -d '' old; do rm -rf -- "${old#* }"; done
  echo "$dir" >"$logs/$1.evidence"
}

keeping() {
  [[ -n "${IN_NIX_SHELL:-}${SUZATARY_GATE_RUN:-}" ]] || { echo "outside a nix shell"; return 1; }
  git rev-parse --verify --quiet HEAD >/dev/null || { echo "no HEAD"; return 1; }
  [[ -z "$(git status --porcelain --ignore-submodules=none 2>&1)" ]] || { echo "the checkout is not HEAD's tree"; return 1; }
}

environment() {
  env | grep -E '^(PATH|SUZATARY_|CARGO|RUST|NODE|NIX_(CFLAGS|LDFLAGS)|CC|CXX|LD_|LIBRARY_PATH|PKG_CONFIG|FONTCONFIG|TYPST|TZ|LANG|LC_)[A-Z_]*=' \
    | grep -vE '^SUZATARY_(INSTANCE|GATE_UNITS|GUARD_FULL|GUARD_PASSES|GATE_EVIDENCE|GATE_DATA)=' | LC_ALL=C sort
}

# Proptest's saved counterexamples change the cases `test` runs.
ignored_inputs() {
  git ls-files -z --others --ignored --exclude-standard -- ':(glob)**/proptest-regressions/**' |
    LC_ALL=C sort -z | xargs -0 -r sha256sum
}

snapshot() {
  git ls-tree -r --full-tree HEAD >"$logs/tree" && { environment && ignored_inputs; } >"$logs/env"
}

# read_by <spec> [<file>]: the lines whose last tab-separated field is a path the spec reads. A
# path in a spec covers what is under it; in `all-but:`, `!<path>` is read though a skipped path
# holds it.
read_by() {
  local mode=all paths=""
  case "$1" in
    all-but:*) mode=skip paths="${1#all-but:}" ;;
    only:*)
      mode=only paths="${1#only:} flake.nix flake.lock"
      [[ " ${1#only:} " == *" scripts/"* ]] || paths+=" scripts"
      ;;
  esac
  awk -F'\t' -v mode="$mode" -v paths="$paths" '
    BEGIN {
      n = split(paths, p, " ")
      for (k = 1; k <= n; k++) if (p[k] ~ /^!/) but[substr(p[k], 2)]; else set[p[k]]
    }
    function under(path, in_set,   d) {
      if (path in in_set) return 1
      d = path
      while (sub(/\/[^\/]*$/, "", d)) if (d in in_set) return 1
      return 0
    }
    mode == "all" || (mode == "skip" ? !under($NF, set) || under($NF, but) : under($NF, set))
  ' "${@:2}"
}

# with_runs <name> <spec>: the spec of a step `runs` names, reading of scripts/ only the gate's own
# and what the step runs; an `only:` spec naming no path of scripts/ reads all of it.
with_runs() {
  local s spec="$2" mark=""
  [[ -n "${runs[$1]+named}" ]] || { echo "$spec"; return; }
  case "$spec" in
    all) spec="all-but:scripts" mark="!" ;;
    all-but:*) spec+=" scripts" mark="!" ;;
    only:*) ;;
    *) echo "$spec"; return ;;
  esac
  for s in $gate_scripts ${runs[$1]}; do spec+=" ${mark}scripts/$s"; done
  echo "$spec"
}

# kept_at <name> <unit> <spec>: where that pass is kept.
kept_at() {
  local name="$1" unit="$2" spec key
  spec="$(with_runs "$name" "$3")"
  key="$({
    read_by "$spec" "$tree_file" && cat "$logs/env" &&
      { [[ "${s_half_of[$name]:-}" != live ]] || echo "data ${SUZATARY_GATE_DATA:-}"; }
  } | sha256sum | cut -c1-40)" && printf '%s/%s/%s%s\n' "$kept_dir" "$name" "${unit:+${unit//\//%}/}" "$key"
}

reads_of() {
  local p
  case "$1" in
    all | unkept | crates | files:web/test | files:web/e2e) echo "$1" ;;
    only:?*) echo "$1" ;;
    all-but:?*)
      for p in ${1#all-but:}; do
        p="${p%/}"
        case "$p" in
          "" | . | :* | scripts | scripts/* | flake.nix | flake.lock)
            echo "merge-gate.sh: a step may not leave out $p" >&2
            exit 64
            ;;
        esac
      done
      echo "$1"
      ;;
    *) echo "merge-gate.sh: reads is all, all-but:<paths>, only:<paths>, crates, files:<dir> or unkept, not $1" >&2; exit 64 ;;
  esac
}

beside_of() {
  local what
  [[ "$1" != nothing ]] || { echo "$1"; return; }
  for what in ${1//,/ }; do
    case "$what" in
      stores | history | runners) ;;
      *) echo "merge-gate.sh: a step reads nothing, or stores, history and runners beside the tree, not $1" >&2; exit 64 ;;
    esac
  done
  echo "$1"
}

declare -A s_half_of=()
s_half=() s_lane=() s_name=() s_reads=() s_cmd=() s_group=()
lane=""
# step <half> <name> <reads> <beside> <command>...
step() {
  local half="$1" name="$2" reads beside
  reads="$(reads_of "${3//,/ }")" || exit 64
  beside="$(beside_of "$4")" || exit 64
  shift 4
  if ((list)); then
    # `<reads>~<fallback>`, a format the tests parse.
    local shown
    shown="$(with_runs "$name" "$reads")"
    [[ -z "${unit_fallback[$reads]:-}" ]] || shown+="~$(with_runs "$name" "${unit_fallback[$reads]}")"
    printf '%-7s %-15s %-7s %-16s %-50s %s\n' "$half" "$beside" "$lane" "$name" "${shown// /,}" "$*"
    return
  fi
  s_half_of[$name]="$half"
  s_half+=("$half") s_lane+=("$lane") s_name+=("$name") s_reads+=("$reads") s_cmd+=("$(printf '%q ' "$@")")
  s_group+=("$name")
}

together() {
  local i
  ((list)) && { echo "together $*"; return; }
  for i in "${!s_name[@]}"; do
    if [[ " $* " == *" ${s_name[i]} "* ]]; then s_group[i]="$1"; fi
  done
}

# Heavy steps take the machine one at a time, in the order named, which within a lane is the
# lane's own: two builds side by side ran the box (11 GB) out of memory.
s_heavy=() heavy_order=() s_after=() s_turn=()
heavy() {
  local name i
  ((list)) && { echo "heavy $*"; return; }
  for name; do
    for i in "${!s_name[@]}"; do
      if [[ "${s_name[i]}" == "$name" ]]; then s_heavy[i]=1 heavy_order+=("$i"); fi
    done
  done
}

# keyed_by_outputs <step>...: steps kept by the content of web-inputs' outputs, planned as they start.
late=()
keyed_by_outputs() {
  local name i
  ((list)) && { echo "keyed_by_outputs $*"; return; }
  for name; do
    for i in "${!s_name[@]}"; do
      if [[ "${s_name[i]}" == "$name" ]]; then late[i]=1; fi
    done
  done
}

# The passes step <i> made: a kept path, or an observed unit's key and its reads file (none for a
# unit another part ran).
passes() {
  local i="$1" line unit at reads narrowed
  while read -r line; do
    if [[ "$line" == "observe "* ]]; then
      read -r _ unit at <<<"$line"
      reads="$SUZATARY_E2E_READS/$(basename "$unit" .test.ts)"
      [[ -e "$reads" ]] || continue
      narrowed="$(node scripts/gate-units.mjs narrow "$at" "$reads")" &&
        echo "$(kept_at "${s_name[i]}" "$unit" "all-but:$narrowed") $reads"
    else
      echo "$line"
    fi
  done <<<"${todo_kept[i]}"
}

# In its lane's shell, so a step that exports hands the value on; without the heavy lock's
# descriptor, so nothing a step leaves running holds it.
run_step() {
  local i="$1" name="${s_name[$1]}" start=$SECONDS code took of=""
  tree_file="$logs/tree"
  [[ -z "${late[i]:-}" || -z "${head:-}" ]] || plan_late "$i"
  if [[ -n "${hit[i]:-}" ]]; then
    if [[ "$name" == "$outputs_maker" && -s "$(head -1 <<<"${kept[i]}").outputs" ]]; then
      cp "$(head -1 <<<"${kept[i]}").outputs" "$logs/$name.outputs"
    fi
    : >"$logs/$name.kept"
    echo "==> $name: kept, its inputs passed on $(head -1 <<<"${kept[i]}" | xargs tail -1 | cut -d' ' -f2-)" >&2
    printf '%-16s ok  kept\n' "$name" >"$logs/$name.row"
    return
  fi
  if [[ -n "${s_heavy[i]:-}" ]]; then
    if [[ -n "${s_after[i]:-}" && ! -e "$logs/${s_after[i]}.row" ]]; then
      echo "==> $name waits for its turn, after ${s_after[i]}" >&2
      flock "$logs/${s_after[i]}.turn" true
    fi
    exec 7>>"$heavy_lock"
    flock -n 7 || { echo "==> $name waits for the heavy step $(cat "$heavy_lock")" >&2; flock 7; }
    echo "$name" >"$heavy_lock"
    (((SECONDS - start) == 0)) || of=" (waited $((SECONDS - start))s)"
    start=$SECONDS
  fi
  echo "==> $name (${s_lane[i]} lane)" >&2
  if [[ "${s_half[i]}" == tree ]]; then local -x SUZATARY_INSTANCE="$logs/no-data-tree/instance.toml"; fi
  if [[ "${s_reads[i]}" == "$observed" ]]; then local -x SUZATARY_E2E_READS="$logs/reads-$name"; fi
  if [[ -n "${SUZATARY_GATE_EVIDENCE:-}" ]]; then
    local -x SUZATARY_E2E_SHOTS="$SUZATARY_GATE_EVIDENCE/$name-$evidence_head"
    rm -rf "$SUZATARY_E2E_SHOTS"
  fi
  [[ -z "${unread[i]:-}" ]] || of+=" (whole: its units could not be read)"
  if [[ -n "${todo_units[i]:-}" ]]; then
    local -x SUZATARY_GATE_UNITS="${todo_units[i]}"
    of+=" ($(wc -w <<<"${todo_units[i]}") of $(wc -w <<<"${units[i]}") units)"
    echo "==> $name runs the units whose inputs moved: ${todo_units[i]}" >&2
  fi
  if [[ -n "${SUZATARY_GATE_RUN:-}" ]]; then "$SUZATARY_GATE_RUN" "$name"; else eval "${s_cmd[i]}"; fi >"$logs/$name" 2>&1 8>&- 7>&-
  code=$? took=$((SECONDS - start))
  [[ -z "${s_heavy[i]:-}" ]] || exec 7>&-
  [[ -z "${SUZATARY_GATE_EVIDENCE:-}" ]] || evidence "$name" "$code"
  # Under the train's `cache`, a 75 is a build no cache held (nix-out.sh's `missed`): no verdict.
  if ((code == 75 && ${#cached[@]})); then
    printf '%-16s missed (75)  %4ds%s\n' "$name" "$took" "$of" >"$logs/$name.row"
    : >"$logs/$name.missed"
  else
    printf '%-16s %s  %4ds%s\n' "$name" "$([ "$code" -eq 0 ] && echo ok || echo "FAILED ($code)")" "$took" "$of" >"$logs/$name.row"
  fi
  [[ -z "${s_turn[i]:-}" ]] || flock -u "${s_turn[i]}"
  if [ "$code" -eq 0 ]; then
    [[ -z "${todo_kept[i]:-}" ]] || passes "$i" >"$logs/$name.pass"
    [[ "$name" != "$outputs_maker" ]] || outputs_now >"$logs/$name.outputs" || rm -f "$logs/$name.outputs"
  elif [[ ! -e "$logs/$name.missed" ]]; then
    : >"$logs/$name.failed"
  fi
  {
    flock 9
    echo "==> $name: $(cut -c18- "$logs/$name.row")" >&2
    cat "$logs/$name" >&2
  } 9>"$logs/.print"
}

run_lane() {
  local i
  for i in "${!s_name[@]}"; do
    if [[ "${s_half[i]}" == "$1" && "${s_lane[i]}" == "$2" ]] && chosen "$i"; then run_step "$i"; fi
  done
}
# A heavy step's turn: a lock on `<step>.turn`, taken before the lanes start, released with its row.
run_half() {
  local l i fd turn=""
  s_after=() s_turn=()
  if [[ "$lanes" == weighted ]]; then
    for i in "${heavy_order[@]}"; do
      if [[ "${s_half[i]}" == "$1" && -z "${hit[i]:-}" ]] && chosen "$i"; then
        s_after[i]="$turn" turn="${s_name[i]}"
        exec {fd}>"$logs/${s_name[i]}.turn" && flock "$fd" && s_turn[i]=$fd
      fi
    done
  fi
  for l in $(for i in "${!s_name[@]}"; do [[ "${s_half[i]}" != "$1" ]] || echo "${s_lane[i]}"; done | awk '!seen[$0]++'); do
    [[ "$l" == quiet ]] && continue
    group_start run_lane "$1" "$l"
    [[ "$lanes" == weighted ]] || group_wait "$group"
  done
  for l in "${groups[@]}"; do group_wait "$l"; done
  group_start run_lane "$1" quiet
  group_wait "$group"
  for fd in "${s_turn[@]}"; do exec {fd}>&-; done
}

# shellcheck source=scripts/nix-out.sh
. "$root/scripts/nix-out.sh"

target_dir="${CARGO_TARGET_DIR:-$root/app/target}"

if ((!planning)) && [[ -z "${SUZATARY_GATE_RUN:-}" ]]; then
  # Always off: a flip rebuilds the workspace's crates.
  export CARGO_INCREMENTAL=0

  free_gb() { df --output=avail -BG "$root" | tail -1 | tr -dc '0-9'; }
  if ! root_environment "$(git rev-parse --path-format=absolute --git-common-dir)/gate-roots/environment"; then
    echo "==> could not root the environment this gate runs in, so it collects nothing: not starting" >&2
    exit 75
  fi
  # A cold gate grows the disk by about 10 GB, and a full disk stops the triage pass.
  if [ "$(free_gb)" -lt 16 ]; then
    echo "==> $(free_gb) GB free: clearing $target_dir/debug for a cold build" >&2
    rm -rf "$target_dir/debug"
    if [ "$(free_gb)" -lt 12 ]; then
      echo "==> only $(free_gb) GB free after clearing the debug target: not starting a cold gate that needs 12" >&2
      exit 75
    fi
  fi
fi

outputs_maker=web-inputs
# The tree entry (a path no checkout holds) of each output of web-inputs, by the variable that
# names its store path.
declare -A output_at=([SUZATARY_WIRE_TS]=web/src/wire/generated [SUZATARY_PRODROME_WASM]=web/modules/prodrome
  [SUZATARY_VIEWS_WASM]=web/modules/views [SUZATARY_TYPST_WASM]=web/modules/typst [SUZATARY_PRODROME_CONFORMANCE]=web/modules/vectors
  [SUZATARY_FRAMEWORK_WEB]=web/src/prosopon)
# What the steps never read; app/cli/tests/guards/merge_gate.rs holds the sources to it.
# `cli_only`: files every Rust and web unit skips unless crate_reads declares one for it.
cli_only=CHANGELOG.md,changelog.d,CLAUDE.md,app/release.toml
rust_base=web/src,web/test,web/e2e,web/typst,android,docs,memory
rust=all-but:$rust_base,$cli_only
web_app_skips=app/cli/src,app/cli/tests,app/io-access/src,app/io-local/src,app/io-typeset/src,app/io-chains/src,app/io-model/src,app/io-mail/src,app/io-sources/src,app/os/src,app/plugin/src,app/plugin/tests,app/plugin-fence/src,app/plugin-fence/wit,app/plugin-fence/wit-old,app/plugin-fence/wit-previous,app/plugin-ics/src,app/plugin-ics/tests,app/server/src,app/tooling/src,app/tooling/tests,app/wit/plugin.wit,app/wit/v0.4/plugin.wit,app/wit/v0.5/plugin.wit,app/wit/v0.6/plugin.wit,app/wit/v0.7/plugin.wit,app/wit/actor.wit
web=all-but:android,docs,memory,$cli_only,$web_app_skips
# build-web and nix-web read `web/`, the scripts `runs` names and the flake; the Rust of `app` reaches
# them only as web-inputs' outputs, by content (`keyed_by_outputs`). `suzatary-web`'s fileset holds
# nothing else, and merge_gate.rs checks it against this key.
web_bundle=only:web

# Paths a member's tests read beyond its cargo dependencies; merge_gate.rs checks them.
crate_reads=(suzatary=app suzatary=CLAUDE.md suzatary-services=app/plugin-ics/plugin.toml suzatary-io-local=CLAUDE.md suzatary-io-typeset=app/api/tests/web suzatary-wasm=app/io-chains/tests/fixtures/written-0.11 suzatary-plugin=app/io-mail/tests/fixtures suzatary-tooling=app/release.toml suzatary-tooling=CHANGELOG.md)
# What every unit skips unless it declares the path, and the step's reads when its graph cannot
# be read.
rust_skips="${rust#all-but:}" web_skips="${web#all-but:}"
declare -A unit_base=(
  [crates]="${rust_skips//,/ }"
  [files:web/test]="android docs memory ${cli_only//,/ } app"
  [files:web/e2e]="android docs memory ${cli_only//,/ } app"
)
declare -A unit_fallback=([crates]="all-but:${rust_base//,/ }" [files:web/test]="${web//,/ }" [files:web/e2e]=all)
((!list)) || echo "cli_only $cli_only"
# unit_scopes: where a test file's imports can lead. unit_shared: what units read with no import
# naming it; `<test>=<path>` is read by that unit alone (the bundle law builds the page's and the
# worker's bundles from web/src and reads their modules).
declare -A unit_scopes=([web/test]="web/src web/test web/e2e" [web/e2e]="web/src web/test web/e2e")
declare -A unit_shared=([web/test]="web/src/view/tokens.ts web/test/e2estores.test.ts=web/e2e web/test/bundle.test.ts=web/src web/test/framework.test.ts=web/src web/test/stored14.test.ts=web/test/v14 app/api/tests/web app/io-chains/tests/fixtures" [web/e2e]="web/src web/e2e/typstbench.ts web/e2e/painter.test.ts=web/e2e/painterlaws.ts web/e2e/toy.test.ts=web/e2e/toyapp.ts")
# A scene file's pass is keyed by its imports and what its tabs fetched (web/e2e/harness.ts,
# SUZATARY_E2E_READS): a page fetches a chunk, or the pages' module (`scene_later`), when it runs it.
observed=files:web/e2e
# A unit reads an output's entry when its files name the variable (gate-units.mjs --loads).
loads_of() { local var; for var; do printf '%s=%s ' "${output_at[$var]}" "$var"; done; }
declare -A unit_loads=([files:web/test]="$(loads_of SUZATARY_PRODROME_WASM SUZATARY_VIEWS_WASM SUZATARY_TYPST_WASM SUZATARY_PRODROME_CONFORMANCE)"
  [files:web/e2e]="$(loads_of SUZATARY_PRODROME_CONFORMANCE)")
# Every page loads the prodrome and typst modules as it starts; the views module, when it runs a page.
scene_later=("${output_at[SUZATARY_VIEWS_WASM]}")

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

# What a step runs of scripts/: a step `runs` names reads of scripts/ only the gate's own
# (gate_scripts) and its entry, and one it does not name reads all of it, as the cargo steps do,
# since the Rust sources name most scripts. A guard (gate_scripts.rs) holds each entry to what the
# step's command reaches through the gate's functions and the scripts they name, and to the
# scripts flake.nix and nix/ name when it builds a Nix output.
gate_scripts="merge-gate.sh background.sh groups.sh nix-out.sh gate-units.mjs"
nix_scripts="app-builds.sh build-web.sh followed.sh secret-rules.toml sign-apk.sh typst-packages.mjs wasm-ceiling.sh web-inputs.sh web-static.sh wire.sh"
declare -A runs=(
  [fence-plugin]="$nix_scripts" [web-inputs]="$nix_scripts" [build-web]="$nix_scripts"
  [web-test]="web-test.sh gen-tokens.mjs $nix_scripts" [e2e]="web-e2e.sh durations.sh e2e-servers.sh e2e-part.sh app-build.sh $nix_scripts"
  [nix-web]="$nix_scripts" [nix-module]="$nix_scripts" [release-free]="release-free.sh $nix_scripts"
)

lane=check
step tree fmt           $rust nothing   cargo fmt --manifest-path app/Cargo.toml --all --check
step tree clippy          $rust nothing   clippy_all
step tree clippy-fixture  $rust nothing   clippy_all --features suzatary/fixture --features suzatary-tooling/seams
step tree doc             $rust nothing   env RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path app/Cargo.toml -q --workspace --no-deps --features suzatary/fixture
lane=tests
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
step tree build           $rust nothing   build_once
# The plugin host's fences against hostile components (app/plugin/tests/fence.rs); loopback only.
# shellcheck disable=SC2329
suzatary_fence() {
  { [[ -n "${SUZATARY_FENCE_PLUGINS:-}" ]] || SUZATARY_FENCE_PLUGINS="$(nix_out suzatary-plugin-fence)"; } &&
    export SUZATARY_FENCE_PLUGINS
}
step tree fence-plugin    $rust runners   suzatary_fence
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
step tree test            crates nothing  rust_test
# shellcheck disable=SC2329
rust_test_fixture() { units_test test-fixture "${fixture_tests[@]}"; }
step tree test-fixture    crates nothing  rust_test_fixture
# The script guards build their crate and the testkit: they skip other members but manifests.
script_guards_reads="$rust,$(git ls-files -- app | awk -F/ 'NF > 2 && $2 != "script-guards" && $2 != "testkit" && $3 != "Cargo.toml" { print $1 "/" $2 "/" $3 }' | LC_ALL=C sort -u | paste -sd, -)"
step tree script-guards   "$script_guards_reads" nothing cargo_app test -q --workspace --test script-guards
step tree guards          all nothing     cargo_app test -q --workspace --test guards
step tree plugin-fence    $rust nothing   cargo_app test -q --workspace --test fence
step tree plugin-sync     $rust nothing   cargo_app test -q --workspace --test plugin
# The reference plugin's bundle, held to the host's admission laws over its tapes by the tree's own
# binary, as a plugin's author runs `.#plugin-check`.
# shellcheck disable=SC2329
plugin_check() { tree_app plugin check "$(nix_out suzatary-plugins)/ics"; }
step tree plugin-check    $rust runners   plugin_check
lane=web
# Exported to the lane's later steps; Nix builds them, outside the cargo lock. The dependency
# builds the store holds are rooted too: no output holds them.
# shellcheck disable=SC1091,SC2329
web_inputs() {
  local deps
  web_outputs || return
  for deps in suzatary-wasm-deps suzatary-wasm-libs suzatary-views-wasm-libs suzatary-model-deps; do nix_held "$deps" >/dev/null || true; done
  . scripts/web-inputs.sh
}
# publication.yml pushes these outputs for the live half.
# shellcheck disable=SC2329
web_outputs() {
  local o v outs=()
  for o in "${web_outputs[@]}"; do outs+=("$(in_build "$SUZATARY_WASM" "${o#*=}")"); done
  nix_outs "${outs[@]}" || return
  for o in "${web_outputs[@]}"; do
    v="$(nix_out "$(in_build "$SUZATARY_WASM" "${o#*=}")")" || return
    export "${o%%=*}=$v"
  done
}
web_outputs=(SUZATARY_WIRE_TS=suzatary-web-ts SUZATARY_PRODROME_CONFORMANCE=suzatary-vector-json
  SUZATARY_PRODROME_WASM=suzatary-wasm SUZATARY_VIEWS_WASM=suzatary-views-wasm SUZATARY_TYPST_WASM=suzatary-typst-wasm
  SUZATARY_FRAMEWORK_WEB=suzatary-framework-web)
# in_build <build> <output>: the output in that wasm build (flake.nix's wasmBuilds).
in_build() { case "$1 $2" in "development suzatary-wasm" | "development suzatary-views-wasm") echo "$2-dev" ;; *) echo "$2" ;; esac; }
# content_digest <dir>: a hash of the names and bytes of the files under <dir>, through links, so
# a rebuild with the same files has the same one though its store path is another.
content_digest() {
  (cd -P "$1" && find -L . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum | sha256sum | cut -d' ' -f1)
}
# outputs_now: one tree entry per output as it stands. A stub run's are the lines of the file beside it.
outputs_now() {
  local var dir
  if [[ -n "${SUZATARY_GATE_RUN:-}" ]]; then [[ ! -e "$SUZATARY_GATE_RUN.outputs" ]] || cat "$SUZATARY_GATE_RUN.outputs"; return; fi
  web_outputs >/dev/null || return
  for var in "${!output_at[@]}"; do
    dir="${!var}" && [[ -d "$dir" ]] || return
    printf '100644 blob %s\t%s\n' "$(content_digest "$dir")" "${output_at[$var]}" || return
  done
}
# What gate.yml's `build-<name>` jobs build once per tree (`--list`: `build <name> <output>...`).
declare -A builds=([app]="suzatary suzatary-plugins")
for o in "${web_outputs[@]#*=}"; do builds[web]+=" $o" builds[web-dev]+=" $(in_build development "$o")"; done
((!list)) || for name in "${!builds[@]}"; do echo "build $name ${builds[$name]# }"; done
step tree web-inputs      $web runners    web_inputs
# One zone on a train (UTC+14, where a test reading the device's zone fails most hours), all nightly.
# shellcheck disable=SC2329
web_units() { if ((nightly)); then scripts/web-test.sh; else SUZATARY_WEB_ZONES=Pacific/Kiritimati scripts/web-test.sh; fi; }
step tree web-test        files:web/test runners web_units
step tree build-web       $web_bundle runners scripts/build-web.sh
lane=quiet
# The fixture is app-build.sh --fixture's, which web-e2e.sh builds and `build` built once.
# shellcheck disable=SC2329
e2e_scenes() {
  local scenes=() unit
  for unit in ${SUZATARY_GATE_UNITS:-}; do scenes+=("$(basename "$unit" .test.ts)"); done
  # A kept build-web left no bundle in this checkout.
  [[ ! -e "$logs/build-web.kept" ]] || scripts/build-web.sh >/dev/null || return
  SUZATARY_E2E_DURATIONS="$kept_dir/durations/e2e" scripts/web-e2e.sh "${scenes[@]}"
}
step tree e2e             files:web/e2e runners e2e_scenes
# fence-plugin exports the components the plugin tests load.
together fence-plugin plugin-fence plugin-sync
lane=nix
# HEAD's public tree, built as the roots run builds it, so a file it needs from the private history
# is red here. It reads all but the export-ignore paths save the changelog and the attributes.
private="$(sed -n 's#^/\(.*\) export-ignore$#\1#p' .gitattributes 2>/dev/null | sed 's#/\*\*$##' |
  grep -vxF -e CHANGELOG.md -e .gitattributes | paste -sd, -)"
public_reads="all-but:${private:+$private,}docs,memory,android"
# Exports SUZATARY_DEPLOY_BIN by store path, never `gate-roots/public-bin`, a link every
# checkout's gate moves. Unset until the build succeeds, so a reader after a failed one fails.
# shellcheck disable=SC2329
public_tree() {
  local tree
  unset SUZATARY_DEPLOY_BIN SUZATARY_DEPLOY_TREE
  tree="$(scripts/public-tree.sh --store HEAD)" &&
    scripts/app-builds.sh "${cached[@]}" "$tree" "$(git rev-parse --path-format=absolute --git-common-dir)/gate-roots/public-" &&
    SUZATARY_DEPLOY_BIN="$(nix build "$tree#suzatary" --no-link "${fetched[@]}" --print-out-paths ||
      missed "$tree#suzatary")/bin/suzatary" &&
    SUZATARY_DEPLOY_TREE="$tree" &&
    export SUZATARY_DEPLOY_BIN SUZATARY_DEPLOY_TREE
}
step tree public-tree     "$public_reads" runners public_tree
# shellcheck disable=SC2329
nix_web() { nix_out suzatary-web >/dev/null; }
step tree nix-web         $web_bundle runners nix_web
# web-inputs writes web/src/wire/generated and the modules, which these read, and e2e serves the
# bundle build-web writes to web/dist: none of it is in the tree.
keyed_by_outputs web-test build-web e2e nix-web
# shellcheck disable=SC2329
nix_module() {
  nix build --no-link ".#checks.$(nix eval --impure --raw --expr builtins.currentSystem).suzatary-module"
  # The publication's two jobs build the train's tool from the flake, so a change that breaks it fails here.
  nix build --no-link .#suzatary-tooling
}
step tree nix-module      all runners     nix_module
step tree release-free    $rust nothing   scripts/release-free.sh
# Unkept: it reads the store and the daemon and writes under the cache.
# shellcheck disable=SC2329
deployed_shape() { scripts/deployed-shape.sh "${cached[@]}"; }
step tree deployed-shape  unkept runners  deployed_shape
lane=history
# Unkept: what it reads beside the tree is a function of origin/master; without it, that part passes.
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
step tree changelog       unkept history  changelog_entry

# Kept by the code that reads the data and, under the train, by the stores' digest it hands
# (SUZATARY_GATE_DATA); merge_gate.rs holds the list to the paths their sources name.
live_reads=(CLAUDE.md app/Cargo.toml app/Cargo.lock app/wit app/address app/base app/record app/release
  app/store app/skeleton app/signatures app/todo app/plan app/held app/memory app/mail app/health app/triage
  app/services app/grant app/google app/connect app/inbox app/conversations app/lines app/topics app/digest app/stores app/cards app/secretary app/api app/server app/os app/io-access app/io-local app/io-typeset app/io-chains app/io-model app/io-mail app/io-sources app/plugin app/plugin-ics/Cargo.toml app/plugin-ics/plugin.toml
  app/plugin-fence/Cargo.toml app/wasm/Cargo.toml app/cli/Cargo.toml app/cli/src
  app/cli/tests/common app/cli/tests/this_box.rs app/cli/tests/all.rs
  app/testkit app/script-guards/Cargo.toml app/pages/Cargo.toml app/tooling tokens.typ
  web/static/tokens.css
  web/static/style.css)
for module in "${live_modules[@]}"; do live_reads+=("app/cli/tests/$module.rs"); done
live_only="only:$(IFS=,; echo "${live_reads[*]}")"
# The live half's instance file, exported to the command; a step with none skips, naming the path.
# shellcheck disable=SC2329
on_instance() (
  instance="${SUZATARY_INSTANCE:-$root/instance.toml}"
  [[ -f "$instance" ]] || { echo "skipped: no instance file at $instance"; exit 0; }
  SUZATARY_INSTANCE="$instance" "$@"
)
# Lanes of their own, not `heavy`: their test runs overlap, and cargo's lock lets one compile at a time.
lane=live-pins
# The tree's own binary, not the deployed one, holds each chain to its pin (`pins.toml`).
step live live            $live_only stores on_instance tree_app verify --pins
lane=live-all
step live live-all        $live_only stores cargo_app test -q --workspace --test all -- "${live_modules[@]/%/::}"
lane=live-guards
# The guards that read beyond the public tree (merge_gate.rs holds the list); gate.yml judges the
# rest. Unkept: the leak guard reads every tracked file.
mapfile -t box_guards < <(grep -v '^#' app/cli/tests/guards/on-the-box.txt)
step live live-guards     unkept stores  cargo_app test -q --workspace --test guards --test script-guards -- --exact "${box_guards[@]}"
# The unit tests that read the live chain (`live_web_units`, which merge_gate.rs holds) and the
# scenes over a copy of the data tree; the scenes read the server's code, hence the reads.
live_web_units=(web/test/wasm.test.ts)
live_scenes=(pages)
# HEAD's public tree's fixture binary, which publication.yml pushes (no cache holds the private tree's).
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
  instance="${SUZATARY_INSTANCE:-$root/instance.toml}"
  web_outputs && . scripts/web-inputs.sh || exit
  if ((nightly)); then
    scripts/web-test.sh || exit
  else
    SUZATARY_GATE_UNITS="${live_web_units[*]}" web_units || exit
  fi
  [[ -f "$instance" ]] || { echo "web-live: the scenes skipped: no instance file at $instance"; exit 0; }
  public_fixture || exit
  scripts/build-web.sh >/dev/null && SUZATARY_E2E_LIVE="$instance" scripts/web-e2e.sh "${live_scenes[@]}"
)
lane=live-web
step live web-live        all-but:android,docs,memory,$cli_only stores,runners web_live
lane=deploy
# The deploy's build, so the deploy of this commit finds every output in the store. The two steps
# after it run $SUZATARY_DEPLOY_BIN in a subshell, so a missing binary fails the step, not the lane.
step live deploy-build    unkept runners  public_tree
# Dry: it commits nothing and reaches no remote.
# shellcheck disable=SC2329
push_dry() (
  "$(nix_out suzatary-tooling)/bin/train" data-push dry --with "${SUZATARY_DEPLOY_BIN:?deploy-build made no binary}"
)
step live push-dry        unkept stores  on_instance push_dry
# As a publish checks it, the deployed app the matcher, so no leaking tree lands and none weakens it.
# shellcheck disable=SC2329
public_check() (
  bin="$(scripts/app-bin.sh --deployed)/bin/suzatary" || exit
  SUZATARY_BIN="$bin" \
    scripts/public-tree.sh --check --strict "${SUZATARY_DEPLOY_TREE:?deploy-build made no tree}"
)
step live public-check    unkept stores  on_instance public_check

# In the order they take the machine: the one with the most work behind it in its lane first.
heavy build web-inputs public-tree clippy clippy-fixture doc web-live deploy-build

((list)) && exit 0

for name in ${only//,/ }; do
  for i in "${!s_name[@]}"; do
    if [[ "${s_name[i]}" == "$name" ]] && selected "${s_half[i]}"; then continue 2; fi
  done
  echo "merge-gate.sh: --steps names $name, which is no step of the ${halves[*]} half" >&2
  exit 64
done

# What a step's units read together: each skips its kind's base but the paths a unit declares.
# A step that is no unit step reads what it declares.
as_one() {
  local p d kept=()
  case "$1" in
    crates)
      for p in ${unit_base[crates]}; do
        for d in "${crate_reads[@]#*=}"; do [[ "$p" == "$d" || "$p" == "$d/"* ]] && continue 2; done
        kept+=("$p")
      done
      echo "all-but:${kept[*]}"
      ;;
    files:*)
      for p in ${unit_shared[${1#files:}]:-}; do
        [[ "$p" == *=* ]] || for d in ${unit_base[$1]}; do [[ "$p" == "$d" || "$p" == "$d/"* ]] && kept+=("!$p"); done
      done
      echo "all-but:${unit_base[$1]} ${kept[*]}"
      ;;
    *) echo "$1" ;;
  esac
}

# --affected: a chosen step's verdict can differ from <rev>'s only if it reads a path HEAD changes
# from it, or reads beside the tree (`unkept`). A path git quotes matches no skip, so it is read.
if [[ -n "$affected" ]]; then
  changed="$(git -c core.quotePath=false diff --no-renames --name-only "$affected" HEAD)" || exit 75
  for i in "${!s_name[@]}"; do
    chosen "$i" || continue
    if [[ "${s_reads[i]}" == unkept ]]; then
      echo "${s_name[i]} reads beside the tree"
    elif [[ -n "$changed" ]]; then
      read_paths="$(read_by "$(with_runs "${s_name[i]}" "$(as_one "${s_reads[i]}")")" <<<"$changed")" || exit 75
      # A change cannot tell whether the outputs moved, so a step keyed by them reads what builds them.
      if [[ -z "$read_paths" && -n "${late[i]:-}" ]]; then
        for j in "${!s_name[@]}"; do
          [[ "${s_name[j]}" != "$outputs_maker" ]] ||
            read_paths="$(read_by "$(with_runs "$outputs_maker" "${s_reads[j]}")" <<<"$changed")" || exit 75
        done
      fi
      [[ -z "$read_paths" ]] || echo "${s_name[i]} reads ${read_paths%%$'\n'*}"
    fi
  done
  exit 0
fi

# One `<unit>\t<the paths it skips>` line each, or a failure, saying why on stderr, when the graph
# cannot be read. It reads the tree alone: the generated wire and the framework's runtime, which no checkout holds before
# web-inputs, are external.
generated_wire=('--external:*/generated/wire' '--external:*/generated/payload' '--external:*/generated/pages' '--external:*/generated/viewtree' '--external:./prosopon/*' '--external:../prosopon/*' '--external:../src/prosopon/*')
units_for() {
  local i="$1" dir
  case "${s_reads[i]}" in
    crates)
      cargo metadata --manifest-path app/Cargo.toml --no-deps --format-version 1 --offline \
        >"$logs/metadata" &&
        node scripts/gate-units.mjs crates "$logs/metadata" "$root" "$logs/tree" \
          --base ${unit_base[crates]} -- "${crate_reads[@]}"
      ;;
    files:web/e2e)
      # The app's metafile names its dynamically loaded chunks; the other bundles every page loads.
      esbuild web/e2e/*.test.ts --bundle --platform=node --format=esm --log-level=error "${generated_wire[@]}" \
        --external:./prodrome.js --external:./typst.js --metafile="$logs/web/e2e.meta" \
        --outdir="$logs/web/e2e.bundle" >/dev/null &&
        esbuild app=web/src/main.ts --bundle --splitting --format=esm --log-level=error "${generated_wire[@]}" \
          --external:./prodrome.js --external:./typst.js --external:./views.js --define:__DEV__=false \
          --metafile="$logs/app.meta" --outdir="$logs/app.bundle" >/dev/null &&
        esbuild web/src/boot.ts web/src/sw.ts web/src/typst/worker.ts web/src/stores/worker.ts --outbase=web/src \
          --bundle --format=esm --log-level=error "${generated_wire[@]}" --external:./prodrome.js --external:./typst.js \
          --define:__DEV__=false --define:__PRELOAD__='[]' --define:__CHUNKS__='[]' \
          --metafile="$logs/static.meta" --outdir="$logs/static.bundle" >/dev/null &&
        node scripts/gate-units.mjs scenes "$logs/web/e2e.meta" "$logs/tree" web/e2e \
          --app "$logs/app.meta" --static "$logs/static.meta" --later "${scene_later[@]}" \
          --scope ${unit_scopes[web/e2e]} --shared ${unit_shared[web/e2e]} --base ${unit_base[files:web/e2e]} \
          --loads ${unit_loads[files:web/e2e]}
      ;;
    files:*)
      dir="${s_reads[i]#files:}"
      esbuild "$dir"/*.test.ts --bundle --platform=node --format=esm --log-level=error "${generated_wire[@]}" \
        --external:./prodrome.js --external:./typst.js --metafile="$logs/$dir.meta" \
        --outdir="$logs/$dir.bundle" >/dev/null &&
        node scripts/gate-units.mjs files "$logs/$dir.meta" "$logs/tree" "$dir" \
          --scope ${unit_scopes[$dir]} --shared ${unit_shared[$dir]:-} --base ${unit_base[${s_reads[i]}]} \
          --loads ${unit_loads[${s_reads[i]}]}
      ;;
  esac
}

# One file of each content in the directory <dir>, if there is one: a unit's passes record the
# same reads on many trees, and each distinct set is narrowed and keyed once.
distinct() {
  [[ -d "$1" ]] || return 0
  find "$1" -maxdepth 1 -type f -exec sha256sum {} + | sort -k1,1 -u | cut -c67-
}

# Sets `kept`/`units` and `todo_kept`/`todo_units` (no pass yet; empty: the step runs whole).
plan_step() {
  local i="$1" lines unit skips path n=0 todo=0 k specs=() at reads narrowed
  if [[ "${s_reads[i]}" == crates || "${s_reads[i]}" == files:* ]]; then
    if lines="$(units_for "$i" 2>"$logs/${s_name[i]}.units")" && [[ -n "$lines" ]]; then
      while IFS=$'\t' read -r unit skips; do
        specs+=("$unit" "all-but:$skips")
      done <<<"$lines"
    else
      unread[i]=1
      echo "==> ${s_name[i]}: its units could not be read, so it runs whole:" >&2
      head -n 20 "$logs/${s_name[i]}.units" | sed 's/^/    /' >&2
    fi
  fi
  ((${#specs[@]})) || specs=("" "${unit_fallback[${s_reads[i]}]:-${s_reads[i]}}")
  kept[i]="" units[i]="" todo_kept[i]="" todo_units[i]=""
  for ((k = 0; k < ${#specs[@]}; k += 2)); do
    unit="${specs[k]}"
    if [[ -n "$unit" && "${s_reads[i]}" == "$observed" ]]; then
      # Kept under any set of reads the unit was seen to make.
      at="$logs/observe-${s_name[i]}-${unit//\//%}.skips"
      echo "${specs[k + 1]#all-but:}" >"$at"
      path=""
      if ((!full)); then
        while IFS= read -r reads; do
          narrowed="$(node scripts/gate-units.mjs narrow "$at" "$reads")" &&
            path="$(kept_at "${s_name[i]}" "$unit" "all-but:$narrowed")" || return 1
          [[ ! -s "$path" ]] || break
          path=""
        done < <(distinct "$kept_dir/${s_name[i]}/${unit//\//%}/reads")
      fi
      n=$((n + 1)) units[i]+="$unit "
      if [[ -n "$path" ]]; then
        kept[i]+="$path"$'\n'
      else
        todo=$((todo + 1)) todo_kept[i]+="observe $unit $at"$'\n' todo_units[i]+="$unit "
      fi
      continue
    fi
    path="$(kept_at "${s_name[i]}" "$unit" "${specs[k + 1]}")" || return 1
    n=$((n + 1)) kept[i]+="$path"$'\n' units[i]+="${unit:+$unit }"
    if ((full)) || [[ ! -s "$path" ]]; then
      todo=$((todo + 1)) todo_kept[i]+="$path"$'\n' todo_units[i]+="${unit:+$unit }"
    fi
  done
  kept[i]="${kept[i]%$'\n'}" todo_kept[i]="${todo_kept[i]%$'\n'}"
  units[i]="${units[i]% }" todo_units[i]="${todo_units[i]% }"
  ((todo < n)) || todo_units[i]=""
}

# Plans a step keyed by outputs on the tree with their entries added, which `tree_file` stays until
# the step ends, for its pass. An output it cannot name makes it run whole and keep no pass.
plan_late() {
  local i="$1" name="${s_name[$1]}" memo="$logs/$outputs_maker.outputs" outputs planned=""
  if { [[ -s "$memo" ]] && outputs="$(<"$memo")"; } || outputs="$(outputs_now)"; then
    { cat "$logs/tree"; [[ -z "$outputs" ]] || printf '%s\n' "$outputs"; } >"$logs/tree+$name"
    tree_file="$logs/tree+$name"
    plan_step "$i" && planned=1
  else
    echo "==> $name: the outputs it loads could not be named, so it runs whole" >&2
  fi
  if [[ -z "$planned" ]]; then
    kept[i]="" todo_kept[i]="" todo_units[i]=""
  elif [[ -z "${todo_kept[i]}" ]]; then
    hit[i]=1
  fi
}

# Decided once: a `together` partner runs whole when another runs; a unit step, its moved units.
kept=() hit=() units=() todo_kept=() todo_units=() unread=()
eligible() { [[ "${s_reads[$1]}" != unkept ]] && chosen "$1"; }
if why="$(keeping)"; then
  head="$(git rev-parse HEAD)"
  snapshot || { echo "==> could not read HEAD's tree to name the steps' inputs: not starting" >&2; exit 75; }
  declare -A active=()
  for i in "${!s_name[@]}"; do
    eligible "$i" && [[ -z "${late[i]:-}" ]] || continue
    plan_step "$i" || { echo "==> could not name ${s_name[i]}'s inputs: not starting" >&2; exit 75; }
    [[ -z "${todo_kept[i]}" ]] || active["${s_group[i]}"]=1
  done
  for i in "${!kept[@]}"; do
    [[ -z "${todo_kept[i]}" ]] || continue
    if [[ "${s_reads[i]}" == crates || "${s_reads[i]}" == files:* || -z "${active[${s_group[i]}]:-}" ]]; then
      hit[i]=1
    else
      todo_kept[i]="${kept[i]}"
    fi
  done
else
  head=""
  echo "==> no pass is read or kept: ${why}" >&2
fi
# Set after the snapshot, so it is in no key.
((!full)) || export SUZATARY_GUARD_FULL=1

failures=() missed=()
for half in "${halves[@]}"; do run_half "$half"; done
# A pass is kept only if the checkout is still the tree its key named.
if [[ -n "$head" ]]; then
  if [[ "$(git rev-parse HEAD)" == "$head" ]] && keeping >/dev/null; then
    for pass in "$logs"/*.pass; do
      [[ -e "$pass" ]] || continue
      made="${pass##*/}"
      while read -r file reads; do
        mkdir -p "${file%/*}" && printf 'ok %s %s\n' "$head" "$(date -u +%FT%TZ)" >>"$file"
        [[ ! -s "$logs/${made%.pass}.outputs" ]] || cp "$logs/${made%.pass}.outputs" "$file.outputs"
        [[ -z "$reads" ]] || { mkdir -p "${file%/*}/reads" && cp "$reads" "${file%/*}/reads/${file##*/}"; }
      done <"$pass"
    done
  else
    echo "==> the checkout moved during the gate: no pass is kept" >&2
  fi
fi
echo >&2
for i in "${!s_name[@]}"; do
  if ! selected "${s_half[i]}"; then
    printf '%-16s skipped (%s half)\n' "${s_name[i]}" "${s_half[i]}" >&2
  elif ! chosen "$i"; then
    printf '%-16s skipped (not named by --steps)\n' "${s_name[i]}" >&2
  else
    cat "$logs/${s_name[i]}.row" >&2 2>/dev/null || printf '%-16s FAILED (no row)\n' "${s_name[i]}" >&2
    [[ -e "$logs/${s_name[i]}.row" && ! -e "$logs/${s_name[i]}.failed" ]] || failures+=("${s_name[i]}")
    [[ ! -e "$logs/${s_name[i]}.missed" ]] || missed+=("${s_name[i]}")
  fi
done
case "${halves[*]}" in
  tree) echo "halves: tree ran; live skipped (live reads the owner's data tree: --only-live on the box)" >&2 ;;
  live) echo "halves: live ran; tree skipped (--no-live, here or on GitHub's runners)" >&2 ;;
  *) echo "halves: tree and live ran" >&2 ;;
esac
if ((${#failures[@]})); then
  # A test run's last lines are its passing tail, so the lines naming a failure come first.
  echo "==> the failing steps' last lines" >&2
  for name in "${failures[@]}"; do
    echo "--- $name" >&2
    [[ ! -e "$logs/$name.evidence" ]] || echo "its screenshots and servers' output, on this box alone: $(cat "$logs/$name.evidence")" >&2
    grep -E 'FAILED|panicked|^error|not ok|✖' "$logs/$name" | tail -n 20 >&2 \
      || tail -n 20 "$logs/$name" >&2
  done
fi
scripts/size.sh >&2 || echo "size: not measured" >&2
df -h --output=avail "$root" | tail -1 | sed 's/^ */free after the gate: /' >&2
if ((${#failures[@]})); then
  exit 1
elif ((${#missed[@]})); then
  echo "merge-gate.sh: ${missed[*]}: no binary cache held what the publication run should have filled, and this machine builds nothing for a gate on GitHub's runners: no verdict. Let the commit's publication run fill the cache, then gate again." >&2
  exit 75
fi
exit 0
