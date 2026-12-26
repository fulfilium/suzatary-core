#!/usr/bin/env bash
# The flake app `box`: `install [--system] [USER_REPO]`, `rollback [--system]` and
# `uninstall [--system]` on a Linux that is not NixOS. A Nix profile holds the generations of a
# directory of files, and `apply` makes a systemd manager follow one of them: the user's units, or
# with `--system` what only root may set, under /etc. The app passes its own source and system first.
set -euo pipefail
shopt -s nullglob
# The person reads back what root makes under `sudo`, whatever their own mask.
umask 022

app=$1 system=$2
shift 2

die() {
  echo "box: $*" >&2
  exit 1
}

# The box's settings are here and not in the user repository's flake, because evaluating that flake
# would copy the owner's data into the Nix store.
conf=${XDG_CONFIG_HOME:-$HOME/.config}/suzatary/box.nix
root_state=/nix/var/nix/profiles/suzatary-box

usage() { die "usage: install [--system] [USER_REPO] | rollback [--system] | uninstall [--system]"; }

[ $# != 0 ] || usage
verb=$1
shift

# A destination: the flake's `lib` output, the directory its files go in and the unit directory
# inside it, the profile's place, who may write there, the manager, and a unit to run when its
# text is new.
if [ "${1:-}" = --system ]; then
  shift
  # Root runs what /etc names, so only root may be able to write it.
  [ "$(stat -c %u /nix/store)" = 0 ] ||
    die "/nix/store is not root's (a single-user Nix), so your account could change what root runs; install Nix for all users."
  output=etc dir=/etc unitdir=systemd/system/ subdirs=(systemd/system sysctl.d)
  state=$root_state as=(sudo) ctl=(sudo systemctl)
  # Root runs root's own Nix: the installer's profile, or the distribution's package.
  root_nix=/nix/var/nix/profiles/default/bin/nix
  [ -x "$root_nix" ] || root_nix=/usr/bin/nix
  now=suzatary-tls.service
else
  output=units dir=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user unitdir='' subdirs=('')
  state=${XDG_STATE_HOME:-$HOME/.local/state}/suzatary/box as=() ctl=(systemctl --user)
  root_nix=nix now=''
  [ -n "${XDG_RUNTIME_DIR:-}" ] ||
    die "XDG_RUNTIME_DIR is unset, so systemctl cannot reach your user manager; log in as this user, or export XDG_RUNTIME_DIR=/run/user/$(id -u)."
fi
profile=$state/profile

# `nix` alone: some distributions package `nix-env` and `nix-instantiate` apart from it.
features=(--extra-experimental-features 'nix-command flakes')
nix() { command nix "${features[@]}" "$@"; }
# `nix` on the destination's profile, run by who may write there.
on_profile() { "${as[@]}" "$root_nix" "${features[@]}" "$@" --profile "$profile"; }

# The files of a generation, as paths inside it.
files() { find "$1/" -type f -printf '%P\n'; }

# A link of ours points at the profile under its own path, so no list records what is ours.
ours() { [ "$(readlink "$dir/$1")" = "$profile/$1" ]; }

# Refuses, before anything moves, a file of the generation's path that someone else made.
free() {
  local path
  while read -r path; do
    if [ -e "$dir/$path" ] || [ -L "$dir/$path" ]; then
      ours "$path" || die "$dir/$path is not a link this command made; move it away and run this again."
    fi
  done < <(files "$1")
}

# A unit is a file directly in the unit directory; a drop-in or a setting is not one.
unit_of() {
  local name=${1#"$unitdir"}
  [[ $1 == "$unitdir"* && $name != */* ]] && echo "$name"
}

# SELinux gives the store no type of its own. systemd may not read a unit there, nor run a program
# there until it, its interpreter and its loader carry a type that programs have.
label() {
  [ "$output" = etc ] && [ -e /sys/fs/selinux/enforce ] || return 0
  local closure paths
  closure=$(nix path-info --recursive "$1")
  mapfile -t paths <<<"$closure"
  "${as[@]}" chcon -R -t bin_t "${paths[@]}"
  "${as[@]}" chcon -R -t etc_t "$1"
}

apply() {
  local new=$1 link sub path name changed sysctl=''
  local stale=() gone=() stop=() links=() plain=() enable=() restart=() run=()
  for sub in "${subdirs[@]}"; do
    [ -d "$dir/$sub" ] || continue
    while read -r link; do
      path=${link#"$dir/"}
      if ours "$path" && [ ! -e "$new/$path" ]; then
        stale+=("$path")
        [[ $path != sysctl.d/* ]] || sysctl=1
        if name=$(unit_of "$path"); then
          gone+=("$name")
          # A target has no process, and suzatary-app.target refuses a manual stop.
          [[ $name == *.target ]] || stop+=("$name")
        fi
      fi
    done < <(find "$dir/$sub" -maxdepth 2 -type l)
  done
  while read -r path; do
    # `applied` moves only at the end, so a run that stopped half way is finished by the next.
    changed=''
    cmp -s "$state/applied/$path" "$new/$path" || changed=1
    [[ -z $changed || $path != sysctl.d/* ]] || sysctl=1
    if ! name=$(unit_of "$path"); then
      plain+=("$path")
      continue
    fi
    links+=("$profile/$path")
    if grep -q '^\[Install\]' "$new/$path"; then enable+=("$name"); fi
    [[ -z $changed || $name != "$now" ]] || run+=("$name")
    if [ -n "$changed" ] && [ -e "$state/applied/$path" ]; then
      # What its old [Install] asked for; `enable` below writes what the new one asks.
      "${as[@]}" rm -f "$dir/$unitdir"*.wants/"$name"
      # A oneshot reads its new text at its next run; restarting it would cut a run short.
      case $name in
        *.timer | *.path) restart+=("$name") ;;
        *.service) grep -qx 'Type=oneshot' "$new/$path" || restart+=("$name") ;;
      esac
    fi
  done < <(files "$new")

  # 5 is "not loaded": the manager has nothing of that unit to stop.
  [ ${#stop[@]} = 0 ] || "${ctl[@]}" stop "${stop[@]}" || [ $? = 5 ]
  for path in "${stale[@]}"; do
    "${as[@]}" rm -f "$dir/$path"
    [[ $path != */*.d/* ]] || "${as[@]}" rmdir --ignore-fail-on-non-empty "$dir/${path%/*}"
  done
  for name in "${gone[@]}"; do
    "${as[@]}" rm -f "$dir/$unitdir"*.wants/"$name"
  done
  for path in "${plain[@]}"; do
    ! ours "$path" || continue
    "${as[@]}" mkdir -p "$dir/${path%/*}"
    "${as[@]}" ln -sfn "$profile/$path" "$dir/$path"
  done
  [ ${#links[@]} = 0 ] || "${ctl[@]}" link "${links[@]}"
  "${ctl[@]}" daemon-reload
  [ -z "$sysctl" ] || "${ctl[@]}" restart systemd-sysctl.service
  if [ ${#enable[@]} != 0 ]; then
    "${ctl[@]}" enable "${enable[@]}"
    # Not waited for: a new box has no data yet, and a unit may fail for that alone.
    "${ctl[@]}" start --no-block "${enable[@]}"
  fi
  [ ${#restart[@]} = 0 ] || "${ctl[@]}" try-restart --no-block "${restart[@]}"
  # A removed unit that had failed stays listed until it is reset.
  [ ${#gone[@]} = 0 ] || "${ctl[@]}" reset-failed "${gone[@]}" 2>/dev/null || true
  # Waited for, and before `applied` moves: a run that fails is tried again by the next install.
  [ ${#run[@]} = 0 ] || "${ctl[@]}" start "${run[@]}"
  "${as[@]}" ln -sfn "$new" "$state/applied"
}

# `lib.<system>.$1` of the settings in $BOX_SETTINGS. The settings are imported from where they are,
# so neither they nor the user repository they name is copied into the store.
of() { echo "(builtins.getFlake \"path:$app\").lib.$system.$1 (import (builtins.getEnv \"BOX_SETTINGS\"))"; }

nix_string() { BOX_VALUE=$1 nix eval --impure --expr 'builtins.getEnv "BOX_VALUE"'; }

case "$verb $#" in
  "install 0" | "install 1")
    # A unit linked in the home directory would shadow the one the NixOS module declares.
    [ ! -e /etc/NIXOS ] || die "this is NixOS, where the app's module declares the units."
    if [ -e "$conf" ]; then
      [ $# = 0 ] || die "$conf already holds the settings; edit it, and run install with no user repository."
      export BOX_SETTINGS=$conf
    else
      [ $# = 1 ] || die "the first install needs the user repository: install /absolute/path/to/it"
      mkdir -p "${conf%/*}"
      export BOX_SETTINGS=$conf.new
      trap 'rm -f "$conf.new"' EXIT
      # Assigned one by one: a failure inside an argument of `printf` would not stop the script.
      user_repo=$(nix_string "$1")
      user=$(nix_string "$(id -un)")
      roots_dir=$(nix_string "$HOME/.local/state/suzatary/roots")
      printf '{\n  userRepo = %s;\n  user = %s;\n  rootsDir = %s;\n}\n' \
        "$user_repo" "$user" "$roots_dir" >"$BOX_SETTINGS"
    fi
    new=$(nix build --impure --no-link --print-out-paths --expr "$(of "$output")")
    free "$new"
    [ "$BOX_SETTINGS" = "$conf" ] || mv "$BOX_SETTINGS" "$conf"
    "${as[@]}" mkdir -p "$state"
    on_profile build --no-link "$new"
    label "$new"
    apply "$new"
    if [ "$output" = etc ]; then
      echo "box: installed. The root parts are in /etc."
    else
      printf 'box: installed. So that the units run with nobody logged in:\n  sudo loginctl enable-linger %q\n' "$(id -un)"
      echo 'box: what only root may set (port 443, the certificate): run install --system'
      echo 'box: then pin the app your lock names (AGENT.md 4.8, scripts/followed.sh first), and:'
      echo 'box:   systemctl --user start suzatary-roots'
    fi
    ;;
  "rollback 0")
    current=$(readlink "$profile") || die "nothing is installed."
    current=${current##*profile-} current=${current%-link} previous=''
    for link in "$profile"-*-link; do
      n=${link##*profile-} n=${n%-link}
      if ((n < current && n > ${previous:-0})); then previous=$n; fi
    done
    [ -n "$previous" ] || die "there is no generation before this one."
    free "$profile-$previous-link"
    on_profile profile rollback --to "$previous"
    apply "$(readlink -f "$profile")"
    echo "box: rolled back. $conf is unchanged, so the next install returns to it."
    ;;
  "uninstall 0")
    "${as[@]}" mkdir -p "$state"
    empty=$(mktemp -d)
    # Where the installed units link their garbage collection roots; `--system` installs none.
    roots=''
    [ ! -e "$profile/suzatary-web.service" ] ||
      roots=$(sed -n 's/^Environment="SUZATARY_ROOTS=\(.*\)"$/\1/p' "$profile/suzatary-web.service")
    apply "$empty"
    if [ -d "$roots" ]; then
      find "$roots" -maxdepth 1 -type l -lname '/nix/store/*' -delete
      rmdir --ignore-fail-on-non-empty "$roots"
    fi
    "${as[@]}" rm -f "$profile" "$profile"-*-link "$state/applied"
    "${as[@]}" rmdir "$state"
    rmdir "$empty"
    echo "box: uninstalled. $conf is kept."
    [ "$output" = etc ] || [ ! -e "$root_state/profile" ] ||
      echo "box: what is in /etc stays; uninstall --system removes it."
    ;;
  *) usage ;;
esac
