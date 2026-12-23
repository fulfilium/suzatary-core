#!/usr/bin/env bash
# The flake app `box`: `install [USER_REPO]`, `rollback` and `uninstall` of the user units on a
# Linux that is not NixOS. A Nix profile holds the generations of the unit directory, and `apply`
# makes the user manager follow one of them. The app passes its own source and system first.
set -euo pipefail
shopt -s nullglob

app=$1 system=$2
shift 2

die() {
  echo "box: $*" >&2
  exit 1
}

conf=${XDG_CONFIG_HOME:-$HOME/.config}/suzatary/box.nix
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
state=${XDG_STATE_HOME:-$HOME/.local/state}/suzatary/box
profile=$state/profile

nix() { command nix --extra-experimental-features 'nix-command flakes' "$@"; }

# A link of ours points at the profile under its own name, so no list records what is ours.
ours() { [ "$(readlink "$units/$1")" = "$profile/$1" ]; }

# Refuses, before anything moves, a unit of the directory's name that someone else made.
free() {
  local unit name
  for unit in "$1"/*; do
    name=${unit##*/}
    if [ -e "$units/$name" ] || [ -L "$units/$name" ]; then
      ours "$name" || die "$units/$name is not a link this command made; move it away and run this again."
    fi
  done
}

apply() {
  local new=$1 link unit name
  local stale=() stop=() links=() enable=() restart=()
  for link in "$units"/*; do
    name=${link##*/}
    if ours "$name" && [ ! -e "$new/$name" ]; then
      stale+=("$name")
      # A target has no process, and suzatary-app.target refuses a manual stop.
      [[ $name == *.target ]] || stop+=("$name")
    fi
  done
  for unit in "$new"/*; do
    name=${unit##*/}
    links+=("$profile/$name")
    if grep -q '^\[Install\]' "$unit"; then enable+=("$name"); fi
    # `applied` moves only at the end, so a run that stopped half way is finished by the next.
    if [ -e "$state/applied/$name" ] && ! cmp -s "$state/applied/$name" "$unit"; then
      # What its old [Install] asked for; `enable` below writes what the new one asks.
      rm -f "$units"/*.wants/"$name"
      # A oneshot reads its new text at its next run; restarting it would cut a run short.
      case $name in
        *.timer | *.path) restart+=("$name") ;;
        *.service) grep -qx 'Type=oneshot' "$unit" || restart+=("$name") ;;
      esac
    fi
  done

  # 5 is "not loaded": the manager has nothing of that unit to stop.
  [ ${#stop[@]} = 0 ] || systemctl --user stop "${stop[@]}" || [ $? = 5 ]
  for name in "${stale[@]}"; do
    rm -f "$units/$name" "$units"/*.wants/"$name"
  done
  [ ${#links[@]} = 0 ] || systemctl --user link "${links[@]}"
  systemctl --user daemon-reload
  if [ ${#enable[@]} != 0 ]; then
    systemctl --user enable "${enable[@]}"
    # Not waited for: a new box has no data yet, and a unit may fail for that alone.
    systemctl --user start --no-block "${enable[@]}"
  fi
  [ ${#restart[@]} = 0 ] || systemctl --user try-restart --no-block "${restart[@]}"
  # A removed unit that had failed stays listed until it is reset.
  [ ${#stale[@]} = 0 ] || systemctl --user reset-failed "${stale[@]}" 2>/dev/null || true
  ln -sfn "$new" "$state/applied"
}

# `lib.<system>.$1` of the settings in $BOX_SETTINGS. The settings are imported from where they are,
# so neither they nor the user repository they name is copied into the store.
of() { echo "(builtins.getFlake \"path:$app\").lib.$system.$1 (import (builtins.getEnv \"BOX_SETTINGS\"))"; }

nix_string() { nix-instantiate --eval --argstr s "$1" -E '{ s }: s'; }

[ -n "${XDG_RUNTIME_DIR:-}" ] ||
  die "XDG_RUNTIME_DIR is unset, so systemctl cannot reach your user manager; log in as this user, or export XDG_RUNTIME_DIR=/run/user/$(id -u)."

case "${1:-} $#" in
  "install 1" | "install 2")
    # A unit linked in the home directory would shadow the one the NixOS module declares.
    [ ! -e /etc/NIXOS ] || die "this is NixOS, where the app's module declares the units."
    if [ -e "$conf" ]; then
      [ $# = 1 ] || die "$conf already holds the settings; edit it, and run install with no argument."
      export BOX_SETTINGS=$conf
    else
      [ $# = 2 ] || die "the first install needs the user repository: install /absolute/path/to/it"
      mkdir -p "${conf%/*}"
      export BOX_SETTINGS=$conf.new
      trap 'rm -f "$conf.new"' EXIT
      printf '{\n  userRepo = %s;\n  user = %s;\n  rootsDir = %s;\n}\n' \
        "$(nix_string "$2")" "$(nix_string "$(id -un)")" \
        "$(nix_string "$HOME/.local/state/suzatary/roots")" >"$BOX_SETTINGS"
    fi
    new=$(nix build --impure --no-link --print-out-paths --expr "$(of units)")
    root_lines=$(nix eval --impure --raw --expr "$(of rootLines)")
    free "$new"
    [ "$BOX_SETTINGS" = "$conf" ] || mv "$BOX_SETTINGS" "$conf"
    mkdir -p "$state"
    nix-env --profile "$profile" --set "$new"
    apply "$new"
    printf 'box: installed. What only root may do:\n%s\n' "$root_lines"
    echo 'box: then build the app: systemctl --user start suzatary-roots'
    ;;
  "rollback 1")
    previous=$(nix-env --profile "$profile" --list-generations |
      awk '/\(current\)/ { print before; exit } { before = $1 }')
    [ -n "$previous" ] || die "there is no generation before this one."
    free "$profile-$previous-link"
    nix-env --profile "$profile" --switch-generation "$previous"
    apply "$(readlink -f "$profile")"
    echo "box: rolled back. $conf is unchanged, so the next install returns to it."
    ;;
  "uninstall 1")
    mkdir -p "$state"
    empty=$(mktemp -d)
    apply "$empty"
    rm -f "$profile" "$profile"-*-link "$state/applied"
    rmdir "$empty" "$state"
    echo "box: uninstalled. $conf is kept."
    ;;
  *) die "usage: install [USER_REPO] | rollback | uninstall" ;;
esac
