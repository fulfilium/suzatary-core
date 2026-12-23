//! The deploy (`scripts/deploy.sh`, which runs `train deploy`, the tool built from this checkout),
//! run against a throwaway user repository, its origin, and an app origin with real revisions,
//! with stub `systemctl`,
//! `curl`, `nix`, `nix-store` and `sleep` whose answers are a small machine on disk (a build
//! links `<tree>-<output>`, never touching a real store or its roots): the roots unit's last
//! run (when it started, whether it is still running, how it ended), what a `start` of it and
//! the path unit on the lock do, what the web serves after a restart. Every call is logged in
//! order, so a test reads what the script did and when. Every interval between two looks is one
//! second and the stub `sleep` returns at once, so a bound a test sets is the number of looks a
//! wait takes after its first, and no load on the machine makes a wait end sooner or later.

use super::world::{git as run_git, isolated, path_ahead, text, write};
use super::{Scratch, repo};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The roots unit as `systemctl show` prints it, and its acts. A run reads only a COMMITTED
/// lock, as the real one does: one begun while the working tree's lock differs from HEAD's
/// ends `failed` and links nothing. `busy` counts the reads still to report a run under way;
/// `next-result`, when present, is how a run ends, and a successful one builds through the
/// real `scripts/app-builds.sh` under `lock-`, as the real run does (with `drift` present, its
/// binary comes out another path; with `extra`, it roots an output the deploy's builds do not
/// hold), then links the app. A `start --no-block` returns before the run begins, so the first
/// read after it still reports the PREVIOUS run: the stale `Result=success` a deploy must not
/// trust. With `path-unit` present, a read that finds the lock changed since the last one
/// begins a run, as the path unit on the lock does; a start while a run is under way joins
/// it. `long-run`, holding a lock, makes the first run of that lock a long build. With
/// `term-at-move` present (holding the lock it was set at), the first read of a run of another
/// lock under way sends the deploy TERM, as a stop or a dropped session would mid-wait; with
/// `term-at-restart`, the web's restart does. `consists`, when present, is what
/// `suzatary-app.target`'s `ConsistsOf` names (else the web and the watcher); each `run-<unit>` holds how many
/// more listings of the running units name that unit's run, logged as listed, and
/// `appear-<unit>` holding `<n> <count>` names it from the n-th listing on for that many (`term-at-wait`
/// sends the deploy TERM at the next listing); a start of a service roots the linked app as
/// `<unit>-app`, as its wrapper does, and a start of a unit named in `wont-start` fails and
/// leaves it inactive; `state-<unit>`,
/// when present, is that unit's `ActiveState` (else `active`); a unit named in `wont-restart`
/// fails its restart, and any other unit's restart roots the linked app as `<unit>-app`, as its
/// wrapper does.
const SYSTEMCTL: &str = r#"#!/usr/bin/env bash
s="$DEPLOY_STATE"
echo "systemctl $*" >>"$s/log"
lock="$(cat "$s/user/flake.lock")"
begin() {
  [ -f "$s/next-result" ] || return 0
  date +%s.%6N >"$s/started"
  if [ -f "$s/long-run" ] && [ "$lock" = "$(cat "$s/long-run")" ]; then
    rm "$s/long-run"
    echo 100000 >"$s/busy"
  else
    echo 2 >"$s/busy"
  fi
  if [ "$lock" != "$(git -C "$s/user" show HEAD:flake.lock)" ]; then
    echo "roots refuses an uncommitted lock" >>"$s/log"
    echo failed >"$s/result"
    return 0
  fi
  cp "$s/next-result" "$s/result"
  if [ "$(cat "$s/next-result")" = success ]; then
    app="$s/store/app-$lock"
    [ -f "$s/links" ] && { app="$(cat "$s/links")"; rm "$s/links"; }
    echo "$app" >"$s/pending"
  fi
}
# A run links what it built when it ends, never before.
finish() {
  echo "roots run ends" >>"$s/log"
  [ -f "$s/pending" ] || return 0
  app="$(cat "$s/pending")"
  rm "$s/pending"
  bash "$DEPLOY_APP_BUILDS" "$app" "$s/roots/lock-" >/dev/null
  [ -f "$s/extra" ] && ln -sfn "$app-extra" "$s/roots/lock-extra"
  [ -f "$s/drift" ] && ln -sfn "$app-drifted-bin" "$s/roots/lock-bin"
  ln -sfn "$app" "$s/roots/app"
}
# The deploy itself: the outermost ancestor running `train deploy`.
term_deploy() {
  pid=$PPID
  while parent="$(sed 's/.*) //' "/proc/$pid/stat" | cut -d' ' -f2)" \
    && tr '\0' ' ' <"/proc/$parent/cmdline" 2>/dev/null | grep -q "train deploy"; do
    pid=$parent
  done
  echo "deploy sent TERM" >>"$s/log"
  kill -TERM "$pid"
}
case "$*" in
  *"-p Environment --value suzatary-web.service")
    echo "SUZATARY_USER_REPO=$s/user SUZATARY_INSTANCE=$s/user/instance.toml SUZATARY_ROOTS=$s/roots" ;;
  "--user show -p ConsistsOf --value suzatary-app.target")
    cat "$s/consists" 2>/dev/null || echo "suzatary-web.service suzatary-mail-idle.service" ;;
  "--user show -p ActiveState --value "*)
    cat "$s/state-$6" 2>/dev/null || echo active ;;
  "--user list-units --type=timer --state=active --plain --no-legend suzatary-*.timer")
    echo "suzatary-triage.timer loaded active waiting Suzatary triage" ;;
  "--user list-units --type=service --state=activating,active,deactivating --plain --no-legend suzatary-*.service")
    [ ! -f "$s/term-at-wait" ] || { rm "$s/term-at-wait"; term_deploy; }
    listing=$(($(cat "$s/listings" 2>/dev/null || echo 0) + 1))
    echo "$listing" >"$s/listings"
    for appear in "$s"/appear-*; do
      [ -f "$appear" ] || continue
      read -r at left <"$appear"
      [ "$listing" -ge "$at" ] && [ "$left" -gt 0 ] || continue
      echo "$at $((left - 1))" >"$appear"
      echo "${appear##*/appear-} listed" >>"$s/log"
      echo "${appear##*/appear-} loaded activating start a run"
    done
    for run in "$s"/run-*; do
      [ -f "$run" ] || continue
      n="$(cat "$run")"
      [ "$n" -gt 0 ] || continue
      echo $((n - 1)) >"$run"
      echo "${run##*/run-} listed" >>"$s/log"
      echo "${run##*/run-} loaded activating start a run"
    done
    echo "suzatary-web.service loaded active running Suzatary web" ;;
  "--user show suzatary-roots.service"*)
    echo "show lock=$lock" >>"$s/log"
    if [ -f "$s/starting" ]; then
      if [ "$(cat "$s/starting")" -gt 0 ]; then echo 0 >"$s/starting"; else rm "$s/starting"; begin; fi
    elif [ -f "$s/path-unit" ] && [ "$lock" != "$(cat "$s/seen")" ] && [ "$(cat "$s/busy")" -eq 0 ]; then
      echo "path unit fires" >>"$s/log"
      begin
    fi
    echo "$lock" >"$s/seen"
    if [ -f "$s/term-at-move" ] && [ "$lock" != "$(cat "$s/term-at-move")" ] \
      && [ "$(cat "$s/busy")" -gt 0 ]; then
      rm "$s/term-at-move"
      term_deploy
    fi
    busy="$(cat "$s/busy")"
    if [ "$busy" -gt 0 ]; then
      echo $((busy - 1)) >"$s/busy"
      active=activating
      [ "$busy" -eq 1 ] && finish
    else
      active=inactive
    fi
    echo "LoadState=loaded"
    echo "ActiveState=$active"
    echo "Result=$(cat "$s/result")"
    echo "ExecMainStartTimestamp=$(date -u -d "@$(cat "$s/started")" '+%a %Y-%m-%d %H:%M:%S.%6N UTC')" ;;
  "--user stop suzatary-roots.service")
    [ -f "$s/stop-fails" ] && exit 1
    echo "roots run stopped" >>"$s/log"
    echo 0 >"$s/busy"
    rm -f "$s/pending" "$s/starting" ;;
  "--user start --no-block suzatary-roots.service")
    [ "$(cat "$s/busy")" -gt 0 ] || echo 1 >"$s/starting" ;;
  "--user stop "*) ;;
  "--user start "*)
    for unit in "${@:3}"; do
      if grep -qx "$unit" "$s/wont-start" 2>/dev/null; then
        echo inactive >"$s/state-$unit"
        exit 1
      fi
      case "$unit" in *.service) ln -sfn "$(readlink -f "$s/roots/app")" "$s/roots/${unit%.service}-app" ;; esac
    done ;;
  "--user try-restart suzatary-web.service")
    if [ -f "$s/web-app" ]; then app="$(cat "$s/web-app")"; else app="$(readlink -f "$s/roots/app")"; fi
    ln -sfn "$app" "$s/roots/suzatary-web-app"
    ln -sfn "$(readlink -f "$s/roots/lock-bin")" "$s/roots/app-bin-serving"
    ln -sfn "$(readlink -f "$s/roots/lock-dist")" "$s/roots/web-dist-serving"
    [ -f "$s/term-at-restart" ] && { rm "$s/term-at-restart"; term_deploy; }
    exit 0 ;;
  "--user try-restart "*)
    grep -qx "$3" "$s/wont-restart" 2>/dev/null && exit 1
    ln -sfn "$(readlink -f "$s/roots/app")" "$s/roots/${3%.service}-app" ;;
  *) exit 64 ;;
esac
"#;

/// `nix`: a build under `--max-jobs 0` is a fetch from the binary cache, which holds every output
/// unless `uncached` exists; a fetch that misses fails as Nix does, its `--dry-run` says the output
/// `will be built`, and once the run succeeded, the file `remembered` holds how many more fetches miss as the
/// daemon's memory of a miss does, though the cache serves the path (the option that would clear
/// it is the trusted users' alone), and `config show` answers the TTL, 60. Any other build of an
/// output no fetch put in the store logs `compiled <output>`.
/// `flake lock --override-input suzatary <url> path:<dir>` writes the url's rev as
/// `<dir>`'s lock (or refuses, as Nix does, when `lock-refuses` exists); `eval` answers what
/// `nix/app-input.nix` does (the origin the flake declares and its branch, the pin there, the
/// locked tree) and the system; `develop .#triage --command <gate>` stands for the live half run in
/// the triage shell of the tree it is in, logging that tree's commit, where it runs, the instance it
/// reads and what it inherited, and exits with `live-half` (else 0, green);
/// `build <tree>#<attr> -o <link>` links the tree's output (or fails, when
/// `build-fails` exists; with `save-during-build`, the old web's settings save lands in the
/// instance and is committed meanwhile, once; `rm-during-build` names a file the first build
/// removes) and `develop --profile <p>` links a profile's generation, as Nix does.
const NIX: &str = r#"#!/usr/bin/env bash
s="$DEPLOY_STATE"
echo "nix $*" >>"$s/log"
args=("$@")
last="${args[-1]}"
arg() { for ((i = 0; i < ${#args[@]}; i++)); do [ "${args[i]}" = "$1" ] && echo "${args[i + 1]}"; done; }
if [ "$1 $2" = "config show" ]; then
  echo 60
  exit 0
fi
if [ "$1 $2" = "flake lock" ]; then
  [ -f "$s/lock-refuses" ] && { echo "error: Cannot find Git revision in ref 'master'" >&2; exit 1; }
  url="$(arg --override-input suzatary 2>/dev/null; arg suzatary)"
  echo "${url##*rev=}" >"${last#path:}/flake.lock"
  exit 0
fi
if [ "$1" = build ]; then
  [ "$2" != --max-jobs ] || set -- build "$last" "${@:2}"
  [ -f "$s/build-fails" ] && { echo "error: builder for '$2' failed" >&2; exit 1; }
  [ -f "$s/rm-during-build" ] && { rm -f "$(cat "$s/rm-during-build")"; rm "$s/rm-during-build"; }
  if [ -f "$s/save-during-build" ]; then
    rm "$s/save-during-build"
    printf '[secretary]\nmodel = "saved while it built"\n' >>"$s/user/instance.toml"
    git -C "$s/user" commit -q -am "a settings save" >/dev/null
  fi
  if [ "${2##*#}" = ics ]; then echo "ics built from $PWD" >>"$s/log"; fi
  case "${2##*#}" in
    suzatary) out="${2%#*}-bin" ;;
    suzatary-web) out="${2%#*}-dist" ;;
    suzatary-plugins) out="${2%#*}-plugins" ;;
    suzatary-tooling) out="${2%#*}-train" ;;
    ics) out="$s/store/plugins-repo-ics" ;;
    suzatary-fixture|suzatary-web-ts|suzatary-vector-json|suzatary-wasm|suzatary-views-wasm|suzatary-typeset-wasm|suzatary-framework-web) out="${2%#*}-${2##*#}" ;;
    *) exit 64 ;;
  esac
  if [ "$3" = --dry-run ]; then
    [ ! -f "$s/uncached" ] && [ ! -f "$s/remembered-now" ] || echo "this derivation will be built: $out.drv" >&2
    exit 0
  fi
  held="$s/held-$(basename "$out")"
  case " $* " in
    *" --max-jobs 0 "*)
      rm -f "$s/remembered-now"
      if [ -f "$s/uncached" ] || [ "$(cat "$s/remembered" 2>/dev/null || echo 0)" -gt 0 ]; then
        [ -f "$s/uncached" ] || { echo $(($(cat "$s/remembered") - 1)) >"$s/remembered"; : >"$s/remembered-now"; }
        echo "error: $out is not in any binary cache, and --max-jobs 0 builds nothing" >&2
        exit 1
      fi
      : >"$held" ;;
    *) [ -f "$held" ] || { echo "compiled $out" >>"$s/log"; : >"$held"; } ;;
  esac
  ln -sfn "$out" "$(arg -o)$(arg --out-link)"
  echo "$out"
  exit 0
fi
if [ "$1 $2" = "develop .#triage" ]; then
  echo "live half at $(git rev-parse HEAD) in $PWD reading $SUZATARY_INSTANCE, builds ${SUZATARY_GATE_BUILDS:-unset}, inherited ${SUZATARY_DEPLOY_INTERVAL:-nothing}: ${*:3}" >>"$s/log"
  for a in "$@"; do case "$a" in SUZATARY_E2E_COPY=*) copy="${a#*=}" ;; esac; done
  if [ -n "${copy:-}" ]; then
    echo "journeys read $(tr '\n' ' ' <"$copy/instance.toml")" >>"$s/log"
    ! grep -q chains "$copy/instance.toml" || echo "✔ journeys: the stores are copied (1ms)"
    [ ! -f "$s/journeys-slow" ] || exec tail -f /dev/null
  fi
  exit "$(cat "$s/live-half" 2>/dev/null || echo 0)"
fi
if [ "$1" = develop ]; then
  profile="$(arg --profile)"
  ln -sfn "${2%%#*}-shell" "$profile-1-link"
  ln -sfn "$(basename "$profile")-1-link" "$profile"
  exit 0
fi
[ "$1 $2" = "profile wipe-history" ] && exit 0
case "$last" in
  builtins.currentSystem) printf test-system ;;
  remote) sed -n 's#.*"git+file://\([^?"]*\).*#\1#p' "$(arg flake)" ;;
  branch) printf '%s' "$(arg ref 2>/dev/null || true)" | grep . || printf master ;;
  pinned) printf '%s' "git+file://$(sed -n 's#.*"git+file://\([^?"]*\).*#\1#p' "$(arg flake)")?ref=$({ arg ref; echo master; } | head -1)&rev=$(arg rev)" ;;
  lockedRef) printf master ;;
  source.outPath) printf '%s' "$s/store/app-$(cat "$(arg lock)")" ;;
  revision) printf '%s' "$(cat "$(arg lock)")" ;;
  *) exit 64 ;;
esac
"#;

/// `git`, the real one beside an observer of the user repository's lock: whenever the lock
/// holds other bytes than the last time a `git` saw it, before or after the command, those bytes
/// must be HEAD's, as `suzatary-roots.path` would start a run on them; any other is logged as
/// [`UNCOMMITTED`].
const GIT: &str = r#"#!/usr/bin/env bash
s="$DEPLOY_STATE"
observe() {
  [ -f "$s/user/flake.lock" ] || return 0
  lock="$(cat "$s/user/flake.lock")"
  [ "$lock" = "$(cat "$s/git-seen" 2>/dev/null)" ] && return 0
  echo "$lock" >"$s/git-seen"
  [ "$lock" = "$("$DEPLOY_GIT" -C "$s/user" show HEAD:flake.lock 2>/dev/null)" ] \
    || echo "the lock holds a state no commit holds" >>"$s/log"
}
observe
"$DEPLOY_GIT" "$@"
status=$?
observe
exit $status
"#;

/// `gh`: `run list …` answers the first line of `runs` as `<url> <status> <conclusion>`,
/// dropping it while another follows, so the last line stands; nothing where there is no `runs`,
/// as GitHub answers for a commit no run built, and a `completed success` fills the binary cache;
/// `run view` answers how the run's build step concluded, from `build-step`; and both fail as an
/// unreachable GitHub with `gh-down`.
const GH: &str = r#"#!/usr/bin/env bash
s="$DEPLOY_STATE"
echo "gh $*" >>"$s/log"
[ ! -f "$s/gh-down" ] || { echo "error connecting to api.github.com" >&2; exit 1; }
if [ "$1 $2" = "run view" ]; then
  cat "$s/build-step" 2>/dev/null
  exit 0
fi
[ "$1 $2" = "run list" ] || exit 64
[ -s "$s/runs" ] || exit 0
answer="$(head -n 1 "$s/runs")"
[ "$answer" != "completed success" ] || rm -f "$s/uncached"
echo "https://github.test/runs/7 $answer"
[ "$(wc -l <"$s/runs")" -le 1 ] || sed -i 1d "$s/runs"
"#;

/// What [`GIT`] logs when the lock the path unit watches changed to a state no commit holds.
const UNCOMMITTED: &str = "the lock holds a state no commit holds";

/// The new app's binary: `instance get web.app_url` answers the file's; `prodrome record`
/// fails while `record-fails` is present; `plugin
/// fetches` names the plugins repository's `ics` bundle while `plugin-fetched` is, else none, and
/// `plugin admit` refuses one while `plugin-refused` is; and
/// `--instance <file> verify` reads the instance as the real one does; every verb refuses, in its
/// own words, an instance naming a plugin world this host is past; with
/// `term-at-verify`, it sends the deploy TERM while the carried copy stands beside the live
/// instance.
const SUZATARY: &str = r#"#!/usr/bin/env bash
echo "suzatary $* from $SUZATARY_REPO" >>"$DEPLOY_STATE/log"
if grep -q 'world = "source@0.2.0"' "$2"; then
  echo "suzatary: reading $2: the world is at version 0.2.0, and this host has 0.3.0" >&2
  exit 1
fi
if [ "$1 $3 $4 $5" = "--instance instance get web.app_url" ]; then
  sed -n 's/^app_url = "\(.*\)"$/\1/p' "$2"
  exit 0
fi
if [ "$1 $3 $4" = "--instance prodrome record" ]; then
  [ ! -f "$DEPLOY_STATE/record-fails" ] || { echo "events chain: refused" >&2; exit 1; }
  echo "events chain: 2 objects, 1 heads recorded"
  exit 0
fi
if [ "$1 $3 $4" = "--instance plugin fetches" ]; then
  [ ! -f "$DEPLOY_STATE/plugin-fetched" ] || echo "plugin-ics plugins:0123456789ab#ics"
  exit 0
fi
if [ "$1 $3 $4" = "--instance plugin admit" ]; then
  instance="$2"
  [ ! -f "$DEPLOY_STATE/plugin-refused" ] || { echo "plugin ics: release:ics REFUSED: its component is another digest"; exit 1; }
  if [ -f "$DEPLOY_STATE/plugin-repinned" ]; then
    shift 2
    while [ "$#" -gt 0 ]; do
      [ "$1" != --repin-to ] || { { cat "$instance"; echo "repinned = true"; } >"$2"; }
      shift
    done
    echo "plugin ics: release:ics admitted, contract 0.8.0, 1 tape(s); component re-pinned"
    exit 0
  fi
  echo "plugin ics: release:ics admitted, contract 0.8.0, 1 tape(s)"
  exit 0
fi
[ "$1 $3" = "--instance verify" ] || exit 64
if [ -f "$DEPLOY_STATE/term-at-verify" ]; then
  rm "$DEPLOY_STATE/term-at-verify"
  pid=$PPID
  while parent="$(sed 's/.*) //' "/proc/$pid/stat" | cut -d' ' -f2)" \
    && tr '\0' ' ' <"/proc/$parent/cmdline" 2>/dev/null | grep -q "train deploy"; do
    pid=$parent
  done
  kill -TERM "$pid"
  sleep 1
fi
echo "chain OK"
"#;

/// A user repository whose flake declares the publication `core.git`, locked at the
/// publication of the app's `old` revision and pushed to its origin, whose roots and web run
/// that app. The app's origin's master is `pre` (before the lock interface), `old`, `new`, then
/// the merge of a pull request whose series holds `side`, an ancestor of master that no gate
/// ran; `core.git`'s master publishes each commit of master's first-parent chain, one commit
/// each naming its source in a `Source:` trailer, so `side` is never published.
struct Box_ {
    scratch: Scratch,
    pre: String,
    old: String,
    new: String,
    side: String,
}

/// A user repository's flake declaring the app at `origin`.
fn declaring(origin: &Path) -> String {
    format!(
        "{{\n  inputs.suzatary.url = \"git+file://{}?ref=master\";\n  outputs = _: {{ }};\n}}\n",
        origin.display()
    )
}

impl Box_ {
    fn new(name: &str) -> Self {
        Self::declaring(name, true)
    }

    /// The box before its input moved to the publication: its flake declares the app's own
    /// origin and its lock names `old` itself.
    fn before_the_move(name: &str) -> Self {
        Self::declaring(name, false)
    }

    fn declaring(name: &str, published: bool) -> Self {
        let scratch = Scratch::new(&format!("deploy-{name}"));
        let s: &Path = &scratch;

        run_git(s, &["init", "-q", "--bare", "-b", "master", "app.git"]);
        run_git(s, &["init", "-q", "-b", "master", "app"]);
        let app = s.join("app");
        let commit = |file: &str, content: &str| {
            write(&app, file, content);
            run_git(&app, &["add", "-A"]);
            run_git(&app, &["commit", "-q", "-m", file]);
            run_git(&app, &["rev-parse", "HEAD"])
        };
        let pre = commit("README", "the app\n");
        let old = commit("nix/app-input.nix", "{ lock }: { }\n");
        // A pull request's series, merged: its commits are master's ancestors, and only the
        // merge is on master's first-parent chain.
        run_git(&app, &["checkout", "-q", "-b", "pr"]);
        let side = commit("series", "a pull request's middle commit\n");
        run_git(&app, &["checkout", "-q", "master"]);
        let new = commit("scripts/deploy.sh", "the next\n");
        run_git(
            &app,
            &[
                "merge",
                "-q",
                "--no-ff",
                "-m",
                "Merge #1: a pull request",
                "pr",
            ],
        );
        let merged = run_git(&app, &["rev-parse", "HEAD"]);
        run_git(
            &app,
            &[
                "push",
                "-q",
                "../app.git",
                &format!("{merged}:refs/heads/master"),
            ],
        );
        publish(&app, &s.join("core.git"), &[&pre, &old, &new, &merged]);
        let running = if published {
            publication_of(&s.join("core.git"), &old)
        } else {
            old.clone()
        };

        run_git(s, &["init", "-q", "--bare", "-b", "master", "origin.git"]);
        run_git(s, &["init", "-q", "-b", "master", "user"]);
        let user = s.join("user");
        write(&user, "flake.lock", &format!("{running}\n"));
        let origin = s.join(if published { "core.git" } else { "app.git" });
        write(&user, "flake.nix", &declaring(&origin));
        write(&user, "state.json", "{}\n");
        write(
            &user,
            "instance.toml",
            "[web]\napp_url = \"https://box.invalid/\"\n",
        );
        run_git(&user, &["add", "-A"]);
        run_git(&user, &["commit", "-q", "-m", "seed"]);
        run_git(&user, &["remote", "add", "origin", "../origin.git"]);
        run_git(&user, &["push", "-q", "-u", "origin", "master"]);

        let core = s.join("core.git");
        let publication = |source: &String| publication_of(&core, source);
        fill_store(
            &s.join("store"),
            &[pre.clone(), publication(&pre)],
            &[&old, &new, &merged]
                .map(publication)
                .into_iter()
                .chain([&old, &new, &side, &merged].map(String::clone))
                .collect::<Vec<_>>(),
        );
        std::fs::create_dir_all(s.join("roots")).expect("the roots");
        let running = s.join("store").join(format!("app-{running}"));
        let suffixed = |suffix: &str| PathBuf::from(format!("{}{suffix}", running.display()));
        for (link, target) in [
            ("app", running.clone()),
            ("lock-src", running.clone()),
            ("lock-bin", suffixed("-bin")),
            ("lock-dist", suffixed("-dist")),
            ("suzatary-web-app", running.clone()),
            ("app-bin-serving", suffixed("-bin")),
            ("web-dist-serving", suffixed("-dist")),
        ] {
            std::os::unix::fs::symlink(target, s.join("roots").join(link)).expect("a link");
        }

        stubs(&s.join("bin"));
        let deployed = Box_ {
            scratch,
            pre,
            old,
            new,
            side,
        };
        deployed.set("started", "1700000000.000000");
        deployed.set("busy", "0");
        deployed.set("result", "success");
        let lock = deployed.lock_holds();
        deployed.set("seen", &lock);
        deployed.set("git-seen", &lock);
        deployed
    }

    /// The publication of the source `rev`: what a lock holds once `rev` is deployed.
    fn core(&self, rev: &str) -> String {
        publication_of(&self.scratch.join("core.git"), rev)
    }

    /// What the lock holds, as written.
    fn lock_holds(&self) -> String {
        std::fs::read_to_string(self.user().join("flake.lock"))
            .expect("the lock")
            .trim()
            .to_owned()
    }

    fn set(&self, name: &str, value: &str) {
        std::fs::write(self.scratch.join(name), format!("{value}\n")).expect("a state file");
    }

    fn user(&self) -> PathBuf {
        self.scratch.join("user")
    }

    fn deploy(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let path = path_ahead(&self.scratch.join("bin"));
        let mut cmd = isolated(Command::new(repo().join("scripts").join("deploy.sh")));
        let out = cmd
            .args(args)
            .env("PATH", path)
            .env("DEPLOY_STATE", &*self.scratch)
            .env(
                "DEPLOY_APP_BUILDS",
                repo().join("scripts").join("app-builds.sh"),
            )
            .env("XDG_RUNTIME_DIR", self.scratch.join("run"))
            .env("XDG_CACHE_HOME", self.scratch.join("cache"))
            .env("DEPLOY_GIT", real_git())
            .env("SUZATARY_DEPLOY_TOOL", super::gate_runs::train_tool())
            .env("SUZATARY_DEPLOY_INTERVAL", "1")
            .env("SUZATARY_DEPLOY_CACHE_POLL", "1")
            .env("SUZATARY_DEPLOY_JOURNEYS", "off")
            .env("SUZATARY_DEPLOY_NIXOS_MARKER", self.scratch.join("NIXOS"))
            .env_remove("SUZATARY_APP_URL")
            .envs(env.iter().copied())
            .output()
            .expect("deploy.sh runs");
        let log = self.log();
        assert!(
            !log.contains(UNCOMMITTED),
            "the path unit would have started a run on an uncommitted lock:\n{log}"
        );
        out
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.scratch.join("log")).unwrap_or_default()
    }

    fn restarted(&self) -> bool {
        self.log().contains("restart suzatary-web")
    }

    /// The source the lock runs: the source its publication names, or, for a lock from before
    /// the move to the publication, the commit it holds.
    fn lock(&self) -> String {
        let held = self.lock_holds();
        let mut cmd = isolated(Command::new("git"));
        let out = cmd
            .args([
                "log",
                "-1",
                "--format=%(trailers:key=Source,valueonly,separator=%x2C)",
                &held,
            ])
            .current_dir(self.scratch.join("core.git"))
            .output()
            .expect("git runs");
        let source = text(&out.stdout).trim().to_owned();
        if out.status.success() && !source.is_empty() {
            source
        } else {
            held
        }
    }

    /// The tree the source `rev`'s publication is in the store.
    fn store(&self, rev: &str) -> PathBuf {
        self.store_of(&self.core(rev))
    }

    /// The tree `held` is in the store, as a lock holds it.
    fn store_of(&self, held: &str) -> PathBuf {
        self.scratch.join("store").join(format!("app-{held}"))
    }

    fn app(&self) -> PathBuf {
        std::fs::canonicalize(self.scratch.join("roots").join("app")).expect("roots/app")
    }

    fn origin_subject(&self) -> String {
        subject(&self.scratch.join("origin.git"))
    }

    fn deploy_subject(&self) -> String {
        format!("Deploy {}", self.new)
    }

    fn revert_subject(&self) -> String {
        format!("Revert \"Deploy {}\"", self.new)
    }

    /// A file of the user repository, as it is now.
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.user().join(rel)).expect("a file of the user repository")
    }

    /// The files the last commit changed.
    fn changed(&self) -> String {
        run_git(&self.user(), &["show", "--name-only", "--format=", "HEAD"])
    }

    /// A file for `--instance` or `--flake`, written beside the state.
    fn carry(&self, rel: &str, content: &str) -> PathBuf {
        write(&self.scratch, rel, content);
        self.scratch.join(rel)
    }

    /// A deploy of `new` handed `flag` and the file at `carried`.
    fn deploy_carrying(&self, flag: &str, carried: &Path, env: &[(&str, &str)]) -> Output {
        let carried = carried.to_str().expect("utf-8");
        self.deploy(&[&self.new, flag, carried], env)
    }

    /// The root a run of `unit` leaves, naming the tree it runs.
    fn root_of_run(&self, unit: &str, tree: PathBuf) {
        let root = format!("{}-app", unit.trim_end_matches(".service"));
        std::os::unix::fs::symlink(tree, self.scratch.join("roots").join(root))
            .expect("the run's root");
    }

    /// The timers were stopped before the move and started again after it.
    fn assert_timers_back(&self, why: &str) {
        let log = self.log();
        let stopped = log
            .find("--user stop suzatary-triage.timer")
            .expect("stopped");
        let started = log
            .rfind("--user start suzatary-triage.timer")
            .expect("started again");
        assert!(stopped < started, "{why}: {log}");
    }

    fn no_copy_of_the_carried_file_is_left(&self) {
        let left: Vec<_> = std::fs::read_dir(self.user())
            .expect("the user repository")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".deploy-instance")
            })
            .collect();
        assert!(left.is_empty(), "the checked copy stays: {left:?}");
    }
}

const ROOTS: &str = "SUZATARY_DEPLOY_ROOTS_TIMEOUT";
const REVERT: &str = "SUZATARY_DEPLOY_REVERT_TIMEOUT";

/// A box set up for one case of a table.
type Setup = fn(&Box_);

/// An instance whose plugin world the new binary refuses.
const WORLD_BEHIND: &str =
    "[web]\napp_url = \"https://box.invalid/\"\n\n[[plugins]]\nworld = \"source@0.2.0\"\n";
const WORLD_CURRENT: &str =
    "[web]\napp_url = \"https://box.invalid/\"\n\n[[plugins]]\nworld = \"source@0.3.0\"\n";

/// Asserts that `out` stopped the deploy before anything moved or compiled: it says each of
/// `says` and "Nothing moved", the user repository and its origin stay at the seed, the lock is
/// the old one, and no run was asked for or unit stopped.
fn refused(name: &str, deployed: &Box_, out: &Output, says: &[&str]) {
    let stderr = text(&out.stderr);
    assert!(!out.status.success(), "{name}: {stderr}");
    for said in says.iter().chain(&["Nothing moved"]) {
        assert!(stderr.contains(said), "{name}: {said:?} in {stderr}");
    }
    assert_eq!(subject(&deployed.user()), "seed", "{name}");
    assert_eq!(deployed.origin_subject(), "seed", "{name}");
    assert_eq!(deployed.lock(), deployed.old, "{name}");
    let log = deployed.log();
    for acted in ["start --no-block", "compiled "] {
        assert!(!log.contains(acted), "{name}: {acted:?} in\n{log}");
    }
}

struct Stopped {
    name: &'static str,
    setup: Setup,
    /// The file `--instance` carries.
    carried: Option<&'static str>,
    says: &'static [&'static str],
}

const STOPPED: [Stopped; 11] = [
    Stopped {
        name: "live-half-red",
        setup: |d| d.set("live-half", "1"),
        carried: None,
        says: &["is RED"],
    },
    Stopped {
        name: "live-half-unavailable",
        setup: |d| d.set("live-half", "75"),
        carried: None,
        says: &["gave NO VERDICT"],
    },
    Stopped {
        name: "live-half-crashed",
        setup: |d| d.set("live-half", "2"),
        carried: None,
        says: &["gave NO VERDICT"],
    },
    Stopped {
        name: "fetch-fails",
        setup: |d| d.set("build-fails", ""),
        carried: None,
        says: &["could not fetch the builds of"],
    },
    Stopped {
        name: "instance-refused",
        setup: |d| write(&d.user(), "instance.toml", WORLD_BEHIND),
        carried: None,
        says: &[
            "the world is at version 0.2.0, and this host has 0.3.0",
            "must change in the same deploy",
        ],
    },
    Stopped {
        name: "carried-instance-refused",
        setup: |_| {},
        carried: Some(WORLD_BEHIND),
        says: &["refuses the carried instance"],
    },
    Stopped {
        name: "plugin-bundle-not-admitted",
        setup: |d| d.set("plugin-refused", ""),
        carried: None,
        says: &["REFUSED: its component is another digest"],
    },
    Stopped {
        name: "commit-refused",
        setup: |d| {
            let hooks = d.user().join(".git/hooks");
            let _ = suzatary_testkit::fake_program(&hooks, "pre-commit", "#!/bin/sh\nexit 1\n");
        },
        carried: None,
        says: &["would not commit"],
    },
    Stopped {
        name: "nix-refuses-the-pin",
        setup: |d| d.set("lock-refuses", ""),
        carried: None,
        says: &[],
    },
    Stopped {
        name: "no-unit-in-the-target",
        setup: |d| d.set("consists", ""),
        carried: None,
        says: &["no unit is part of suzatary-app.target", "box -- install"],
    },
    Stopped {
        name: "no-unit-in-the-target-on-nixos",
        setup: |d| {
            d.set("NIXOS", "");
            d.set("consists", "");
        },
        carried: None,
        says: &[
            "no unit is part of suzatary-app.target",
            "nixos-rebuild switch",
        ],
    },
];

/// Every check that can fail comes before the lock moves or a unit stops, and the live
/// instance stays as it was.
#[test]
fn deploy_whose_checks_fail_moves_nothing() {
    for row in STOPPED {
        let deployed = Box_::new(&format!("stopped-{}", row.name));
        deployed.set("next-result", "success");
        (row.setup)(&deployed);
        let live = deployed.read("instance.toml");
        let out = match row.carried {
            Some(content) => {
                let carried = deployed.carry("next-instance.toml", content);
                deployed.deploy_carrying("--instance", &carried, &[])
            }
            None => deployed.deploy(&[&deployed.new], &[]),
        };
        refused(row.name, &deployed, &out, row.says);
        assert!(
            row.name == "commit-refused" || !deployed.log().contains("--user stop"),
            "{}: nothing stopped before the checks",
            row.name
        );
        assert!(
            !row.name.starts_with("live-half") || !deployed.log().contains("/roots/deploy-shell"),
            "{}: the shell is built after the live half",
            row.name
        );
        assert_eq!(deployed.read("instance.toml"), live, "{}", row.name);
    }
}

/// A commit of the publication on a branch `fix/a` that master does not hold, its builds in the
/// store.
fn unlanded_fix(d: &Box_) -> String {
    let core = d.scratch.join("core.git");
    let tip = run_git(&core, &["rev-parse", "master"]);
    let tree = format!("{tip}^{{tree}}");
    let fix = run_git(&core, &["commit-tree", &tree, "-p", &tip, "-m", "a fix"]);
    run_git(&core, &["update-ref", "refs/heads/fix/a", &fix]);
    fill_store(&d.scratch.join("store"), &[], std::slice::from_ref(&fix));
    fix
}

/// The source `side`, passed over by publish: a `Skipped:` trailer names it.
fn skipped_side(d: &Box_) -> String {
    let core = d.scratch.join("core.git");
    let tip = run_git(&core, &["rev-parse", "master"]);
    let tree = format!("{tip}^{{tree}}");
    let trailers = format!("Source: {}\nSkipped: {}", d.new, d.side);
    let row = run_git(
        &core,
        &[
            "commit-tree",
            &tree,
            "-p",
            &tip,
            "-m",
            "Publish",
            "-m",
            &trailers,
        ],
    );
    run_git(&core, &["update-ref", "refs/heads/master", &row]);
    d.side.clone()
}

/// A rev the deploy cannot pin: how to make it, and what is said.
struct Unpinnable(&'static str, fn(&Box_) -> String, &'static [&'static str]);

const UNPINNABLE: [Unpinnable; 4] = [
    Unpinnable(
        "a pull request's middle commit",
        |d| d.side.clone(),
        &["is neither a commit of the first-parent chain"],
    ),
    Unpinnable(
        "a rev before the lock interface",
        |d| d.pre.clone(),
        &["predates deploys by lock"],
    ),
    Unpinnable(
        "a rev publish passed over",
        skipped_side,
        &["was skipped by publish"],
    ),
    Unpinnable(
        "a fix not yet landed, without --ref",
        unlanded_fix,
        &[
            "is neither a commit of the first-parent chain",
            "Source: trailer",
            "--ref",
        ],
    ),
];

/// A malformed rev and a rev that is no commit of what the lock follows (its tree never passed
/// the leak guard, or no gate ran it) stop the deploy before anything moves.
#[test]
fn deploy_refuses_a_rev_it_may_not_pin_before_moving_anything() {
    let deployed = Box_::new("malformed");
    for args in [
        &[][..],
        &["abc1234"][..],
        &[deployed.new.as_str(), deployed.new.as_str()][..],
    ] {
        let out = deployed.deploy(args, &[]);
        assert_eq!(out.status.code(), Some(64), "{args:?}");
    }
    for Unpinnable(name, rev, says) in UNPINNABLE {
        let deployed = Box_::new("unpinnable");
        deployed.set("next-result", "success");
        let rev = rev(&deployed);
        let out = deployed.deploy(&[&rev], &[(ROOTS, "1")]);
        refused(name, &deployed, &out, says);
    }
}

/// A fix not yet landed is deployed from its own branch with `--ref`: the pin carries it.
#[test]
fn deploy_pins_a_fix_branch_with_ref() {
    let deployed = Box_::new("ref");
    deployed.set("next-result", "success");
    let fix = unlanded_fix(&deployed);
    let out = deployed.deploy(&[&fix, "--ref", "fix/a"], &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(deployed.lock_holds(), fix);
    assert!(
        deployed.log().contains("ref=fix/a&rev="),
        "{}",
        deployed.log()
    );
}

/// A rev that is a commit of the declared branch's first-parent chain is pinned as it is, the
/// commit a user of the published repository sees, with no trailer read.
#[test]
fn deploy_pins_a_commit_of_the_branch_as_it_is() {
    let deployed = Box_::new("as-is");
    deployed.set("next-result", "success");
    let core = deployed.core(&deployed.new);
    let out = deployed.deploy(&[&core], &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(deployed.lock_holds(), core);
    assert_eq!(subject(&deployed.user()), format!("Deploy {core}"));
    assert!(!text(&out.stderr).contains("is published as"));
}

/// One deploy of a new rev, the path unit firing on the write and the cache holding every build,
/// and what it must have done: the lock alone committed, the builds made first and the run linking
/// them, the live half run between the fetch and the shell, and the roots run bound to the pin.
#[test]
fn deploy_of_a_new_rev_checks_and_builds_before_it_moves_the_lock_alone() {
    let deployed = Box_::new("happy");
    deployed.set("next-result", "success");
    deployed.set("path-unit", "");
    let user = deployed.user();
    write(&user, "state.json", "{\"a\": 1}\n");
    run_git(&user, &["add", "state.json"]);

    let out = deployed.deploy(&[&deployed.new], &[PUBLICATIONS]);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    for said in [
        "the binary cache held every build",
        "exactly the builds the deploy made",
    ] {
        assert!(stderr.contains(said), "{said}: {stderr}");
    }
    let log = deployed.log();
    assert!(
        !log.contains("roots refuses") && !log.contains("compiled "),
        "{log}"
    );
    assert!(
        !log.contains("gh "),
        "a held cache asks GitHub nothing:\n{log}"
    );
    assert_the_lock_alone_is_committed_and_pushed(&deployed);
    assert_the_builds_precede_the_move(&deployed);
    assert_the_live_half_runs_between_the_fetch_and_the_shell(&deployed);
    assert_the_roots_run_admits_only_the_pin(&deployed);
}

fn assert_the_lock_alone_is_committed_and_pushed(deployed: &Box_) {
    let user = deployed.user();
    assert_eq!(subject(&user), deployed.deploy_subject());
    assert_eq!(deployed.changed(), "flake.lock", "the lock alone");
    assert_eq!(
        run_git(&user, &["diff", "--cached", "--name-only"]),
        "state.json",
        "a staged change of the data tree stays staged"
    );
    assert_eq!(deployed.origin_subject(), deployed.deploy_subject());
    let log = deployed.log();
    let ended = log.find("roots run ends").expect("the run ends");
    let restarted = log.find("restart suzatary-web").expect("the web restarts");
    assert!(ended < restarted, "the web restarts after the run: {log}");
}

/// The deploy builds what the lock will name before it moves the lock, under roots of its own;
/// the run after the move links those very paths, and the deploy's own roots are gone.
fn assert_the_builds_precede_the_move(deployed: &Box_) {
    let log = deployed.log();
    let built = log
        .find("/roots/deploy-bin")
        .expect("the deploy builds the binary");
    let shell = log
        .find("/roots/deploy-shell")
        .expect("the deploy builds the shell");
    let moved = log
        .find(&format!("show lock={}", deployed.core(&deployed.new)))
        .expect("the lock moves");
    assert!(built < moved && shell < moved, "{log}");
    let checked = log
        .find(&format!(
            "suzatary --instance {} verify from {}",
            deployed.user().join("instance.toml").display(),
            deployed.store(&deployed.new).display()
        ))
        .expect("the new binary reads the live instance");
    assert!(shell < checked && checked < moved, "{log}");
    let roots = deployed.scratch.join("roots");
    let store = deployed.store(&deployed.new);
    for output in ["bin", "plugins", "shell"] {
        assert_eq!(
            std::fs::canonicalize(roots.join(format!("lock-{output}"))).expect("a link"),
            PathBuf::from(format!("{}-{output}", store.display())),
        );
    }
    let left: Vec<_> = std::fs::read_dir(&roots)
        .expect("the roots")
        .map(|entry| entry.expect("an entry").file_name())
        .filter(|name| {
            name.to_string_lossy().starts_with("deploy-")
                || name.to_string_lossy().starts_with("previous-")
        })
        .collect();
    assert!(left.is_empty(), "the deploy's roots stay: {left:?}");
}

/// The live half runs at exactly the commit the lock will name, in the deploy's own worktree of
/// it against the served instance and none of the caller's variables, with its builds from the
/// cache; the worktree is gone after.
fn assert_the_live_half_runs_between_the_fetch_and_the_shell(deployed: &Box_) {
    let git_dir = run_git(&deployed.user(), &["rev-parse", "--absolute-git-dir"]);
    let tree = format!("{git_dir}/suzatary-deploy-live");
    let log = deployed.log();
    let ran = log
        .find(&format!(
            "live half at {} in {tree} reading {}, builds cache, inherited nothing: --command \
             scripts/merge-gate.sh --only-live --full",
            deployed.core(&deployed.new),
            deployed.user().join("instance.toml").display()
        ))
        .unwrap_or_else(|| panic!("the live half runs at the rev:\n{log}"));
    let fetched = log.find("/roots/deploy-bin").expect("the deploy fetches");
    let shell = log
        .find("/roots/deploy-shell")
        .expect("the deploy makes the shell");
    assert!(fetched < ran && ran < shell, "{log}");
    assert!(!Path::new(&tree).exists(), "the worktree is gone");
}

/// What the roots run will admit (`scripts/followed.sh admit`): the revision this deploy pinned,
/// and no other commit of the chain, though the lock named `old` before.
fn assert_the_roots_run_admits_only_the_pin(deployed: &Box_) {
    let user = deployed.user();
    let mirror = run_git(&user, &["rev-parse", "--absolute-git-dir"]) + "/suzatary-followed.git";
    let remote = run_git(Path::new(&mirror), &["config", "suzatary.remote"]);
    let admits = |rev: &str| {
        isolated(Command::new(repo().join("scripts").join("followed.sh")))
            .args(["admit", &mirror, &remote, "master", rev])
            .output()
            .expect("runs")
            .status
            .success()
    };
    assert!(admits(&deployed.core(&deployed.new)), "what it pinned");
    assert!(!admits(&deployed.core(&deployed.old)), "a lock replaced");
    assert!(!admits(&deployed.core(&deployed.pre)), "no deploy chose it");
}

/// A run under way ends before the lock moves, and a deploy of the locked rev commits nothing
/// yet still redeploys.
#[test]
fn deploy_lets_a_run_under_way_finish_and_redeploys_the_locked_rev() {
    let busy = Box_::new("busy");
    busy.set("busy", "3");
    busy.set("next-result", "success");
    let out = busy.deploy(&[&busy.new], &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let log = busy.log();
    let first_end = log.find("roots run ends").expect("the earlier run ends");
    let moved = log
        .find(&format!("show lock={}", busy.core(&busy.new)))
        .expect("the lock moves");
    assert!(first_end < moved, "{log}");

    let again = Box_::new("again");
    again.set("next-result", "success");
    let out = again.deploy(&[&again.old], &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(subject(&again.user()), "seed");
    assert!(again.restarted());
}

struct Reverted {
    name: &'static str,
    setup: Setup,
    env: &'static [(&'static str, &'static str)],
    says: &'static [&'static str],
}

/// Each way a run of the roots unit does not deliver exactly the builds the deploy made.
const REVERTED: [Reverted; 7] = [
    // The run `start --no-block` asked for has not begun at the first read, which shows the
    // previous run's success; the run that does begin fails.
    Reverted {
        name: "stale-success-then-failure",
        setup: |d| d.set("next-result", "failed"),
        env: &[(ROOTS, "5")],
        says: &["Result=failed"],
    },
    Reverted {
        name: "builds-not-its-own",
        setup: |d| {
            d.set("next-result", "success");
            d.set("drift", "");
        },
        env: &[(ROOTS, "5")],
        says: &["which the deploy built"],
    },
    Reverted {
        name: "output-it-did-not-build",
        setup: |d| {
            d.set("next-result", "success");
            d.set("extra", "");
        },
        env: &[(ROOTS, "5")],
        says: &["an output only one side builds"],
    },
    Reverted {
        name: "links-another-tree",
        setup: |d| {
            d.set("next-result", "success");
            d.set("links", &d.store_of(&d.side).display().to_string());
        },
        env: &[(ROOTS, "5")],
        says: &[
            "the app the lock names",
            "roots/app is the previous app again",
        ],
    },
    Reverted {
        name: "no-run-after-the-move",
        setup: |_| {},
        env: &[(ROOTS, "1"), (REVERT, "1")],
        says: &["no suzatary-roots run started after the move"],
    },
    // A run still building the new rev would link it when it ends: the revert stops it.
    Reverted {
        name: "still-building",
        setup: |d| {
            d.set("next-result", "success");
            d.set("path-unit", "");
            d.set("long-run", &d.core(&d.new));
        },
        env: &[(ROOTS, "1")],
        says: &["roots/app is the previous app again"],
    },
    // The run it could not stop is still building: the revert says so and still pushes.
    Reverted {
        name: "revert-cannot-relink",
        setup: |d| {
            d.set("next-result", "success");
            d.set("path-unit", "");
            d.set("long-run", &d.core(&d.new));
            d.set("stop-fails", "");
        },
        env: &[(ROOTS, "1"), (REVERT, "1")],
        says: &["no run relinked the previous app"],
    },
];

/// A deploy whose run does not deliver is reverted in a commit of its own and the revert is
/// pushed, with the web never restarted, the previous app rooted and the timers started again.
#[test]
fn deploy_reverts_and_pushes_when_the_run_does_not_deliver_its_builds() {
    for row in REVERTED {
        let deployed = Box_::new(&format!("reverted-{}", row.name));
        (row.setup)(&deployed);
        let out = deployed.deploy(&[&deployed.new], row.env);
        let (stderr, name) = (text(&out.stderr), row.name);
        assert!(!out.status.success(), "{name}: {stderr}");
        for said in row.says {
            assert!(stderr.contains(said), "{name}: {said:?} in {stderr}");
        }
        assert!(!deployed.restarted(), "{name}: {}", deployed.log());
        let user = deployed.user();
        assert_eq!(subject(&user), deployed.revert_subject(), "{name}");
        assert_eq!(
            run_git(&user, &["log", "-1", "--format=%s", "HEAD~1"]),
            deployed.deploy_subject(),
            "{name}: history only grows"
        );
        assert_eq!(deployed.lock(), deployed.old, "{name}");
        assert_eq!(
            deployed.origin_subject(),
            deployed.revert_subject(),
            "{name}"
        );
        assert_eq!(deployed.app(), deployed.store(&deployed.old), "{name}");
        assert_eq!(
            std::fs::canonicalize(deployed.scratch.join("roots/previous-bin"))
                .expect("the previous binary stays rooted"),
            PathBuf::from(format!("{}-bin", deployed.store(&deployed.old).display())),
            "{name}"
        );
        deployed.assert_timers_back(name);
    }
}

/// TERM while the deploy waits for the roots run is a failure like any other: the deploy is
/// reverted, the previous app relinked, the revert pushed and the timers started again.
#[test]
fn deploy_terminated_mid_wait_reverts_and_pushes() {
    let deployed = Box_::new("term-wait");
    deployed.set("next-result", "success");
    deployed.set("long-run", &deployed.core(&deployed.new));
    deployed.set("term-at-move", &deployed.core(&deployed.old));
    // Long enough that the signal, not the wait, ends the deploy.
    let out = deployed.deploy(&[&deployed.new], &[(ROOTS, "60"), (REVERT, "1")]);
    assert_eq!(out.status.code(), Some(143), "{}", text(&out.stderr));
    assert!(
        deployed.log().contains("deploy sent TERM"),
        "{}",
        deployed.log()
    );
    assert!(!deployed.restarted(), "{}", deployed.log());
    assert_eq!(deployed.origin_subject(), deployed.revert_subject());
    assert_eq!(deployed.lock(), deployed.old);
    assert_eq!(deployed.app(), deployed.store(&deployed.old));
    deployed.assert_timers_back("terminated");
}

/// NO RUN OF ONE APP OVERLAPS A UNIT OF THE OTHER: a run of another app under way ends before
/// anything stops (the nightly gate's by name), the timers stop, nothing started since, the lock
/// moves, the units restart, and the timers start again before the record of the deploy is
/// pushed. A run already on the new app is not waited for. A run that does not end within the
/// bound, or a signal during the wait, fails the deploy with nothing moved and nothing stopped.
#[test]
fn deploy_moves_nothing_while_a_run_of_another_app_runs() {
    let timer = "suzatary-triage.timer";
    for (case, run, root, listings) in [
        ("ends", "suzatary-triage.service", Some(false), "2"),
        ("nightly", "suzatary-nightly-gate.service", None, "2"),
        (
            "on-the-new-app",
            "suzatary-triage.service",
            Some(true),
            "100000",
        ),
        (
            "never-ends",
            "suzatary-plugins.service",
            Some(false),
            "100000",
        ),
        (
            "signalled",
            "suzatary-plugins.service",
            Some(false),
            "100000",
        ),
    ] {
        let deployed = Box_::new(&format!("runs-{case}"));
        deployed.set("next-result", "success");
        deployed.set(&format!("run-{run}"), listings);
        if case == "signalled" {
            deployed.set("term-at-wait", "");
        }
        if let Some(new) = root {
            deployed.root_of_run(
                run,
                deployed.store(if new { &deployed.new } else { &deployed.old }),
            );
        }
        // A run listed twice ends at the third look, the last the bound allows.
        let out = deployed.deploy(
            &[&deployed.new],
            &[("SUZATARY_DEPLOY_RUNS_TIMEOUT", "2"), (REVERT, "1")],
        );
        let (stderr, log) = (text(&out.stderr), deployed.log());
        if case == "never-ends" || case == "signalled" {
            assert!(!out.status.success(), "{case}");
            if case == "never-ends" {
                assert!(
                    stderr.contains(&format!("{run} still ran after 2s"))
                        && stderr.contains("Nothing moved"),
                    "{case}: {stderr}"
                );
            }
            assert_eq!(deployed.lock(), deployed.old, "{case}");
            assert!(!deployed.restarted(), "{case}: {log}");
            assert!(
                !log.contains(&format!("--user stop {timer}")),
                "{case}: nothing stopped: {log}"
            );
            continue;
        }
        assert!(out.status.success(), "{case}: {stderr}");
        let stopped = log.find(&format!("--user stop {timer}")).expect("stopped");
        let started = log
            .rfind(&format!("--user start {timer}"))
            .expect("started again");
        let ended = log.find("roots run ends").expect("the run ends");
        let restart = log.find("try-restart suzatary-web").expect("restarted");
        let pushed = log.rfind("prodrome record").expect("the stores recorded");
        assert!(
            stopped < ended && ended < restart && restart < started && started < pushed,
            "{case}: {log}"
        );
        assert!(
            stderr.contains(&format!("{timer} is active")),
            "{case}: {stderr}"
        );
        let waited = stderr.contains("a run of another app, to end before the move");
        assert_eq!(waited, case != "on-the-new-app", "{case}: {stderr}");
        if waited {
            let listed = log.rfind(&format!("{run} listed")).expect("listed");
            assert!(
                listed < stopped,
                "{case}: waited before anything stopped: {log}"
            );
        }
    }
}

/// A run of the old app can begin after the first look: one the old watcher starts after the
/// stop is waited for there, and one it starts after the second look, which resolved the old app
/// before the link, is waited for after the link and before any unit restarts; one that does not
/// end there reverts the deploy.
#[test]
fn deploy_looks_again_after_the_stop_and_after_the_link() {
    for (case, at, left) in [
        ("after-the-stop", "2", "1"),
        ("after-the-second-look", "3", "1"),
        ("never-ends-after-the-link", "3", "100000"),
    ] {
        let deployed = Box_::new(&format!("looks-{case}"));
        deployed.set("next-result", "success");
        deployed.set("appear-suzatary-triage.service", &format!("{at} {left}"));
        deployed.root_of_run("suzatary-triage.service", deployed.store(&deployed.old));
        let out = deployed.deploy(
            &[&deployed.new],
            &[("SUZATARY_DEPLOY_RUNS_TIMEOUT", "1"), (REVERT, "1")],
        );
        let (stderr, log) = (text(&out.stderr), deployed.log());
        let stopped = log
            .find("--user stop suzatary-triage.timer")
            .expect("stopped");
        let listed = log.find("suzatary-triage.service listed").expect("listed");
        match case {
            "after-the-stop" => {
                assert!(out.status.success(), "{case}: {stderr}");
                assert!(stderr.contains("to end after the stop"), "{case}: {stderr}");
                assert!(stopped < listed, "{case}: {log}");
            }
            "after-the-second-look" => {
                assert!(out.status.success(), "{case}: {stderr}");
                assert!(
                    stderr.contains("to end after the link, before the units restart"),
                    "{case}: {stderr}"
                );
                let ended = log.find("roots run ends").expect("linked");
                let restart = log.find("try-restart suzatary-web").expect("restarted");
                assert!(ended < listed && listed < restart, "{case}: {log}");
            }
            _ => {
                assert!(!out.status.success(), "{case}");
                assert!(
                    stderr.contains("The deploy is reverted"),
                    "{case}: {stderr}"
                );
                assert!(!deployed.restarted(), "{case}: {log}");
                assert_eq!(deployed.lock(), deployed.old, "{case}");
            }
        }
    }
}

/// Once the roots run links the new app, every running unit of suzatary-app.target is
/// restarted onto it and checked to run it, and the mail watcher, stopped with the timers before
/// the move, starts with them after it; a stopped one stays down; one that will not restart,
/// listed before the web, fails the deploy by name after the web restarted, and the deploy, live
/// by then, is kept.
#[test]
fn deploy_restarts_every_running_unit_that_runs_the_app() {
    let watcher = "suzatary-mail-idle.service";
    let other = "suzatary-other.service";
    for (case, state, refuses) in [
        ("watching", "active", false),
        ("crash-looping", "activating", false),
        ("no-account", "inactive", false),
        ("stopped-broken", "failed", false),
        ("wont-restart", "active", true),
    ] {
        let deployed = Box_::new(&format!("units-{case}"));
        deployed.set("next-result", "success");
        deployed.set(&format!("state-{watcher}"), state);
        if refuses {
            deployed.set("wont-restart", other);
            deployed.set(
                "consists",
                &format!("{other} {watcher} suzatary-web.service"),
            );
        }
        let out = deployed.deploy(&[&deployed.new], &[]);
        let (stderr, log) = (text(&out.stderr), deployed.log());
        let started = log.find(&format!("--user start {watcher}"));
        let rooted = std::fs::canonicalize(
            deployed
                .scratch
                .join("roots")
                .join("suzatary-mail-idle-app"),
        )
        .ok();
        assert!(deployed.restarted(), "{case}: {log}");
        if refuses {
            assert!(!out.status.success(), "{case}");
            assert!(
                stderr.contains(&format!("{other} would not restart")),
                "{case}: {stderr}"
            );
            assert!(
                stderr.contains("suzatary-web.service restarted onto"),
                "{case}: the record names what runs the new rev: {stderr}"
            );
            assert_eq!(
                deployed.origin_subject(),
                format!("Deploy {}", deployed.new),
                "{case}: the units run it, so the record is pushed"
            );
        } else if state == "active" || state == "activating" {
            assert!(out.status.success(), "{case}: {stderr}");
            let ended = log.find("roots run ends").expect("the run ends");
            assert!(started.is_some_and(|at| ended < at), "{case}: {log}");
            assert!(
                !log.contains(&format!("try-restart {watcher}")),
                "{case}: {log}"
            );
            assert_eq!(rooted, Some(deployed.store(&deployed.new)), "{case}");
        } else {
            assert!(out.status.success(), "{case}: {stderr}");
            assert!(started.is_none(), "{case}: {log}");
            assert!(
                stderr.contains(&format!("left {watcher} {state}")),
                "{case}: {stderr}"
            );
            assert_eq!(rooted, None, "{case}: the watcher never started");
        }
    }
}

struct Undone {
    name: &'static str,
    state: &'static [(&'static str, &'static str)],
    env: &'static [(&'static str, &'static str)],
    says: &'static [&'static str],
    /// A line the deploy must not print.
    never_says: &'static str,
    logged: &'static str,
}

/// Where the deploy is live and something is left undone.
const UNDONE: [Undone; 3] = [
    Undone {
        name: "timer-not-started",
        state: &[("wont-start", "suzatary-triage.timer")],
        env: &[],
        says: &[
            "suzatary-triage.timer is inactive",
            "did not start again; run: systemctl --user start suzatary-triage.timer",
            "is live, but",
        ],
        never_says: "restarted but runs",
        logged: "--user start suzatary-mail-idle.service",
    },
    Undone {
        name: "watcher-not-started",
        state: &[("wont-start", "suzatary-mail-idle.service")],
        env: &[("SUZATARY_DEPLOY_UNITS_TIMEOUT", "30")],
        says: &["suzatary-mail-idle.service did not start again"],
        never_says: "restarted but runs",
        logged: "prodrome record",
    },
    Undone {
        name: "heads-not-recorded",
        state: &[("record-fails", "")],
        env: &[],
        says: &["prodrome record", "is live, but"],
        never_says: "restarted but runs",
        logged: "--user start suzatary-triage.timer",
    },
];

/// A paused unit that does not start again is named, with the command that starts it, each
/// start is tried, and the deploy, live by then, ends non-zero; so does a record of the stores'
/// heads that fails.
#[test]
fn deploy_says_what_it_left_undone() {
    for row in UNDONE {
        let deployed = Box_::new(&format!("left-{}", row.name));
        deployed.set("next-result", "success");
        for (file, value) in row.state {
            deployed.set(file, value);
        }
        let out = deployed.deploy(&[&deployed.new], row.env);
        let (stderr, log) = (text(&out.stderr), deployed.log());
        assert!(!out.status.success(), "{}: {stderr}", row.name);
        assert!(deployed.restarted(), "{}: live: {log}", row.name);
        for said in row.says {
            assert!(stderr.contains(said), "{}: {said:?} in {stderr}", row.name);
        }
        assert!(!stderr.contains(row.never_says), "{}: {stderr}", row.name);
        assert!(log.contains(row.logged), "{}: {log}", row.name);
    }
}

/// A plugin bundle the new binary admits is said; one whose component alone was built again is
/// admitted with the new digest written to the instance, which the deploy carries in its one
/// commit with no `--instance` from a person.
#[test]
fn deploy_carries_the_instance_the_binary_repinned() {
    let admitted = Box_::new("plugin-admitted");
    admitted.set("next-result", "success");
    let out = admitted.deploy(&[&admitted.new], &[]);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(
        stderr.contains("the plugins' bundles are admitted: plugin ics: release:ics admitted"),
        "{stderr}"
    );

    let repinned = Box_::new("plugin-repinned");
    repinned.set("next-result", "success");
    repinned.set("plugin-repinned", "");
    let out = repinned.deploy(&[&repinned.new], &[]);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("component re-pinned"), "{stderr}");
    let log = repinned.log();
    assert!(
        log.contains("--live") && log.contains("--repin-to"),
        "{log}"
    );
    assert_eq!(repinned.changed(), "flake.lock\ninstance.toml");
    assert!(
        repinned
            .read("instance.toml")
            .ends_with("repinned = true\n")
    );
}

/// A box and the file `flag` carries: for `--instance`, the instance the old app reads, committed,
/// and one the old app would refuse; for `--flake`, a box still on the app's own origin and the
/// flake that declares the publication. Answers the box, the file's name in the repository and
/// the carried file.
fn carrying(flag: &str) -> (Box_, &'static str, PathBuf) {
    if flag == "--instance" {
        let deployed = Box_::new("carried-instance");
        write(&deployed.user(), "instance.toml", WORLD_BEHIND);
        run_git(
            &deployed.user(),
            &["commit", "-q", "-am", "the instance the old app reads"],
        );
        let carried = deployed.carry("next-instance.toml", WORLD_CURRENT);
        (deployed, "instance.toml", carried)
    } else {
        let deployed = Box_::before_the_move("carried-flake");
        let declared = declaring(&deployed.scratch.join("core.git"));
        let carried = deployed.carry("next-flake.nix", &declared);
        (deployed, "flake.nix", carried)
    }
}

/// A file the new binary reads and the old does not is carried by the deploy: the binary checks
/// the carried instance (not the live one, which it refuses), and the one "Deploy" commit writes
/// the file together with the lock.
#[test]
fn deploy_commits_what_it_carries_in_one_commit_with_the_lock() {
    for flag in ["--instance", "--flake"] {
        let (deployed, file, carried) = carrying(flag);
        deployed.set("next-result", "success");
        let (before, content) = (
            deployed.read(file),
            std::fs::read_to_string(&carried).expect("it"),
        );
        let out = deployed.deploy_carrying(flag, &carried, &[]);
        assert!(out.status.success(), "{flag}: {}", text(&out.stderr));
        assert_eq!(
            subject(&deployed.user()),
            deployed.deploy_subject(),
            "{flag}"
        );
        assert_eq!(
            deployed.changed(),
            format!("flake.lock\n{file}"),
            "{flag}: one commit moves both"
        );
        assert_ne!(before, content, "{flag}");
        assert_eq!(deployed.read(file), content, "{flag}");
        assert_eq!(
            deployed.lock_holds(),
            deployed.core(&deployed.new),
            "{flag}"
        );
        assert!(deployed.restarted(), "{flag}");
        deployed.no_copy_of_the_carried_file_is_left();
        assert_eq!(
            deployed.origin_subject(),
            deployed.deploy_subject(),
            "{flag}"
        );
    }
}

/// A deploy that carried a file and never ran is reverted whole: the revert puts the lock and
/// the file back in one commit, so the old units keep reading what they read.
#[test]
fn deploy_reverted_puts_what_it_carried_back_with_the_lock() {
    for flag in ["--instance", "--flake"] {
        let (deployed, file, carried) = carrying(flag);
        deployed.set("next-result", "failed");
        let (before, held) = (deployed.read(file), deployed.lock_holds());
        let out = deployed.deploy_carrying(flag, &carried, &[(ROOTS, "5")]);
        assert!(!out.status.success(), "{flag}");
        assert_eq!(
            subject(&deployed.user()),
            deployed.revert_subject(),
            "{flag}"
        );
        assert_eq!(deployed.changed(), format!("flake.lock\n{file}"), "{flag}");
        assert_eq!(deployed.read(file), before, "{flag}");
        assert_eq!(deployed.lock_holds(), held, "{flag}");
        assert!(!deployed.restarted(), "{flag}");
        assert_eq!(deployed.app(), deployed.store_of(&held), "{flag}");
    }
}

/// The build is unbounded and the old web keeps saving settings into the instance while it
/// runs: a carried file made from the instance before the save would lose it, so the move
/// refuses, naming the change, and nothing moves.
#[test]
fn deploy_refuses_a_carried_instance_when_the_live_one_moved_during_the_build() {
    let deployed = Box_::new("carried-moved");
    deployed.set("next-result", "success");
    deployed.set("save-during-build", "");
    let carried = deployed.carry("next-instance.toml", WORLD_CURRENT);
    let out = deployed.deploy_carrying("--instance", &carried, &[]);
    let stderr = text(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert!(stderr.contains("instance.toml moved while"), "{stderr}");
    assert!(
        stderr.contains("saved while it built"),
        "the change is named: {stderr}"
    );
    assert_eq!(deployed.lock(), deployed.old, "the lock did not move");
    assert_eq!(subject(&deployed.user()), "a settings save");
    assert!(
        deployed
            .read("instance.toml")
            .contains("saved while it built"),
        "the save survives"
    );
    assert!(!deployed.restarted());
}

/// A carried file is read once, at the start: a source that changes or disappears while the
/// deploy runs is checked and committed as it read then, and no copy is left beside the live
/// instance when the deploy is stopped by a signal.
#[test]
fn deploy_reads_its_carried_file_once_and_leaves_no_copy_on_a_signal() {
    let deployed = Box_::new("carried-once");
    deployed.set("next-result", "success");
    let carried = deployed.carry("next-instance.toml", WORLD_CURRENT);
    // Removed by the first build, long before the check and the commit read it.
    deployed.set("rm-during-build", carried.to_str().expect("utf-8"));
    let out = deployed.deploy_carrying("--instance", &carried, &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(!carried.exists(), "the source went during the build");
    assert_eq!(deployed.read("instance.toml"), WORLD_CURRENT);

    let stopped = Box_::new("carried-term");
    stopped.set("next-result", "success");
    stopped.set("term-at-verify", "");
    let carried = stopped.carry("next-instance.toml", WORLD_CURRENT);
    let out = stopped.deploy_carrying("--instance", &carried, &[]);
    assert_eq!(out.status.code(), Some(143), "{}", text(&out.stderr));
    stopped.no_copy_of_the_carried_file_is_left();
    assert_eq!(stopped.lock(), stopped.old);
}

/// The beside copy is gone once the lock moves: the journeys read the served instance, which
/// declares its one store only in the carried content.
#[test]
fn deploy_carrying_an_instance_runs_the_journeys_over_the_served_instance() {
    let deployed = Box_::new("carried-journeys");
    deployed.set("next-result", "success");
    std::fs::create_dir(deployed.user().join("events")).expect("a store");
    let carried = deployed.carry(
        "next-instance.toml",
        &format!("{WORLD_CURRENT}\n[[chains]]\nevents = \"events\"\n"),
    );
    let out = deployed.deploy_carrying(
        "--instance",
        &carried,
        &[("SUZATARY_DEPLOY_JOURNEYS", "60")],
    );
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}\n{}", deployed.log());
    assert!(
        stderr.contains("journeys-live: green 1 journeys"),
        "{stderr}"
    );
    assert!(
        deployed.log().contains("journeys read [web]"),
        "{}",
        deployed.log()
    );
}

/// A run the bound cuts says it ran out of time, with the journeys it had green, and the deploy
/// goes back as for a red one.
#[test]
fn deploy_names_a_journeys_run_cut_by_its_bound_as_out_of_time_and_reverts() {
    let deployed = Box_::new("journeys-out-of-time");
    deployed.set("next-result", "success");
    deployed.set("journeys-slow", "");
    std::fs::create_dir(deployed.user().join("events")).expect("a store");
    let carried = deployed.carry(
        "next-instance.toml",
        &format!("{WORLD_CURRENT}\n[[chains]]\nevents = \"events\"\n"),
    );
    let out =
        deployed.deploy_carrying("--instance", &carried, &[("SUZATARY_DEPLOY_JOURNEYS", "1")]);
    let stderr = text(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert!(
        stderr.contains("journeys-live: out of time after")
            && stderr.contains("1 journeys green, 0 failed"),
        "{stderr}"
    );
    assert!(!stderr.contains("journeys-live: red"), "{stderr}");
    assert_eq!(deployed.lock(), deployed.old, "the deploy went back");
}

/// Once the web restarts the units run the new app, so a failure or a stop after it is said, not
/// reverted: the deploy commit is kept and pushed, and the message says how to finish. When the
/// web runs another app the log names what runs; when this deploy carried the instance, the way
/// back carries the instance the previous rev read, so it runs as printed.
#[test]
fn deploy_failing_after_the_restart_keeps_and_pushes_the_deploy_and_says_how_to_finish() {
    for case in [
        "web-runs-another-app",
        "terminated",
        "terminated-carrying-the-instance",
    ] {
        let deployed = Box_::new(&format!("after-{case}"));
        deployed.set("next-result", "success");
        let carrying = case.ends_with("instance");
        let out = if case == "web-runs-another-app" {
            deployed.set(
                "web-app",
                &deployed.store_of(&deployed.old).display().to_string(),
            );
            deployed.deploy(&[&deployed.new], &[("SUZATARY_DEPLOY_UNITS_TIMEOUT", "1")])
        } else {
            deployed.set("term-at-restart", "");
            let carried = deployed.carry("next-instance.toml", WORLD_CURRENT);
            if carrying {
                deployed.deploy_carrying("--instance", &carried, &[])
            } else {
                deployed.deploy(&[&deployed.new], &[])
            }
        };
        let stderr = text(&out.stderr);
        if case == "web-runs-another-app" {
            assert!(!out.status.success(), "{case}: {stderr}");
        } else {
            assert_eq!(out.status.code(), Some(143), "{case}: {stderr}");
        }
        assert!(deployed.restarted(), "{case}");
        assert!(
            stderr.contains(&format!("re-run scripts/deploy.sh {}", deployed.new)),
            "{case}: {stderr}"
        );
        assert!(
            case != "web-runs-another-app" || stderr.contains("the app the lock names"),
            "{case}: {stderr}"
        );
        assert_eq!(
            subject(&deployed.user()),
            deployed.deploy_subject(),
            "{case}"
        );
        assert_eq!(
            deployed.origin_subject(),
            deployed.deploy_subject(),
            "{case}"
        );
        assert_eq!(deployed.lock(), deployed.new, "{case}");
        if carrying {
            let head = run_git(&deployed.user(), &["rev-parse", "HEAD"]);
            assert!(
                stderr.contains(&format!(
                    "git -C {} show {}^:instance.toml >/tmp/instance-before.toml && scripts/deploy.sh {} --instance /tmp/instance-before.toml",
                    deployed.user().display(),
                    &head[..12],
                    deployed.core(&deployed.old)
                )),
                "{case}: {stderr}"
            );
        }
    }
}

/// A deploy of `new` whose binary cache holds none of its builds until a publication run succeeds,
/// the stubs reading the state files `state` (without `runs`, no run appears) and `env`.
fn awaiting(name: &str, state: &[(&str, &str)], env: &[(&str, &str)]) -> (Box_, Output) {
    let deployed = Box_::new(name);
    deployed.set("next-result", "success");
    deployed.set("uncached", "");
    for (file, value) in state {
        deployed.set(file, value);
    }
    let out = deployed.deploy(&[&deployed.new], env);
    (deployed, out)
}

const PUBLICATIONS: (&str, &str) = ("SUZATARY_DEPLOY_PUBLICATIONS", "owner/core");

/// A deploy compiles none of the app: on 2026-12-02 one built the release on the box's two cores
/// for over 40 minutes while publication.yml built the same paths. Where the cache holds every
/// build it asks GitHub nothing; where it does not yet, it waits for the commit's publication run
/// of either event, saying so every 180 s, and fetches once the run succeeded, past Nix's memory
/// of the first miss. Neither the deploy nor the roots run after it compiles an output.
#[test]
fn deploy_fetches_its_builds_and_waits_for_the_publication_run_to_fill_the_cache() {
    let runs = "queued \nin_progress \nin_progress \nin_progress \ncompleted success";
    let poll = [
        PUBLICATIONS,
        ("SUZATARY_DEPLOY_CACHE_POLL", "90"),
        ("SUZATARY_DEPLOY_CACHE_TIMEOUT", "360"),
    ];
    let (deployed, out) = awaiting("cache-filled", &[("runs", runs)], &poll);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    let core = deployed.core(&deployed.new);
    assert_eq!(deployed.lock_holds(), core);
    let short = &core[..12];
    for said in [
        format!("after 0s, the publication run of {short} is queued"),
        format!("after 180s, the publication run of {short} is in_progress"),
        "succeeded (https://github.test/runs/7): fetching its builds".to_owned(),
    ] {
        assert!(stderr.contains(&said), "{said}:\n{stderr}");
    }
    assert_eq!(
        stderr.matches("publication-run: after").count(),
        2,
        "{stderr}"
    );
    let log = deployed.log();
    assert!(
        log.contains("gh run list --repo owner/core --workflow publication.yml --limit 50 ")
            && log.contains(&format!("Publication cache {core}")),
        "the run of either event, found by its run-name:\n{log}"
    );
    assert!(!log.contains("compiled "), "{log}");
    let asked = log.find("gh run list").expect("asked");
    let live = log.find("live half at").expect("the live half runs");
    assert!(
        asked < live,
        "the live half runs once the cache is full:\n{log}"
    );
}

/// The nix-daemon of an untrusted user keeps the first fetch's miss for its TTL, so the fetch is
/// repeated every 20 s, at most 100 s here: a memory that ends within the bound lets the deploy
/// through.
#[test]
fn deploy_fetches_again_while_the_daemon_remembers_a_miss() {
    let state = [("runs", "completed success"), ("remembered", "3")];
    let env = [PUBLICATIONS, ("SUZATARY_DEPLOY_FETCH_BOUND", "100")];
    let (deployed, out) = awaiting("memory-fits", &state, &env);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert_eq!(deployed.lock_holds(), deployed.core(&deployed.new));
    assert_eq!(
        stderr.matches("fetching again after").count(),
        3,
        "{stderr}"
    );
    assert!(!deployed.log().contains("compiled "));
}

struct Cold {
    name: &'static str,
    /// The state files: the run's status in turn, one per question (none: no run appears), and
    /// how its build step concluded as `gh run view` answers.
    state: &'static [(&'static str, &'static str)],
    env: &'static [(&'static str, &'static str)],
    says: &'static [&'static str],
}

/// What stops a deploy whose cache is cold, with the bounds short.
const COLD: [Cold; 7] = [
    Cold {
        name: "run-failed",
        state: &[
            ("runs", "in_progress \ncompleted failure"),
            ("build-step", "success"),
        ],
        env: &[
            PUBLICATIONS,
            ("SUZATARY_DEPLOY_CACHE_APPEAR", "1"),
            ("SUZATARY_DEPLOY_CACHE_TIMEOUT", "2"),
        ],
        says: &[
            "ended failure (https://github.test/runs/7) without filling the binary cache. \
             Re-run it (gh run rerun 7 --repo owner/core --failed)",
        ],
    },
    Cold {
        name: "build-step-failed",
        state: &[("runs", "completed failure"), ("build-step", "failure")],
        env: &[
            PUBLICATIONS,
            ("SUZATARY_DEPLOY_CACHE_APPEAR", "1"),
            ("SUZATARY_DEPLOY_CACHE_TIMEOUT", "2"),
        ],
        says: &["failed in its build step (https://github.test/runs/7)"],
    },
    Cold {
        name: "run-never-appears",
        state: &[],
        env: &[
            PUBLICATIONS,
            ("SUZATARY_DEPLOY_CACHE_APPEAR", "1"),
            ("SUZATARY_DEPLOY_CACHE_TIMEOUT", "2"),
        ],
        says: &[
            "appeared within 1s. Start one (gh workflow run publication.yml --repo owner/core \
             --ref master -f commit=",
        ],
    },
    Cold {
        name: "run-outlasts-the-bound",
        state: &[("runs", "in_progress ")],
        env: &[
            PUBLICATIONS,
            ("SUZATARY_DEPLOY_CACHE_APPEAR", "1"),
            ("SUZATARY_DEPLOY_CACHE_TIMEOUT", "2"),
        ],
        says: &["was still in_progress after 2s (https://github.test/runs/7). Deploy again"],
    },
    Cold {
        name: "daemon-memory-outlasts-the-bound",
        state: &[("runs", "completed success"), ("remembered", "9")],
        env: &[PUBLICATIONS, ("SUZATARY_DEPLOY_FETCH_BOUND", "100")],
        says: &[
            "still lacked a build of",
            "after 100s of fetching every 20s",
            "narinfo-cache-negative-ttl is 60 seconds",
        ],
    },
    Cold {
        name: "github-cannot-be-asked",
        state: &[("gh-down", "")],
        env: &[PUBLICATIONS, ("SUZATARY_DEPLOY_CACHE_POLL", "0")],
        says: &[
            "could not ask GitHub for the publication run",
            "error connecting to api.github.com",
        ],
    },
    Cold {
        name: "input-not-on-github",
        state: &[],
        env: &[],
        says: &["is not on GitHub"],
    },
];

/// A publication run that fails, fails to build, never comes or outlasts the bound, a daemon's
/// memory that outlasts the fetch bound, a GitHub that cannot be asked and an input that is not on
/// GitHub move nothing and are named, with what to do: the deploy never builds the app in its
/// place.
#[test]
fn deploy_refuses_a_cold_cache_no_publication_run_filled() {
    for row in COLD {
        let (deployed, out) = awaiting(row.name, row.state, row.env);
        refused(row.name, &deployed, &out, row.says);
        let log = deployed.log();
        assert!(!log.contains("live half at"), "{}:\n{log}", row.name);
        assert_eq!(
            log.contains("gh "),
            row.env.contains(&PUBLICATIONS),
            "{}:\n{log}",
            row.name
        );
    }
}

/// A remote's master with a first-parent chain `zero`, `first`, `merged` (the merge of a series
/// holding `side`), a branch `elsewhere` holding `unfetched`, and a mirror nothing fetched yet.
struct Followed {
    _scratch: Scratch,
    mirror: PathBuf,
    remote: String,
    zero: String,
    first: String,
    side: String,
    merged: String,
    unfetched: String,
}

impl Followed {
    fn new(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let s: &Path = &scratch;
        run_git(s, &["init", "-q", "-b", "master", "app"]);
        let app = s.join("app");
        let commit = |file: &str| {
            write(&app, file, file);
            run_git(&app, &["add", "-A"]);
            run_git(&app, &["commit", "-q", "-m", file]);
            run_git(&app, &["rev-parse", "HEAD"])
        };
        let zero = commit("zero");
        let first = commit("first");
        run_git(&app, &["checkout", "-q", "-b", "pr"]);
        let side = commit("side");
        run_git(&app, &["checkout", "-q", "master"]);
        run_git(&app, &["merge", "-q", "--no-ff", "-m", "merge", "pr"]);
        let merged = run_git(&app, &["rev-parse", "HEAD"]);
        run_git(&app, &["checkout", "-q", "-b", "elsewhere"]);
        let unfetched = commit("unfetched");
        run_git(&app, &["checkout", "-q", "master"]);
        Self {
            mirror: s.join("user.git").join("suzatary-followed.git"),
            remote: format!("file://{}", app.display()),
            _scratch: scratch,
            zero,
            first,
            side,
            merged,
            unfetched,
        }
    }

    /// `scripts/followed.sh <verb> <mirror> <args>…`.
    fn run(&self, verb: &str, args: &[&str]) -> Output {
        isolated(Command::new(repo().join("scripts").join("followed.sh")))
            .arg(verb)
            .arg(&self.mirror)
            .args(args)
            .output()
            .expect("runs")
    }

    fn fetch(&self, branch: &str) {
        let fetched = self.run("fetch", &[&self.remote, branch]);
        assert!(fetched.status.success(), "{}", text(&fetched.stderr));
    }
}

/// The one check the deploy and the roots run make (`scripts/followed.sh check`): a revision of
/// the followed branch's first-parent chain, as this box last fetched it, from the remote it
/// follows; never a merged series' commit, another remote's, a revision expression for a
/// branch, or anything before a fetch.
#[test]
fn followed_takes_only_the_first_parent_chain_of_the_remote_it_follows() {
    let f = Followed::new("followed");
    let check = |remote: &str, branch: &str, rev: &str| f.run("check", &[remote, branch, rev]);
    let before = check(&f.remote, "master", &f.first);
    assert_eq!(before.status.code(), Some(1), "nothing fetched yet");
    assert!(text(&before.stderr).contains("follows no remote yet"));

    f.fetch("master");
    for rev in [&f.first, &f.merged] {
        assert!(check(&f.remote, "master", rev).status.success(), "{rev}");
    }
    for (why, remote, branch, rev) in [
        (
            "a merged series' commit",
            f.remote.as_str(),
            "master",
            &f.side,
        ),
        (
            "a branch never fetched",
            f.remote.as_str(),
            "elsewhere",
            &f.unfetched,
        ),
        ("another remote", "file:///elsewhere", "master", &f.first),
        (
            "a revision expression for a branch",
            f.remote.as_str(),
            "master^2",
            &f.side,
        ),
    ] {
        assert_eq!(check(remote, branch, rev).status.code(), Some(1), "{why}");
    }
}

/// What the roots run builds (`scripts/followed.sh admit`): a revision a deploy pinned from the
/// branch this box now follows, or the pin before (a revert's); never an older commit no deploy
/// chose, nor a branch an earlier `--ref` deploy left behind, and nothing a lock names becomes
/// the way back.
#[test]
fn the_roots_run_builds_only_what_a_deploy_pinned() {
    let f = Followed::new("pinned");
    f.fetch("master");
    let admits =
        |branch: &str, rev: &str| f.run("admit", &[&f.remote, branch, rev]).status.success();
    let pin = |rev: &str, branch: &str| {
        let out = f.run("pin", &[rev, branch]);
        assert!(out.status.success(), "{}", text(&out.stderr));
    };
    let unpinned = f.run("admit", &[&f.remote, "master", &f.merged]);
    assert_eq!(unpinned.status.code(), Some(1), "nothing pinned yet");
    assert!(text(&unpinned.stderr).contains("no deploy has pinned"));

    pin(&f.first, "master");
    pin(&f.merged, "master");
    assert!(admits("master", &f.merged), "what the deploy pinned");
    assert!(admits("master", &f.first), "the pin before, its revert's");
    assert!(
        !admits("master", &f.zero),
        "an older commit no deploy chose"
    );
    assert!(
        !admits("master^2", &f.side),
        "a revision expression for a branch"
    );
    assert!(!admits("master", &f.side), "a merged series' commit");
    pin(&f.merged, "master");
    assert!(admits("master", &f.first), "a redeploy keeps its way back");

    f.fetch("elsewhere");
    pin(&f.unfetched, "elsewhere");
    assert!(admits("elsewhere", &f.unfetched), "a --ref deploy's pin");
    assert!(admits("master", &f.merged), "and its way back");
    pin(&f.merged, "master");
    pin(&f.first, "master");
    assert!(admits("master", &f.merged), "back on master");
    assert!(
        !admits("elsewhere", &f.unfetched),
        "a branch an earlier --ref deploy left behind"
    );
    assert!(
        !admits("master", &f.zero),
        "nothing a lock names becomes the way back"
    );
}

#[test]
fn deploy_refuses_while_another_runs() {
    let deployed = Box_::new("concurrent");
    let held = deployed.user().join(".git").join("suzatary-deploy.lock");
    let taken = deployed.scratch.join("taken");
    // An open file is not yet a taken lock: the holder says when it holds it.
    let mut holder = Command::new("bash")
        .args([
            "-c",
            r#"exec 9>"$1" && flock 9 && : >"$2" && exec sleep infinity"#,
            "holder",
        ])
        .args([&held, &taken])
        .spawn()
        .expect("a holder of the deploy lock");
    while !taken.exists() {
        let ended = holder.try_wait().expect("the holder's state");
        assert!(
            ended.is_none(),
            "the holder ended without the lock: {ended:?}"
        );
        std::thread::yield_now();
    }
    let out = deployed.deploy(&[&deployed.new], &[]);
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("another deploy is running"),
        "{}",
        text(&out.stderr)
    );
}

/// The stub commands the deploy runs, in `bin`.
fn stubs(bin: &Path) {
    for (stub, body) in [
        ("systemctl", SYSTEMCTL),
        ("nix", NIX),
        (
            "nix-store",
            "#!/bin/sh\necho \"nix-store $*\" >>\"$DEPLOY_STATE/log\"\nln -sfn \"$5\" \"$2\"\n",
        ),
        ("curl", "#!/bin/sh\nprintf 200\n"),
        ("sleep", "#!/bin/sh\nexit 0\n"),
        ("git", GIT),
        ("gh", GH),
    ] {
        let _ = suzatary_testkit::fake_program(bin, stub, body);
    }
}

/// A bare `core` whose master publishes `sources`, in order, each commit of it the source's
/// tree on the one before and naming the source in a `Source:` trailer, as
/// core's commits before it became the source do; the objects are made in `app`, the sources' repository.
fn publish(app: &Path, core: &Path, sources: &[&String]) {
    let at = core.display().to_string();
    run_git(app, &["init", "-q", "--bare", "-b", "master", &at]);
    let mut tip = String::new();
    for source in sources {
        let tree = format!("{source}^{{tree}}");
        let trailer = format!("Source: {source}");
        let mut args = vec!["commit-tree", tree.as_str()];
        if !tip.is_empty() {
            args.extend(["-p", tip.as_str()]);
        }
        args.extend(["-m", "Publish", "-m", trailer.as_str()]);
        tip = run_git(app, &args);
    }
    let pushed = format!("{tip}:refs/heads/master");
    run_git(app, &["push", "-q", &at, &pushed]);
}

/// The commit of `core`'s master that publishes the source `rev`.
fn publication_of(core: &Path, rev: &str) -> String {
    run_git(
        core,
        &[
            "log",
            "--format=%H %(trailers:key=Source,valueonly,separator=%x2C)",
            "master",
        ],
    )
    .lines()
    .find_map(|line| line.strip_suffix(&format!(" {rev}")).map(str::to_owned))
    .unwrap_or_else(|| panic!("{rev} is published"))
}

/// The store's trees and their outputs: the `pre` ones before the lock interface, the rest
/// after it, each binary the stub [`SUZATARY`].
fn fill_store(store: &Path, pre: &[String], revs: &[String]) {
    for rev in pre.iter().chain(revs) {
        for suffix in ["", "-bin", "-dist", "-plugins", "-train", "-shell"] {
            std::fs::create_dir_all(store.join(format!("app-{rev}{suffix}")))
                .expect("a store path");
        }
        let _ = suzatary_testkit::fake_program(
            &store.join(format!("app-{rev}-bin/bin")),
            "suzatary",
            SUZATARY,
        );
    }
    for rev in revs {
        write(store, &format!("app-{rev}/nix/app-input.nix"), "{ }\n");
    }
}

/// The `git` on this test's own PATH, which the stub [`GIT`] runs.
fn real_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .expect("git on PATH")
}

/// The subject of the last commit of the repository at `dir`.
fn subject(dir: &Path) -> String {
    run_git(dir, &["log", "-1", "--format=%s"])
}

/// A bundle of the plugins repository is rooted for its admission apart from the builds the roots
/// run also makes, so the deploy reaches "is live" and leaves no admission link behind.
#[test]
fn deploy_with_a_fetched_plugin_bundle_is_live() {
    let deployed = Box_::new("plugin-fetched");
    deployed.set("next-result", "success");
    deployed.set("plugin-fetched", "");
    let out = deployed.deploy(&[&deployed.new], &[]);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("is live"), "{stderr}");
    let log = deployed.log();
    assert!(log.contains("/roots/admit-plugin-ics"), "{log}");
    assert!(log.contains("ics built from /\n"), "{log}");
    assert!(!log.contains("/roots/deploy-plugin-"), "{log}");
    let roots = deployed.scratch.join("roots");
    assert!(!roots.join("admit-plugin-ics").exists());
}

/// A `deploy-plugin-` link a failed deploy left is not this deploy's build: the deploy is still live.
#[test]
fn deploy_after_a_failed_one_ignores_its_links() {
    let deployed = Box_::new("stale-links");
    deployed.set("next-result", "success");
    let roots = deployed.scratch.join("roots");
    std::os::unix::fs::symlink(deployed.store(&deployed.old), roots.join("deploy-plugin-x"))
        .expect("a stale link");
    let out = deployed.deploy(&[&deployed.new], &[]);
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("is live"), "{stderr}");
    assert!(!roots.join("deploy-plugin-x").exists());
}
