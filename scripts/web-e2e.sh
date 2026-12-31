#!/usr/bin/env bash
# The web app's behaviour gate: the real frontend in headless Chromium (web/e2e/cdp.ts, no npm)
# against real `suzatary serve` fixture servers over temp chains, asserting on the DOM.
#
# The main servers (others below serve one file each):
#   E2E_BASE           a viewer login: every write is the real 403; nothing waits in its Inbox.
#   E2E_BASE_PROPOSED  the same viewer, with a triage card waiting and held by the review.
#   E2E_BASE_WRITE     the writer login, with a chain and a card of its own: a server started for each
#                      file, so a file never reads what another wrote.
#
# They run a build with a whois fixture compiled in (`$SUZATARY_FIXTURE`, else
# `scripts/app-build.sh --fixture`); the shipped `.#suzatary` does not contain that code.
#
#   scripts/web-e2e.sh [<file>...]  those files of web/e2e/<file>.test.ts, or every file
#   scripts/web-e2e.sh <bench>    only web/e2e/<bench>.bench.ts, a measurement no gate runs
#   SUZATARY_E2E_LIVE=<instance> scripts/web-e2e.sh pages
#                                 web/e2e/pages.test.ts against a copy of that deployment's data tree
#   SUZATARY_E2E_COPY=<dir> scripts/web-e2e.sh journeys
#                                 also journey 8 over <dir>, the deploy's copy of the served stores; keeps nothing of the run
#
# $SUZATARY_E2E_SHOTS: failure screenshots and server logs (by default a private directory of this
# run's, kept when it fails and removed when it passes). $SUZATARY_SHOTS: the gallery
# `web/e2e/shots.test.ts` files.
# $SUZATARY_E2E_WAIT_MS (default 15000, raised by load average when unset): scales every
# timeout the scenes name (`web/e2e/cdp.ts`); a budget, not a delay.
set -euo pipefail

# $SUZATARY_E2E_SCENES, a pattern, runs only the scenes whose names match it.
# $SUZATARY_E2E_PART=<k>/<n> runs only the k-th of n parts of the files (below); empty, every file.
# $SUZATARY_E2E_PART=gallery:<pattern> runs the gallery's scenes whose names match the pattern, as $SUZATARY_E2E_SCENES;
# $SUZATARY_E2E_PART=timed:<k>/<n> runs the k-th of n slices of each timed file's scenes, as $SUZATARY_E2E_SLICE.
# $SUZATARY_E2E_SLICE="<k>/<n> …" runs only those slices of each file's scenes (web/e2e/slice.ts).
# $SUZATARY_E2E_SHUFFLE=<seed> runs the files, and the scenes inside each file, in that seed's order, to find one that needs another.
# $SUZATARY_E2E_TRACE_REQUESTS=1 logs every request, read or signed. A live run also has the pages scene print the box's time per route.
# $SUZATARY_E2E_PAGES_LINES=1 (with SUZATARY_E2E_FIXTURES="lines proposed") has the pages scene run over the lines fixture alone, sized by
# SUZATARY_E2E_TODOS_UPKEEP and the other knobs below, and print its timeline per route. SUZATARY_E2E_DEPTH=<n> gives every
# generated todo of the life chain n more rewrites, a history as deep as the live store's.
if [[ "${SUZATARY_E2E_TRACE_REQUESTS:-}" == "1" ]]; then
  export RUST_LOG="${RUST_LOG:-info},suzatary::requests=debug"
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
. "$root/scripts/nix-out.sh"

# Each scene fails after $SUZATARY_E2E_SCENE_MS (default seven minutes), so a wait that never ends
# cannot hold the gate.

# Shards: default four, or one per core where fewer; a non-count is refused before any build.
shards="${SUZATARY_E2E_SHARDS:-$(( $(nproc) < 4 ? $(nproc) : 4 ))}"
if [[ ! "$shards" =~ ^[1-9][0-9]*$ ]]; then
  echo "web-e2e.sh: SUZATARY_E2E_SHARDS is a count of shards, 1 or more, not '$shards'" >&2
  exit 64
fi

if [[ -n "${SUZATARY_E2E_PART:-}" ]]; then
  part="$(scripts/e2e-part.sh "$SUZATARY_E2E_PART" "$@")" || exit $?
  [[ "$SUZATARY_E2E_PART" != gallery:* ]] || export SUZATARY_E2E_SCENES="${SUZATARY_E2E_PART#gallery:}"
  [[ "$SUZATARY_E2E_PART" != timed:* ]] || export SUZATARY_E2E_SLICE="${SUZATARY_E2E_PART#timed:}"
  echo "==> part $SUZATARY_E2E_PART: $(paste -sd' ' <<<"$part")"
  [[ -n "$part" ]] || exit 0
  mapfile -t parted <<<"$part"
  set -- "${parted[@]}"
fi

# A live run names its scenes: every other scene asks for a fixture server it does not start.
if [[ -n "${SUZATARY_E2E_LIVE:-}" && $# -eq 0 ]]; then
  echo "web-e2e.sh: SUZATARY_E2E_LIVE runs only the scenes named, and none was" >&2
  exit 64
fi

echo "==> wait budget $(node -e 'import("./web/e2e/budget.ts").then(b => console.log(b.WAIT_MS))') ms (web/e2e/budget.ts)"
echo "==> run: SUZATARY_LINES_RATE=${SUZATARY_LINES_RATE:-1} SUZATARY_E2E_BROWSER_CPU=${SUZATARY_E2E_BROWSER_CPU:-all} shards=$shards cores=$(nproc) load=$(cut -d' ' -f1-3 /proc/loadavg)"

if [[ ! -f web/dist/app.js ]]; then
  echo "web-e2e.sh: web/dist/app.js is missing — run scripts/build-web.sh first" >&2
  exit 1
fi

stale="$(find web/src web/static -type f -newer web/dist/app.js 2>/dev/null | head -1)"
if [[ -n "$stale" ]]; then
  echo "web-e2e.sh: web/dist/app.js is older than $stale — run scripts/build-web.sh first" >&2
  exit 1
fi

if [[ -n "${SUZATARY_FIXTURE_BIN:-}" ]]; then
  fixture_bin="$SUZATARY_FIXTURE_BIN"
elif [[ -n "${SUZATARY_FIXTURE:-}" ]]; then
  fixture_bin="$SUZATARY_FIXTURE/bin/suzatary-dev"
else
  echo "==> building the fixture binary (scripts/app-build.sh --fixture; no \$SUZATARY_FIXTURE supplied)" >&2
  fixture_bin="$(scripts/app-build.sh --fixture)"
fi

# Each shard is this script over its own files, servers, chains, ports, state and profiles, so no
# shard reads what another writes; the run fails if any shard does.
#
# What is dealt is `<name>:<k>/<n>`, a file and a slice of its scenes: every file whole (1/1), except in the
# gallery's part and a timed part, where each shard takes a slice of every file, so one long file
# does not leave the rest idle. The gallery has no more shards than scenes.
# Files are dealt longest first to the least-loaded shard, by each file's last time in $durations
# (by size until every file has one).
durations="${SUZATARY_E2E_DURATIONS:-$(git rev-parse --path-format=absolute --git-common-dir)/gate/durations/e2e}"
names=("$@")
if [[ $# -eq 0 ]]; then
  for file in web/e2e/*.test.ts; do names+=("$(basename "$file" .test.ts)"); done
fi
# A file that observes the page's long tasks, itself or through `longtasks.ts`, measures the page's
# thread, which another shard's browser preempts, so it runs after the shards, alone.
alone=() shared=()
for name in "${names[@]}"; do
  if grep -qE '"longtask"|from "\./longtasks"' "web/e2e/$name.test.ts"; then alone+=("$name"); else shared+=("$name"); fi
done
gallery=0 sliced=0
[[ "${SUZATARY_E2E_PART:-}" != gallery:* ]] || gallery=1
[[ "${SUZATARY_E2E_PART:-}" != @(gallery|timed):* ]] || sliced=1
if ((gallery && shards > 1)); then
  scenes="$(esbuild web/e2e/shots.count.ts --bundle --platform=node --format=esm --log-level=warning | node --input-type=module)"
  ((shards <= scenes)) || shards=$scenes
fi
if ((shards > 1 && ${#shared[@]} > 0 && (${#names[@]} > 1 || gallery))); then
  cuts=1
  if ((sliced)); then cuts=$shards; else ((shards <= ${#shared[@]})) || shards=${#shared[@]}; fi
  dealt="$(mktemp -d)"
  weights() {
    local timed
    timed="$(printf '%s\n' "${shared[@]}" | scripts/durations.sh weigh "$durations")"
    if grep -q '^inf' <<<"$timed"; then
      for each in "${shared[@]}"; do echo "$(wc -c <"web/e2e/$each.test.ts") $each"; done
    else
      cut -f1,2 --output-delimiter=' ' <<<"$timed"
    fi
  }
  load=() pids=()
  for ((i = 0; i < shards; i++)); do load[i]=0; : >"$dealt/$i.units"; done
  while read -r weight name; do
    for ((cut = 1; cut <= cuts; cut++)); do
      least=0
      for ((i = 1; i < shards; i++)); do ((load[i] >= load[least])) || least=$i; done
      load[least]=$((load[least] + weight))
      echo "$name:$cut/$cuts" >>"$dealt/$least.units"
    done
  done < <(weights | sort -rn)
  # Every unit dealt exactly once, or nothing runs: a shard handed no file would run every file.
  for name in "${alone[@]}"; do echo "$name:1/1"; done >"$dealt/alone.units"
  if [[ "$(sort "$dealt"/*.units | paste -sd' ')" != "$({
    for name in "${alone[@]}"; do echo "$name:1/1"; done
    for name in "${shared[@]}"; do for ((cut = 1; cut <= cuts; cut++)); do echo "$name:$cut/$cuts"; done; done
  } | sort | paste -sd' ')" ]]; then
    echo "web-e2e.sh: the files were not dealt to the shards whole" >&2
    exit 1
  fi
  # shellcheck disable=SC2329
  stop_shards() { for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done; }
  trap 'stop_shards; rm -rf "$dealt"; exit 130' INT
  trap 'stop_shards; rm -rf "$dealt"; exit 143' TERM
  for ((i = 0; i < shards; i++)); do
    mapfile -t mine <"$dealt/$i.units"
    # A shard's files are all whole, or it holds the same slice of each: equal cuts come together.
    SUZATARY_E2E_SLICE="${SUZATARY_E2E_SLICE:-} ${mine[0]#*:}" SUZATARY_E2E_SHARDS=1 SUZATARY_E2E_PART="" \
      SUZATARY_FIXTURE_BIN="$fixture_bin" "$0" "${mine[@]%:*}" >"$dealt/$i.log" 2>&1 &
    pids[i]=$!
  done
  failed=0
  for ((i = 0; i < shards; i++)); do
    code=0
    wait "${pids[i]}" || code=$?
    echo "==> shard $((i + 1))/$shards ($(paste -sd' ' "$dealt/$i.units")): exit $code"
    cat "$dealt/$i.log"
    ((code == 0)) || failed=1
  done
  if ((${#alone[@]})); then
    code=0
    SUZATARY_E2E_SHARDS=1 SUZATARY_E2E_PART="" SUZATARY_FIXTURE_BIN="$fixture_bin" "$0" "${alone[@]}" >"$dealt/alone.log" 2>&1 || code=$?
    echo "==> alone, after the shards (${alone[*]}): exit $code"
    cat "$dealt/alone.log"
    ((code == 0)) || failed=1
  fi
  # A gallery part that ran no scene drew no picture and must not pass.
  if ((gallery)) && ! grep -Ehq '^ *(ok [0-9]+ -|✔) shots: ' "$dealt"/[0-9]*.log; then
    echo "web-e2e.sh: gallery part $SUZATARY_E2E_PART matched no test" >&2
    failed=1
  fi
  # Every file that exists stays in the record, whichever files this run named.
  for file in web/e2e/*.test.ts; do basename "$file" .test.ts; done >"$dealt/live"
  cat "$dealt"/*.log | sed -nE 's/^(✔|✖) ([a-z]+): .* \(([0-9]+)(\.[0-9]+)?ms\)$/\2 \3/p' | sort -u |
    awk '{ ms[$1] += $2 } END { for (n in ms) printf "%s\t%d\n", n, ms[n] }' |
    scripts/durations.sh keep "$durations" "$dealt/live"
  rm -rf "$dealt"
  exit "$failed"
fi

# The fixture's signing seeds, test values and nobody's keys; they equal fixture.rs's BOX_SEED and
# AGENT_SEED (pinned by a test).
export SUZATARY_BOX_KEY="e2e0000000000000000000000000000000000000000000000000000000000b0c"
export SUZATARY_AGENT_KEY="e2e0000000000000000000000000000000000000000000000000000000000a9e"
export SUZATARY_DEDUP_KEY="e2e0000000000000000000000000000000000000000000000000000000000d3d"

work="$(mktemp -d)"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$work/run}"
mkdir -p "$XDG_RUNTIME_DIR"
# A failure's screenshots can hold a deployment's page text: the default is this user's alone.
made_shots=""
if [[ -n "${SUZATARY_E2E_COPY:-}" ]]; then
  # A copy holds real words: what a failing run keeps is under $work, which the run removes.
  shots="$work/shots"
  mkdir -p "$shots"
elif [[ -n "${SUZATARY_E2E_SHOTS:-}" ]]; then
  shots="$SUZATARY_E2E_SHOTS"
  mkdir -p "$shots"
else
  shots="$(mktemp -d "${TMPDIR:-/tmp}/suzatary-e2e-shots.XXXXXX")"
  made_shots="$shots"
fi
# shellcheck source=scripts/e2e-servers.sh
. "$root/scripts/e2e-servers.sh"

# Each server runs under `setsid`, so its PID is its process group, and cleanup kills the whole
# group (its typst subprocesses too). A SIGKILL runs no trap and orphans the servers: run this
# detached (`setsid nohup scripts/web-e2e.sh & disown`) and stop it with SIGTERM.
cleanup() {
  local status=$?
  if (( status != 0 )) && [[ -d "$work" ]]; then
    {
      echo "==> the fixture servers, as this run (exit $status) ends"
      for pidfile in "$work"/*.pid; do
        [[ -e "$pidfile" ]] || continue
        local name pid
        name="$(basename "$pidfile" .pid)"
        pid="$(cat "$pidfile")"
        if running "$pid"; then echo "  $name (pid $pid): running"; else echo "  $name (pid $pid): EXITED"; fi
        # The copy's server logs name its stores' words.
        [[ -f "$work/$name.log" && "$name" != copy ]] && tail -n 15 "$work/$name.log" | sed 's/^/      /'
      done
      journalctl -k --since "-1h" 2>/dev/null | grep -iE "out of memory|killed process" | tail -n 5 | sed 's/^/  kernel: /' || true
    } >&2
  fi
  if (( status != 0 )) && [[ -d "$work" ]]; then
    local kept; kept="$shots/servers/$(printf '%s-' "${names[@]}" | head -c 120)$(basename "$work")"
    mkdir -p "$kept"
    for log in "$work"/*.log; do
      [[ -e "$log" ]] && cp "$log" "$kept/"
    done
    for audit in "$work"/*/state/secretspec/audit.log; do
      [[ -e "$audit" ]] && cp "$audit" "$kept/$(basename "$(dirname "$(dirname "$(dirname "$audit")")")").secretspec-audit.jsonl"
    done
    echo "==> the fixture servers' output is kept in $kept" >&2
  fi
  for pidfile in "$work"/*.pid; do
    [[ -e "$pidfile" ]] || continue
    kill -- "-$(cat "$pidfile")" 2>/dev/null || true
  done
  if [ -n "${SUZATARY_KEEP_SCRATCH:-}" ]; then echo "==> kept $work (SUZATARY_KEEP_SCRATCH)"; else rm -rf "$work"; fi
  (( status != 0 )) || [[ -z "$made_shots" ]] || rm -rf "$made_shots"
}
trap cleanup EXIT INT TERM

# The model is a script: entries matched against the last turn (a person's words, or the verb
# that just answered), each the raw text a model would print, read by the core's `Reply::parse`.
# A tap reaches no transport: the server records what would have been sent. A scene fails a send
# by writing `not_sent` or `unknown` to "$sent.failures" (`commands::secretary::record`).
script="$work/model-script.json"
cat > "$script" <<'SCRIPT'
[
  {"when": "write it slowly", "stream": true, "reply": "Step 1: write the word river once more.\nStep 2: write the word river once more.\nStep 3: write the word river once more.\nStep 4: write the word river once more.\nStep 5: write the word river once more.\nStep 6: write the word river once more.\nStep 7: write the word river once more.\nStep 8: write the word river once more.\nStep 9: write the word river once more.\nStep 10: write the word river once more.\nStep 11: write the word river once more.\nStep 12: write the word river once more.\nStep 13: write the word river once more.\nStep 14: write the word river once more.\nStep 15: write the word river once more.\nStep 16: write the word river once more.\nStep 17: write the word river once more.\nStep 18: write the word river once more.\nStep 19: write the word river once more.\nStep 20: write the word river once more.\nStep 21: write the word river once more.\nStep 22: write the word river once more.\nStep 23: write the word river once more.\nStep 24: write the word river once more.\nStep 25: write the word river once more.\nStep 26: write the word river once more.\nStep 27: write the word river once more.\nStep 28: write the word river once more.\nStep 29: write the word river once more.\nStep 30: write the word river once more.\nStep 31: write the word river once more.\nStep 32: write the word river once more.\nStep 33: write the word river once more.\nStep 34: write the word river once more.\nStep 35: write the word river once more.\nStep 36: write the word river once more.\nStep 37: write the word river once more.\nStep 38: write the word river once more.\nStep 39: write the word river once more.\nStep 40: write the word river once more.\nStep 41: write the word river once more.\nStep 42: write the word river once more.\nStep 43: write the word river once more.\nStep 44: write the word river once more.\nStep 45: write the word river once more.\nStep 46: write the word river once more.\nStep 47: write the word river once more.\nStep 48: write the word river once more.\nStep 49: write the word river once more.\nStep 50: write the word river once more.\nStep 51: write the word river once more.\nStep 52: write the word river once more.\nStep 53: write the word river once more.\nStep 54: write the word river once more.\nStep 55: write the word river once more.\nStep 56: write the word river once more.\nStep 57: write the word river once more.\nStep 58: write the word river once more.\nStep 59: write the word river once more.\nStep 60: write the word river once more.\nStep 61: write the word river once more.\nStep 62: write the word river once more.\nStep 63: write the word river once more.\nStep 64: write the word river once more.\nStep 65: write the word river once more.\nStep 66: write the word river once more.\nStep 67: write the word river once more.\nStep 68: write the word river once more.\nStep 69: write the word river once more.\nStep 70: write the word river once more.\nStep 71: write the word river once more.\nStep 72: write the word river once more.\nStep 73: write the word river once more.\nStep 74: write the word river once more.\nStep 75: write the word river once more.\nStep 76: write the word river once more.\nStep 77: write the word river once more.\nStep 78: write the word river once more.\nStep 79: write the word river once more.\nStep 80: write the word river once more.\nStep 81: write the word river once more.\nStep 82: write the word river once more.\nStep 83: write the word river once more.\nStep 84: write the word river once more.\nStep 85: write the word river once more.\nStep 86: write the word river once more.\nStep 87: write the word river once more.\nStep 88: write the word river once more.\nStep 89: write the word river once more.\nStep 90: write the word river once more.\nStep 91: write the word river once more.\nStep 92: write the word river once more.\nStep 93: write the word river once more.\nStep 94: write the word river once more.\nStep 95: write the word river once more.\nStep 96: write the word river once more.\nStep 97: write the word river once more.\nStep 98: write the word river once more.\nStep 99: write the word river once more.\nStep 100: write the word river once more.\nStep 101: write the word river once more.\nStep 102: write the word river once more.\nStep 103: write the word river once more.\nStep 104: write the word river once more.\nStep 105: write the word river once more.\nStep 106: write the word river once more.\nStep 107: write the word river once more.\nStep 108: write the word river once more.\nStep 109: write the word river once more.\nStep 110: write the word river once more.\nStep 111: write the word river once more.\nStep 112: write the word river once more.\nStep 113: write the word river once more.\nStep 114: write the word river once more.\nStep 115: write the word river once more.\nStep 116: write the word river once more.\nStep 117: write the word river once more.\nStep 118: write the word river once more.\nStep 119: write the word river once more.\nStep 120: write the word river once more.\nStep 121: write the word river once more.\nStep 122: write the word river once more.\nStep 123: write the word river once more.\nStep 124: write the word river once more.\nStep 125: write the word river once more.\nStep 126: write the word river once more.\nStep 127: write the word river once more.\nStep 128: write the word river once more.\nStep 129: write the word river once more.\nStep 130: write the word river once more.\nStep 131: write the word river once more.\nStep 132: write the word river once more.\nStep 133: write the word river once more.\nStep 134: write the word river once more.\nStep 135: write the word river once more.\nStep 136: write the word river once more.\nStep 137: write the word river once more.\nStep 138: write the word river once more.\nStep 139: write the word river once more.\nStep 140: write the word river once more.\nStep 141: write the word river once more.\nStep 142: write the word river once more.\nStep 143: write the word river once more.\nStep 144: write the word river once more.\nStep 145: write the word river once more.\nStep 146: write the word river once more.\nStep 147: write the word river once more.\nStep 148: write the word river once more.\nStep 149: write the word river once more.\nStep 150: write the word river once more.\nStep 151: write the word river once more.\nStep 152: write the word river once more.\nStep 153: write the word river once more.\nStep 154: write the word river once more.\nStep 155: write the word river once more.\nStep 156: write the word river once more.\nStep 157: write the word river once more.\nStep 158: write the word river once more.\nStep 159: write the word river once more.\nStep 160: write the word river once more.\nStep 161: write the word river once more.\nStep 162: write the word river once more.\nStep 163: write the word river once more.\nStep 164: write the word river once more.\nStep 165: write the word river once more.\nStep 166: write the word river once more.\nStep 167: write the word river once more.\nStep 168: write the word river once more.\nStep 169: write the word river once more.\nStep 170: write the word river once more.\nStep 171: write the word river once more.\nStep 172: write the word river once more.\nStep 173: write the word river once more.\nStep 174: write the word river once more.\nStep 175: write the word river once more.\nStep 176: write the word river once more.\nStep 177: write the word river once more.\nStep 178: write the word river once more.\nStep 179: write the word river once more.\nStep 180: write the word river once more.\nStep 181: write the word river once more.\nStep 182: write the word river once more.\nStep 183: write the word river once more.\nStep 184: write the word river once more.\nStep 185: write the word river once more.\nStep 186: write the word river once more.\nStep 187: write the word river once more.\nStep 188: write the word river once more.\nStep 189: write the word river once more.\nStep 190: write the word river once more.\nStep 191: write the word river once more.\nStep 192: write the word river once more.\nStep 193: write the word river once more.\nStep 194: write the word river once more.\nStep 195: write the word river once more.\nStep 196: write the word river once more.\nStep 197: write the word river once more.\nStep 198: write the word river once more.\nStep 199: write the word river once more.\nStep 200: write the word river once more.\nStep 201: write the word river once more.\nStep 202: write the word river once more.\nStep 203: write the word river once more.\nStep 204: write the word river once more.\nStep 205: write the word river once more.\nStep 206: write the word river once more.\nStep 207: write the word river once more.\nStep 208: write the word river once more.\nStep 209: write the word river once more.\nStep 210: write the word river once more.\nStep 211: write the word river once more.\nStep 212: write the word river once more.\nStep 213: write the word river once more.\nStep 214: write the word river once more.\nStep 215: write the word river once more.\nStep 216: write the word river once more.\nStep 217: write the word river once more.\nStep 218: write the word river once more.\nStep 219: write the word river once more.\nStep 220: write the word river once more.\nStep 221: write the word river once more.\nStep 222: write the word river once more.\nStep 223: write the word river once more.\nStep 224: write the word river once more.\nStep 225: write the word river once more.\nStep 226: write the word river once more.\nStep 227: write the word river once more.\nStep 228: write the word river once more.\nStep 229: write the word river once more.\nStep 230: write the word river once more.\nStep 231: write the word river once more.\nStep 232: write the word river once more.\nStep 233: write the word river once more.\nStep 234: write the word river once more.\nStep 235: write the word river once more.\nStep 236: write the word river once more.\nStep 237: write the word river once more.\nStep 238: write the word river once more.\nStep 239: write the word river once more.\nStep 240: write the word river once more.\nStep 241: write the word river once more.\nStep 242: write the word river once more.\nStep 243: write the word river once more.\nStep 244: write the word river once more.\nStep 245: write the word river once more.\nStep 246: write the word river once more.\nStep 247: write the word river once more.\nStep 248: write the word river once more.\nStep 249: write the word river once more.\nStep 250: write the word river once more.\nStep 251: write the word river once more.\nStep 252: write the word river once more.\nStep 253: write the word river once more.\nStep 254: write the word river once more.\nStep 255: write the word river once more.\nStep 256: write the word river once more.\nStep 257: write the word river once more.\nStep 258: write the word river once more.\nStep 259: write the word river once more.\nStep 260: write the word river once more.\nStep 261: write the word river once more.\nStep 262: write the word river once more.\nStep 263: write the word river once more.\nStep 264: write the word river once more.\nStep 265: write the word river once more.\nStep 266: write the word river once more.\nStep 267: write the word river once more.\nStep 268: write the word river once more.\nStep 269: write the word river once more.\nStep 270: write the word river once more.\nStep 271: write the word river once more.\nStep 272: write the word river once more.\nStep 273: write the word river once more.\nStep 274: write the word river once more.\nStep 275: write the word river once more.\nStep 276: write the word river once more.\nStep 277: write the word river once more.\nStep 278: write the word river once more.\nStep 279: write the word river once more.\nStep 280: write the word river once more.\nStep 281: write the word river once more.\nStep 282: write the word river once more.\nStep 283: write the word river once more.\nStep 284: write the word river once more.\nStep 285: write the word river once more.\nStep 286: write the word river once more.\nStep 287: write the word river once more.\nStep 288: write the word river once more.\nStep 289: write the word river once more.\nStep 290: write the word river once more.\nStep 291: write the word river once more.\nStep 292: write the word river once more.\nStep 293: write the word river once more.\nStep 294: write the word river once more.\nStep 295: write the word river once more.\nStep 296: write the word river once more.\nStep 297: write the word river once more.\nStep 298: write the word river once more.\nStep 299: write the word river once more.\nStep 300: write the word river once more.\n"},
  {
    "when": "answer in call markup twice",
    "reply": "<invoke name=\"propose_changes\">\n<parameter name=\"why\">answer in call markup twice</parameter>\n</invoke>"
  },
  {
    "when": "name=\"acts\"",
    "stream": true,
    "reply": "{\"say\": \"The renewal and the permit are both still open.\"}"
  },
  {
    "when": "answer in call markup",
    "stream": true,
    "reply": "I will file both.\n\n<function_calls>\n<invoke name=\"propose_changes\">\n<parameter name=\"why\">The lease letter asks for both.</parameter>\n<parameter name=\"sources\">todo:life/file-permit, todo:life/file-permit</parameter>\n<parameter name=\"acts\">[{\"act\":\"add\",\"body\":\"Renew the lease\"},{\"act\":\"situation\",\"level\":0.6}]</parameter>\n</invoke>\n</function_calls>"
  },
  {
    "when": "Title this conversation",
    "reply": "A named topic"
  },
  {
    "when": "remember that I take calls after ten",
    "reply": "{\"say\": \"Noted.\", \"calls\": [{\"verb\": \"remember\", \"args\": {\"fact\": \"Ada takes calls after ten in the morning\", \"kind\": \"preference\"}}]}"
  },
  {
    "when": "remember my accountant and my answers",
    "reply": "{\"say\": \"Noted, both.\", \"calls\": [{\"verb\": \"remember\", \"args\": {\"fact\": \"Mira Solberg is Ada's accountant\", \"kind\": \"person\"}}, {\"verb\": \"remember\", \"args\": {\"fact\": \"Answer in three sentences unless asked for more\", \"kind\": \"standing\"}}]}"
  },
  {
    "when": "remember",
    "reply": "{\"say\": \"Remembered. It is under this answer with a Forget beside it.\"}"
  },
  {
    "when": "propose the harrow reply",
    "reply": "{\"say\": \"Here is the reply I would send.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The deed documents\", \"body\": \"Sending the documents today, the last one is scanned.\", \"why\": \"Counsel asked for the two remaining exhibits and the last scan finished today.\", \"sources\": \"mail:a1b2c3d4e5f6, todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the first interleaved reply",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The first interleaved reply\", \"body\": \"One of three cards of three conversations, answered at the terminal.\", \"why\": \"Testing that a press lands on its own card among cards of several conversations.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the second interleaved reply",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The second interleaved reply\", \"body\": \"One of three cards of three conversations, answered at the terminal.\", \"why\": \"Testing that a press lands on its own card among cards of several conversations.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the third interleaved reply",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The third interleaved reply\", \"body\": \"One of three cards of three conversations, answered at the terminal.\", \"why\": \"Testing that a press lands on its own card among cards of several conversations.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply priced first",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply priced first\", \"body\": \"One of two cards, each priced by a todo of its own.\", \"why\": \"Testing that a price changed elsewhere waits for Show.\", \"sources\": \"todo:life/e2epricedfirst\", \"serves\": \"todo:life/e2epricedfirst\"}}]}"
  },
  {
    "when": "propose the reply priced second",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply priced second\", \"body\": \"One of two cards, each priced by a todo of its own.\", \"why\": \"Testing that a price changed elsewhere waits for Show.\", \"sources\": \"todo:life/e2epricedsecond\", \"serves\": \"todo:life/e2epricedsecond\"}}]}"
  },
  {
    "when": "propose the reply that moves away",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply that moves away\", \"body\": \"This card goes while another card is typed in.\", \"why\": \"Testing that typing stays in its own card when a card above it goes.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply being answered",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply being answered\", \"body\": \"A reason is typed into this card while another card goes.\", \"why\": \"Testing that typing stays in its own card when a card above it goes.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply opened by its question",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply opened by its question\", \"body\": \"This card opens when Send asks its question.\", \"why\": \"Testing that a card asks its yes with every field on screen.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply met while the box restarts",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply met while the box restarts\", \"body\": \"This card is read while the box restarts.\", \"why\": \"Testing that a card read while the box is away is read once it is back.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply seen on a phone",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply seen on a phone\", \"body\": \"This card is tapped near the foot of a phone, where opening its details pushes the question that asks for the second tap below the screen.\", \"why\": \"Testing that the question is brought into view.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the first reply sent from a phone",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The first reply sent from a phone\", \"body\": \"This one is sent, so the toast that follows the second tap can be seen.\", \"why\": \"Testing the words after the second tap.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the second reply sent from a phone",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The second reply sent from a phone\", \"body\": \"This one is sent too, in the gallery's other theme.\", \"why\": \"Testing the words after the second tap.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply to dismiss",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply to dismiss\", \"body\": \"This one is dismissed with a reason.\", \"why\": \"Testing that a dismissal leaves the Inbox and shows the reason.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose another reply meanwhile",
    "reply": "{\"say\": \"Here is another.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"Another reply\", \"body\": \"This one stands while another is dismissed.\", \"why\": \"Testing that a dismissal drops only its own row from the Inbox.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the failing reply",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The failing reply\", \"body\": \"The first tap on this one fails with nothing sent.\", \"why\": \"Testing that a send that sent nothing can be tried again.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the uncertain reply",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The uncertain reply\", \"body\": \"The first tap on this one may have gone.\", \"why\": \"Testing that a send that may have gone waits until it is checked.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose the reply whose answer is lost",
    "reply": "{\"say\": \"Here is the reply.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The reply whose answer is lost\", \"body\": \"This one goes, and the page never hears back.\", \"why\": \"Testing that a card asks the box what a lost tap did.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "answer with held files",
    "reply": "{\"say\": \"Here is the email from the registry, on one page.\\n\\n[file Your approval notice.pdf, 14.5 KB · tap to show · held:file:HELD_HANDLE.file]\\n\\n- *The letter:* [file Permit_letter_2.pdf, 9.1 KB · tap to show · held:file:HELD_HANDLE.file], two pages\\n- *The fee:* paid in May\"}"
  },
  {
    "when": "answer with a held file in its sentence",
    "reply": "{\"say\": \"Here is the email from the registry, on one page.\\n[file Your approval notice.pdf, 14.5 KB · tap to show · held:file:HELD_HANDLE.file]\"}"
  },
  {
    "when": "propose_email",
    "reply": "{\"say\": \"Proposed. Tap it when you are happy with the wording.\"}"
  },
  {
    "when": "reply with the approval notice attached",
    "reply": "{\"say\": \"Drafted the reply with the notice attached.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"counsel@example.test\", \"subject\": \"The approval notice\", \"body\": \"Here is the approval notice you asked for.\", \"why\": \"Counsel asked for the approval notice, and the registry sent it.\", \"sources\": \"todo:life/file-permit\", \"attach\": [{\"mail\": \"fixture-approval-notice@example.test\", \"name\": \"approval-notice.pdf\"}]}}]}"
  },
  {
    "when": "draft the notice for the archive",
    "reply": "{\"say\": \"Drafted it for the archive.\", \"calls\": [{\"verb\": \"propose_email\", \"args\": {\"account\": \"her@example.invalid\", \"to\": \"her@example.invalid\", \"subject\": \"The approval notice, for the archive\", \"body\": \"Filed.\", \"why\": \"Ada keeps a copy of every notice.\", \"sources\": \"todo:life/file-permit\", \"attach\": [{\"mail\": \"fixture-approval-notice@example.test\", \"name\": \"approval-notice.pdf\"}]}}]}"
  },
  {
    "when": "propose an inbox tap test changeset",
    "reply": "{\"say\": \"I will propose adding a test todo.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2einboxtaptest\", \"body\": \"An inbox tap test todo\", \"rationale\": \"testing that a tap in the Inbox settles its decision\"}], \"why\": \"Testing that tapping a proposal in the Inbox drops the count.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held own answer",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdown\", \"body\": \"A held own answer todo\", \"rationale\": \"an answer drawn at once\"}], \"why\": \"An answer drawn at once.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held first answer",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdfirst\", \"body\": \"A held first answer todo\", \"rationale\": \"an item under a held one\"}], \"why\": \"An item under a held one.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held late answer",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdlate\", \"body\": \"A held late answer todo\", \"rationale\": \"an answer the box takes late\"}], \"why\": \"An answer the box takes late.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held refused answer",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdrefused\", \"body\": \"A held refused answer todo\", \"rationale\": \"an answer the box refuses\"}], \"why\": \"An answer the box refuses.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held notice end",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdnoticeend\", \"body\": \"A held notice end todo\", \"rationale\": \"a notice that ends with the hold\"}], \"why\": \"A notice that ends with the hold.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held reload",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdreload\", \"body\": \"A held reload todo\", \"rationale\": \"an answer held across a reload\"}], \"why\": \"An answer held across a reload.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held notice undo",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdnotice\", \"body\": \"A held notice todo\", \"rationale\": \"an answer called back by the notice\"}], \"why\": \"An answer called back.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a held undo",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eholdundo\", \"body\": \"A held undo todo\", \"rationale\": \"an answer called back\"}], \"why\": \"An answer called back.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a pulled inbox tap changeset",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2epulledtap\", \"body\": \"A pulled tap todo\", \"rationale\": \"a tap after a refused post\"}], \"why\": \"A tap after a refused post.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a changeset left at once",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2eleftatonce\", \"body\": \"A pulled tap todo\", \"rationale\": \"a tap after a refused post\"}], \"why\": \"A tap after a refused post.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a changeset whose tab closes",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2etabclosed\", \"body\": \"A pulled tap todo\", \"rationale\": \"a tap after a refused post\"}], \"why\": \"A tap after a refused post.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a changeset holding a long digest",
    "reply": "{\"say\": \"Proposed.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2edigestwrap\", \"body\": \"digest a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4\", \"rationale\": \"testing a changeset's summary\"}], \"why\": \"The file digest is a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a summary changeset",
    "reply": "{\"say\": \"I will propose two todos and close one of them.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2esummaryone\", \"body\": \"A summary test todo\", \"rationale\": \"testing a changeset's summary\"}, {\"act\": \"add\", \"todo\": \"e2esummarytwo\", \"body\": \"Another summary test todo\", \"rationale\": \"testing a changeset's summary\"}, {\"act\": \"complete\", \"todo\": \"e2esummaryone\", \"note\": \"done, testing\"}], \"why\": \"Testing that a changeset opens on its summary.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose what the trip needs",
    "reply": "{\"say\": \"The two belong to one trip, so I propose them together.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2etalkcase\", \"body\": \"Buy a case for the instrument\", \"rationale\": \"the airline takes it in the hold only in a hard case\"}, {\"act\": \"add\", \"todo\": \"e2etalkseat\", \"body\": \"Reserve the seat by the door\", \"rationale\": \"the case fits only there\"}], \"why\": \"The trip needs both before the fare changes.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose a test changeset",
    "reply": "{\"say\": \"I will propose adding and closing a test todo.\", \"calls\": [{\"verb\": \"propose_changes\", \"args\": {\"chain\": \"life\", \"acts\": [{\"act\": \"add\", \"todo\": \"e2echangesettest\", \"body\": \"An e2e changeset test todo\", \"rationale\": \"testing the changeset tap\"}, {\"act\": \"complete\", \"todo\": \"e2echangesettest\", \"note\": \"done, testing\"}], \"why\": \"Testing that a changeset shows as a diff and confirms.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "propose_changes",
    "release": "MODEL_RELEASE",
    "reply": "{\"say\": \"Proposed the changeset. Confirm or deny it.\"}"
  },
  {
    "when": "what about that todo",
    "reply": "{\"say\": \"It is still open. See todo:life/file-permit for the wording.\"}"
  },
  {
    "when": "give me an answer to erase",
    "reply": "{\"say\": \"= An answer to erase\\n\\nThese words are *said once*, then erased.\"}"
  },
  {
    "when": "give me an answer a closed tab keeps",
    "reply": "{\"say\": \"= An answer a closed tab keeps\\n\\nThese words are *left behind*, then forgotten.\"}"
  },
  {
    "when": "give me a rendered answer",
    "reply": "{\"say\": \"= A rendered answer\\n\\nThis turn is *typst*, compiled to HTML.\\n\\n#panel[A panel.]\"}"
  },
  {
    "when": "give me an undrawable answer",
    "reply": "{\"say\": \"= An undrawable answer\\n\\nThe box will refuse to draw this block.\\n\\nNor this one.\"}"
  },
  {
    "when": "propose an act",
    "reply": "{\"say\": \"I will ask him to authorise the Microsoft account.\", \"calls\": [{\"verb\": \"propose_act\", \"args\": {\"act\": \"auth\", \"account\": \"her@example.invalid\", \"why\": \"The Microsoft sync has been failing for want of a grant.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "connect my Family calendar",
    "reply": "{\"say\": \"I will ask to add it.\", \"calls\": [{\"verb\": \"propose_act\", \"args\": {\"act\": \"connect\", \"template\": \"ics\", \"params\": [\"Family\"], \"why\": \"Ada asked to add the Family calendar.\", \"sources\": \"briefing:2026-09-02\"}}]}"
  },
  {
    "when": "put the dentist in my calendar",
    "reply": "{\"say\": \"Here is the event.\", \"calls\": [{\"verb\": \"propose_act\", \"args\": {\"act\": \"calendar_event\", \"account\": \"her@example.invalid\", \"title\": \"Dentist\", \"start\": \"2026-12-01T14:00:00Z\", \"end\": \"2026-12-01T14:45:00Z\", \"why\": \"Ada asked for it.\", \"sources\": \"briefing:2026-09-02\"}}]}"
  },
  {
    "when": "the Firebase number is 12a",
    "reply": "{\"say\": \"I will ask to set it.\", \"calls\": [{\"verb\": \"propose_act\", \"args\": {\"act\": \"connect\", \"template\": \"fcm-sender\", \"params\": [\"12a\"], \"why\": \"Ada asked to set the Firebase sender.\", \"sources\": \"\"}}]}"
  },
  {
    "when": "the Firebase number is 100000000000",
    "reply": "{\"say\": \"I will ask to set it.\", \"calls\": [{\"verb\": \"propose_act\", \"args\": {\"act\": \"connect\", \"template\": \"fcm-sender\", \"params\": [\"100000000000\"], \"why\": \"Ada asked to set the Firebase sender.\", \"sources\": \"\"}}]}"
  },
  {
    "when": "is no Firebase sender",
    "reply": "{\"say\": \"That is not a Firebase project number. It is the digits on the project's settings page, such as 123456789012. Send it again.\"}"
  },
  {
    "when": "propose_act",
    "reply": "{\"say\": \"Proposed. Tap its card to go ahead, or dismiss it.\"}"
  },
  {
    "when": "give me a link",
    "reply": "{\"say\": \"See https://example.test/status for the live status page.\"}"
  },
  {
    "when": "reference",
    "reply": "{\"say\": \"Read it. todo:life/file-permit is the one you mean.\"}"
  },
  {
    "when": "look up the deposit page",
    "reply": "{\"say\": \"Let me read it.\", \"calls\": [{\"verb\": \"web\", \"args\": {\"url\": \"https://www.gov.uk/tenancy-deposit-protection\", \"always\": \"*.gov.uk\", \"why\": \"Ada asked what the deposit page says.\", \"sources\": \"todo:life/file-permit\"}}]}"
  },
  {
    "when": "web",
    "reply": "{\"say\": \"I asked to read it; tap Allow and it will land here.\"}"
  },
  {
    "when": "tag the garden invoices",
    "reply": "{\"say\": \"The garden's invoices are both paid.\", \"calls\": [{\"verb\": \"add_topics\", \"args\": {\"topics\": [\"garden\", \"invoices\"]}}]}"
  },
  {
    "when": "tag the garden alone",
    "reply": "{\"say\": \"The hedge is trimmed in May.\", \"calls\": [{\"verb\": \"add_topics\", \"args\": {\"topics\": [\"garden\"]}}]}"
  },
  {
    "when": "tag the trip alone",
    "reply": "{\"say\": \"The train leaves at nine.\", \"calls\": [{\"verb\": \"add_topics\", \"args\": {\"topics\": [\"trip\"]}}]}"
  },
  {
    "when": "add_topics",
    "reply": "{\"say\": \"Filed under its topics.\"}"
  },
  {
    "when": "take your time",
    "release": "MODEL_RELEASE",
    "reply": "{\"say\": \"An answer that was stopped before it landed.\"}"
  },
  {
    "when": "",
    "reply": "{\"say\": \"Nothing has changed since the last briefing.\"}"
  }
]
SCRIPT
# A "take your time" round waits for this file, which a scene writes; a Stop ends the wait too.
release="$work/model-release"
sed -i "s|MODEL_RELEASE|$release|" "$script"
# A held file's handle is its source in URL-safe base64.
handle=$(printf '%s' "FromMail(message='fixture-approval-notice@example.test', name='approval-notice.pdf')" | base64 -w0 | tr '+/' '-_' | tr -d '=')
sed -i "s|HELD_HANDLE|$handle|g" "$script"
# The fixture box's executor reads this file at each pass: empty answers, `hold` leaves asks waiting, `refuse <words>` declines.
asks_switch="$work/asks-switch"
: >"$asks_switch"
sent="$work/would-have-sent.jsonl"

fake_bin="$work/fake-bin"
mkdir -p "$fake_bin"
cat >"$fake_bin/claude" <<'FAKECLAUDE'
#!/bin/sh
[ "$1" = "setup-token" ] || exit 2
[ -t 0 ] || exit 1
printf 'Browser did not open? Use the url below to sign in\r\n\r\nhttps://claude.com/cai/oauth/authorize?code=true&client_id=e2e&state=e2e\r\n\r\nPaste code here if prompted > '
read -r code
[ "$code" = "e2e-code#e2e-state" ] || { printf '\r\nOAuth error: Invalid code\r\n'; exit 1; }
printf '\r\nYour OAuth token (valid for 1 year):\r\n\r\nsk-ant-oat01-E2Efake-token-never-real\r\n\r\nStore this token securely.\r\n'
FAKECLAUDE
chmod +x "$fake_bin/claude"
real_secretspec="$(command -v secretspec)"

start() { # name [fixture-chain flags…] [-- serve flags…]
  local name="$1"; shift
  local serve_flags=()
  local chain_flags=()
  while [[ $# -gt 0 ]]; do
    if [[ "$1" == "--" ]]; then shift; serve_flags=("$@"); break; fi
    chain_flags+=("$1"); shift
  done
  set -- "${chain_flags[@]}"
  local chain_env=(env)
  # The links server's calendar is the fence plugin's `emit` mode, pinned by its digests: no
  # connector.
  if [[ "$name" == links ]]; then
    { [[ -n "${SUZATARY_FENCE_PLUGINS:-}" ]] || SUZATARY_FENCE_PLUGINS="$(nix_out suzatary-plugin-fence)"; }
    chain_env+=("XDG_STATE_HOME=$work/$name/state" "SUZATARY_PLUGINS=$SUZATARY_FENCE_PLUGINS")
  fi
  "${chain_env[@]}" "$fixture_bin" fixture-chain --root "$work/$name" --port 0 --repo "$(pwd)" --tls "$tls" "$@" \
    >"$work/$name.json" 2>"$work/$name.log"
  local login; login="$(node -p "require('$work/$name.json').login")"
  # Every server has its own state directory: writing into this box's would move the live epochs.
  local serve_env=(env "XDG_STATE_HOME=$work/$name/state" "E2E_ASKS_SWITCH=$asks_switch")
  # A tapped secret card really runs `secretspec set`, so each `--settings` server gets its own
  # `$HOME` and dotenv store under `$work`, never this box's `pass`: secretspec rewrites a dotenv
  # file unlocked, so two servers sharing one can leave it unparseable.
  if [[ " $* " == *" --settings "* ]]; then
    local store="$work/$name/secrets-store.env" home="$work/$name/home"
    : >"$store"
    mkdir -p "$home"
    serve_env+=(
      "HOME=$home"
      "XDG_CONFIG_HOME=$home/.config"
      "SECRETSPEC_PROVIDER=dotenv://$store"
    )
    # A scene holds the box between taking a tapped secret and storing it, by making this file.
    mkdir -p "$work/$name/held-bin"
    printf '#!/bin/sh\nfor arg; do [ "$arg" != set ] || while [ -e "%s" ]; do sleep 0.05; done; done\nexec "%s" "$@"\n' \
      "$work/$name/secrets-held" "$real_secretspec" >"$work/$name/held-bin/secretspec"
    chmod +x "$work/$name/held-bin/secretspec"
    serve_env+=("PATH=$work/$name/held-bin:$PATH")
  fi
  if [[ " $* " == *" --model unanswered "* ]]; then
    serve_env+=("PATH=$fake_bin:$work/$name/held-bin:$PATH")
  fi
  if [[ "$name" == links ]]; then
    serve_env+=("SUZATARY_PLUGINS=$SUZATARY_FENCE_PLUGINS")
  fi
  printf '%s\0' "${serve_env[@]}" "$fixture_bin" serve \
    --instance "$work/$name/instance.toml" \
    --whois-fixture "$login" \
    --model-fixture "$script" \
    --smtp-fixture "$sent" \
    "${serve_flags[@]}" >"$work/$name.argv"
  launch "$name"
}

# The copy world: a writer over $SUZATARY_E2E_COPY, with a home, secrets and state of this run's; nothing of its log
# is kept or printed. It is linked as $work/copy, where a server's instance file is.
start_copy() {
  local name=copy home="$work/copy-home"
  ln -s "$SUZATARY_E2E_COPY" "$work/$name"
  "$fixture_bin" fixture-copy --copy-of "$SUZATARY_E2E_COPY" --port 0 --repo "$(pwd)" >"$work/$name.json" 2>"$work/$name.log"
  mkdir -p "$home/.config"
  : >"$work/copy-secrets.env"
  printf '%s\0' env "XDG_STATE_HOME=$work/copy-state" "HOME=$home" "XDG_CONFIG_HOME=$home/.config" \
    "SECRETSPEC_PROVIDER=dotenv://$work/copy-secrets.env" \
    "$fixture_bin" serve --instance "$work/$name/instance.toml" --dist "$(pwd)/web/dist" \
    --whois-fixture "$(node -p "require('$work/$name.json').login")" --no-noticing \
    --model-fixture "$script" --smtp-fixture "$sent" >"$work/$name.argv"
  launch "$name"
}

# A viewer that acts as nobody over a COPY of the data tree of an instance file (`fixture-live`), with its own state,
# home and empty secrets store. It files no card (`--no-noticing`): one filed mid-draw moves the inbox. Its keys are
# the fixture's, whose root the copy's instance file declares: the Inbox is told only by a box that has a key.
start_viewer_of_copy() { # name instance-file
  local name="$1" home="$work/$1-home"
  "$fixture_bin" fixture-live --from "$2" --root "$work/$name" --port 0 --repo "$(pwd)" >"$work/$name.json" 2>"$work/$name.log"
  mkdir -p "$home/.config"
  : >"$work/$name-secrets.env"
  printf '%s\0' env "XDG_STATE_HOME=$work/$name-state" "XDG_CACHE_HOME=$work/$name-cache" "HOME=$home" \
    "XDG_CONFIG_HOME=$home/.config" "SECRETSPEC_PROVIDER=dotenv://$work/$name-secrets.env" \
    "$fixture_bin" serve --instance "$work/$name/instance.toml" --dist "$(pwd)/web/dist" \
    --whois-fixture "$(node -p "require('$work/$name.json').login")" --no-noticing \
    --model-fixture "$script" --smtp-fixture "$sent" >"$work/$name.argv"
  launch "$name"
}

# The instance file names port 0, so `serve` binds a port the system picks and announces its address.
# It is kept in NAME.base and written into the instance file once, as the `app_url` the terminal's
# verbs dial.
addressed() { # name
  [[ ! -e "$work/$1.base" ]] || return 0
  announced "$1" || return
  announcement "$1" >"$work/$1.base"
  "$fixture_bin" --instance "$work/$1/instance.toml" instance set web.app_url "$(base "$1")"
}

base() { cat "$work/$1.base"; }

# A server whose stores no fixture built is ready once it answers its tip.
# shellcheck disable=SC2329
tip() { addressed "$1" && probe "$1" "$(base "$1")/api/tip"; }

# Ready means the markup is warm: the server compiles typst in the background and serves raw
# source until then, so this waits for `rich.body` of the fixture's first todo.
warm() { # name
  addressed "$1" || return
  local todo; todo="$(node -p "const w = require('$work/$1.json'); [...w.open, ...w.done][0]")"
  probe "$1" "$(base "$1")/api/todo/$todo" --cacert "$tls/ca.pem" || return
  node -e '
let data = "";
process.stdin.on("data", chunk => { data += chunk; });
process.stdin.on("end", () => {
  try {
    const body = JSON.parse(data).entry.authored.rich.body;
    console.log(body === null ? "" : "warm");
  } catch {
    console.log("");
  }
});
' <"$work/$1.body" | grep -q warm
}

# A file's own writer server, over a chain no other file has written, stopped after the file.
own_writer() { # file stem
  local name="write-$1" started=$SECONDS sent="$work/write-$1.sent.jsonl"
  # The gallery's writer also has two Gmail tables of one bundle, so it draws the client's cards.
  local connected=()
  if [[ "$1" == shots ]]; then connected=(--connected gmail); fi
  start "$name" --propose --settings "${connected[@]}"
  up "$name" warm
  echo "==> $name: up in $((SECONDS - started)) s"
  writer_env=(
    "E2E_BASE_WRITE=$(base "$name")"
    "E2E_WRITE_LOG=$work/$name.log"
    "E2E_TRIAGE_INSTANCE=$work/$name/instance.toml"
    "E2E_WRITE_STATE=$work/$name/state"
    "E2E_WRITE_SECRETS_HELD=$work/$name/secrets-held"
    "E2E_WRITE_MAIL=$work/$name/Mail/her/Inbox/cur"
    "SUZATARY_E2E_SENT=$sent"
  )
}

stop_writer() { # file stem
  local name="write-$1" pid
  pid="$(cat "$work/$name.pid")"
  rm -f "$work/$name.pid"
  if running "$pid"; then
    kill -- "-$pid"
  else
    { echo "  $name (pid $pid): EXITED"; tail -n 15 "$work/$name.log" | sed 's/^/      /'; } >&2
    return 1
  fi
}

# The scene files, one at a time (Chromiums racing for one server are flaky), against `e2e_env`.
e2e_env=()
writer_env=()
run_scenes() {
  local out="$work/bundle" files=(web/e2e/*.test.ts) name
  if [[ ${#names_given[@]} -gt 0 ]]; then
    files=()
    for name in "${names_given[@]}"; do
      if [[ -f "web/e2e/$name.bench.ts" ]]; then files+=("web/e2e/$name.bench.ts"); else files+=("web/e2e/$name.test.ts"); fi
    done
  fi
  if [[ -n "${SUZATARY_E2E_SHUFFLE:-}" ]]; then
    mapfile -t files < <(printf '%s\n' "${files[@]}" | shuf --random-source=<(yes "$SUZATARY_E2E_SHUFFLE"))
    echo "==> order, seed $SUZATARY_E2E_SHUFFLE: ${files[*]}"
  fi
  echo "==> esbuild ${#files[@]} test file(s)"
  esbuild "${files[@]}" \
    --bundle \
    --platform=node \
    --format=esm \
    --target=es2022 \
    --out-extension:.js=.mjs \
    --outdir="$out"
  echo "==> chromium $(chromium --version 2>/dev/null || echo '(not on PATH)')"
  local trust=() file stem failed=0
  if [[ -n "${spki:-}" ]]; then trust=("SUZATARY_E2E_SPKI=$spki" "NODE_EXTRA_CA_CERTS=$tls/ca.pem"); fi
  for file in "${files[@]}"; do
    stem="$(basename "$file" .ts)"
    stem="${stem%.test}"
    writer_env=()
    if [[ -z "${SUZATARY_E2E_LIVE:-}" ]]; then own_writer "$stem"; fi
    env "${e2e_env[@]}" "${writer_env[@]}" "${trust[@]}" SUZATARY_E2E_SHOTS="$shots" \
      node --test --test-timeout="${SUZATARY_E2E_SCENE_MS:-420000}" "$out/$(basename "$file" .ts).mjs" 2>&1 | tee "$out/$stem.log" || failed=1
    # A gallery part that ran no scene drew no picture and must not pass.
    if [[ "${SUZATARY_E2E_PART:-}" == gallery:* ]] && ! grep -Eq '^ *(ok [0-9]+ -|✔) shots: ' "$out/$stem.log"; then
      echo "web-e2e.sh: gallery part $SUZATARY_E2E_PART matched no test" >&2; failed=1
    fi
    if [[ -z "${SUZATARY_E2E_LIVE:-}" ]]; then stop_writer "$stem" || failed=1; fi
  done
  return "$failed"
}
names_given=("$@")

# THE LIVE SMOKE: a viewer of a copy of the owner's data tree.
if [[ -n "${SUZATARY_E2E_LIVE:-}" ]]; then
  [[ -f "$SUZATARY_E2E_LIVE" ]] || { echo "web-e2e.sh: SUZATARY_E2E_LIVE names no instance file: $SUZATARY_E2E_LIVE" >&2; exit 64; }
  echo "==> a copy of the data tree of $SUZATARY_E2E_LIVE"
  start_viewer_of_copy live "$SUZATARY_E2E_LIVE"
  up live tip
  live_base="$(base live)"
  echo "    live     $live_base (a viewer of the copy)"
  e2e_env=("E2E_BASE=$live_base" "E2E_BASE_PROPOSED=$live_base" "E2E_BASE_WRITE=$live_base" "E2E_LIVE_LOG=$work/live.log")
  run_scenes
  exit
fi

echo "==> fixture servers"
servers_began=$SECONDS
# https, and so h2, as deployed: over http two live tabs' streams take all six connections to the host. A CA
# and a 127.0.0.1 leaf are minted per run: Chromium trusts the leaf's key (web/e2e/cdp.ts); curl, Node and the
# fixture build's `commands::call` trust the CA.
tls="$work/tls"
mkdir -p "$tls"
(
  cd "$tls"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 \
    -subj "/CN=Suzatary e2e CA" -keyout ca.key -out ca.pem \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign" 2>/dev/null
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
    -subj "/CN=127.0.0.1" -keyout key.pem -out leaf.csr 2>/dev/null
  printf 'subjectAltName=IP:127.0.0.1,DNS:box.example.test\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n' >leaf.ext
  openssl x509 -req -in leaf.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 2 \
    -extfile leaf.ext -out leaf.pem 2>/dev/null
  cat leaf.pem ca.pem >cert.pem
)
spki="$(openssl x509 -in "$tls/leaf.pem" -pubkey -noout | openssl pkey -pubin -outform der | openssl dgst -sha256 -binary | base64)"
# A run starts the servers its files or their helpers name (`E2E_BASE_<NAME>`, `E2E_<NAME>_…`), and always
# `read` (E2E_BASE); $SUZATARY_E2E_FIXTURES names them instead (scripts/look.sh).
sources=()
for file in web/e2e/*.ts; do [[ "$file" == *.test.ts || "$file" == *.bench.ts ]] || sources+=("$file"); done
for name in "${names_given[@]}"; do
  if [[ -f "web/e2e/$name.bench.ts" ]]; then sources+=("web/e2e/$name.bench.ts"); else sources+=("web/e2e/$name.test.ts"); fi
done
((${#names_given[@]})) || sources+=(web/e2e/*.test.ts)
wanted() {
  [[ "$1" != read ]] || return 0
  if [[ -n "${SUZATARY_E2E_FIXTURES:-}" ]]; then
    [[ " $SUZATARY_E2E_FIXTURES " == *" $1 "* ]]
  else
    grep -qE "E2E_(BASE_${1^^}\b|${1^^}_)" "${sources[@]}"
  fi
}
fixtures=(read proposed bootstrap connect links epoch lines rescrub wide calm lone settled planned unrooted split weighted apart stall shell before copied long)
# Journey 8 (web/e2e/journeys.test.ts) runs over the deploy's copy; the tree half sets none.
[[ -z "${SUZATARY_E2E_COPY:-}" ]] || fixtures+=(copy)
chosen=()
for name in "${fixtures[@]}"; do if wanted "$name"; then chosen+=("$name"); fi; done
fixtures=("${chosen[@]}")
begin() { [[ " ${fixtures[*]} " == *" $1 "* ]]; }
begin read && start read --login e2e-reader@example.invalid --settings
begin proposed && start proposed --login e2e-reader@example.invalid --propose --reviewed
# Its model's last call failed, so the box files the card that connects a model.
begin bootstrap && start bootstrap --settings --model unanswered
# A sign-in there is answered from `token.json`, which the scene writes.
begin connect && start connect --settings --connected calendar,gmail -- --token-fixture "$work/connect/token.json"
# web/e2e/links.test.ts: an unstored calendar link.
begin links && start links --settings
begin epoch && start epoch
lines_shape=(
  --lines "${SUZATARY_E2E_LINES:-13000}"
  --conversations "${SUZATARY_E2E_CONVERSATIONS:-100}"
  --reseals "${SUZATARY_E2E_RESEALS:-1500}"
  --proposals "${SUZATARY_E2E_PROPOSALS:-400}"
  --proposing "${SUZATARY_E2E_PROPOSING:-1}"
  --topics "${SUZATARY_E2E_TOPICS:-900}"
  --todos "life=${SUZATARY_E2E_TODOS:-600},depth=${SUZATARY_E2E_DEPTH:-0}"
  # A second chain of the live size: the public roadmap takes no write from the fixture (door 1).
  --todos "suzatary=${SUZATARY_E2E_TODOS_UPKEEP:-0}"
)
# No goals: over a ranked store every run goes over the 100 ms bound of web/e2e/bigstore.test.ts at this
# Prosopon pin, most of it in Prosopon's Still gate. The fixture gets its goals with the next pin.
begin lines && start lines --stock lone "${lines_shape[@]}"
begin rescrub && start rescrub --lines "${SUZATARY_E2E_RESCRUB_LINES:-500}" --conversations "${SUZATARY_E2E_RESCRUB_CONVERSATIONS:-30}" --sealed unversioned
# web/e2e/longlist.test.ts: a list whose whole fold is more than a tab keeps.
begin long && start long --todos life=600,why=400
begin wide && start wide --wide 400
# web/e2e/pages.test.ts: the Todos page over each state a store can be in that the cast never shows.
begin calm && start calm --stock calm
begin lone && start lone --stock lone
begin settled && start settled --stock settled
# web/e2e/pages.test.ts and the gallery: a store of situations, each todo priced by what it moves.
# Its situations under no group: no root, so the box sends no price.
begin planned && start planned --stock planned
begin unrooted && start unrooted --stock unrooted
# Two goals at the top, so nothing is ranked (the gallery only).
begin split && start split --stock split
# A group whose member has an offset, so the Todos page draws a note (the gallery only).
begin weighted && start weighted --stock weighted
# One todo that two writers changed apart, for the notice on its page (the gallery only).
begin apart && start apart --stock apart
# Actions past their deadline, one answered in its line (the gallery only).
begin stall && start stall --stock stall
# The service worker's server: its build is read from a file per request, so a scene can deploy
# under a running tab. Its own, or its worker would serve other files' scenes from cache.
shell_build="$work/shell-build"
echo "e2e-1" >"$shell_build"
shell_dist="$work/shell-dist"
if begin shell; then
  cp -r web/dist "$shell_dist"
  start shell -- --build-fixture "$shell_build" --dist "$shell_dist"
fi
# Journey 6 (web/e2e/journeys.test.ts): a page loaded from the bundle of a release before
# ($SUZATARY_E2E_BEFORE, else the newest tag's, which scripts/before-web.sh builds), then this tree's deployed under it.
# Its build is read from a file per request, as the shell server's.
before_build="$work/before-build"
before_dist="$work/before-dist"
if begin before; then
  before_web="${SUZATARY_E2E_BEFORE:-$(scripts/before-web.sh)}"
  cp -rL "$before_web" "$before_dist"
  chmod -R u+w "$before_dist"
  echo "e2e-before" >"$before_build"
  start before -- --build-fixture "$before_build" --dist "$before_dist"
fi
begin copy && start_copy
# web/e2e/pages.test.ts: the live smoke's server over a copy of a store with a card waiting.
if begin copied; then
  "$fixture_bin" fixture-chain --root "$work/copied-from" --port 0 --repo "$(pwd)" --tls "$tls" --propose --reviewed \
    >"$work/copied-from.json" 2>"$work/copied-from.log"
  start_viewer_of_copy copied "$work/copied-from/instance.toml"
fi
# `read` is E2E_BASE, every other E2E_BASE_<NAME> beside E2E_<NAME>_INSTANCE.
for name in "${fixtures[@]}"; do
  if [[ "$name" == copy || "$name" == copied ]]; then up "$name" tip; else up "$name" warm; fi
done
echo "==> fixture servers (${fixtures[*]}): up in $((SECONDS - servers_began)) s"
echo "    reads    $(base read) (a viewer, never an actor — its chain cannot move)"
! begin proposed || echo "    proposed $(base proposed) (the same viewer, with a card waiting)"
! begin shell || echo "    shell    $(base shell) (a writer, its build read from $shell_build)"

e2e_env=(
  "E2E_BASE=$(base read)"
  "E2E_SHELL_BUILD=$shell_build"
  "E2E_SHELL_DIST=$shell_dist"
  "E2E_BEFORE_BUILD=$before_build"
  "E2E_BEFORE_DIST=$before_dist"
  "E2E_TRIAGE_BIN=$fixture_bin"
  "E2E_SETTINGS_KEY=SUZATARY_ROUTINE_TOKEN"
  "E2E_MODEL_RELEASE=$release"
  "E2E_ASKS_SWITCH=$asks_switch"
)
for name in "${fixtures[@]:1}"; do
  e2e_env+=("E2E_BASE_${name^^}=$(base "$name")" "E2E_${name^^}_INSTANCE=$work/$name/instance.toml" "E2E_${name^^}_LOG=$work/$name.log")
done
for name in connect links; do e2e_env+=("E2E_${name^^}_STORE=$work/$name/secrets-store.env"); done
e2e_env+=("E2E_CONNECT_TOKEN=$work/connect/token.json")
run_scenes
