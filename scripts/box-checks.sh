#!/usr/bin/env bash
# `box-checks.sh user|root|uninstall USER_REPO`: `nix run .#box` checked against the real systemd of
# the machine this runs on, which it changes. It runs from the checkout, as a user with
# XDG_RUNTIME_DIR, a running user manager and passwordless sudo: `user` installs the units, `root`
# the parts under /etc, `uninstall` removes both. The machine has no tailnet and no user data, so a
# job of a unit may fail: the checks read links, enablement and generations, and no job's success
# but the certificate's, whose `tailscale` is a stub.
set -euo pipefail

part=$1 user_repo=$2
units=$HOME/.config/systemd/user
conf=$HOME/.config/suzatary/box.nix
profile=$HOME/.local/state/suzatary/box/profile
work=$(mktemp -d)

box() { nix run .#box -- "$@"; }

# Fails when the two texts differ, and says how.
same() { diff <(echo "$1") <(echo "$2"); }

user_units() {
  # Over a unit file someone else made.
  mkdir -p "$units" "$user_repo"
  printf '[Service]\nExecStart=/bin/true\n' >"$units/suzatary-mine.service"
  box install "$user_repo"

  # The enabled units are the ones with an [Install] section.
  asked=$(cd "$profile" && grep -l '^\[Install\]' -- * | sort)
  enabled=$(systemctl --user list-unit-files --state=enabled --no-legend --plain 'suzatary*' 'proton*' |
    awk '{ print $1 }' | sort)
  same "$asked" "$enabled"
  systemctl --user list-timers --no-pager 'suzatary*'
  same "$(grep '\.timer$' <<<"$asked")" \
    "$(systemctl --user list-timers --no-legend --plain 'suzatary*' | grep -o 'suzatary[a-z-]*\.timer' | sort)"

  # A setting adds a unit, and a second install changes nothing.
  sed -i 's/^}/  protonBridge.enable = true;\n}/' "$conf"
  box install
  # The bridge and the timers stay up without data, so a restart would move their start time.
  state() {
    systemctl --user show -p Id -p ActiveEnterTimestampMonotonic \
      proton-bridge.service suzatary-roots.path 'suzatary-*.timer'
    find "$units" -type l -printf '%p %T@ %l\n' | sort
    find "${profile%/*}" -name 'profile-*-link' -printf '%p %T@ %l\n' | sort
  }
  sleep 5
  state >"$work/before"
  box install
  sleep 5
  diff "$work/before" <(state)

  # Removing the setting removes the unit, a rollback brings it back, and the next install
  # returns to the settings.
  sed -i '/protonBridge/d' "$conf"
  box install
  test -z "$(find "$units" -name 'proton-bridge.service')"
  test "$(systemctl --user is-active proton-bridge.service || true)" != active
  box rollback
  systemctl --user is-enabled proton-bridge.service
  test -L "$units/proton-bridge.service"
  box install
  test ! -e "$units/proton-bridge.service"
}

root_parts() {
  sudo tee /usr/bin/tailscale >/dev/null <<'STUB'
#!/bin/sh
# `cert --cert-file CERT --key-file KEY DOMAIN` writes both; every other verb says nothing, as a
# machine with no tailnet address does.
[ "$1" = cert ] || exit 0
echo "cert of $6" >"$3"
umask 077
echo key >"$5"
STUB
  sudo chmod 755 /usr/bin/tailscale
  sed -i 's/^}/  web.tlsDomain = "box.example.test";\n}/' "$conf"

  # A foreign file in /etc is refused before anything moves.
  echo '# someone else made this' | sudo tee /etc/sysctl.d/50-suzatary.conf
  if box install --system; then exit 1; fi
  test ! -L /etc/sysctl.d/50-suzatary.conf
  test ! -e /etc/systemd/system/suzatary-tls.service
  test ! -e /nix/var/nix/profiles/suzatary-box
  sudo rm /etc/sysctl.d/50-suzatary.conf

  # The root parts, and the certificate with its owners and modes.
  printf '[Service]\nExecStart=/bin/true\n' | sudo tee /etc/systemd/system/suzatary-mine.service
  box install --system
  said=$(sudo systemd-analyze verify --man=no /etc/systemd/system/suzatary-tls.{service,timer} 2>&1) ||
    { echo "$said"; exit 1; }
  echo "$said"
  test -z "$(grep suzatary <<<"$said")"
  tls=/var/lib/suzatary/tls
  same "$(printf '%s\n' "$USER 700 $tls" "$USER 644 $tls/cert.pem" "$USER 600 $tls/key.pem")" \
    "$(stat -c '%U %a %n' $tls $tls/cert.pem $tls/key.pem)"
  same "$(printf '%s\n' 'cert of box.example.test' key)" "$(cat $tls/cert.pem $tls/key.pem)"
  systemctl list-timers --no-legend --plain suzatary-tls.timer | grep suzatary-tls.timer

  # A second install of the root parts changes nothing.
  state() {
    stat -c '%n %i %y' /var/lib/suzatary/tls/*.pem
    systemctl show -p Id -p ActiveEnterTimestampMonotonic suzatary-tls.timer
    sudo find /etc/systemd/system /etc/sysctl.d -type l -printf '%p %T@ %l\n' | sort
    find /nix/var/nix/profiles/suzatary-box -name 'profile-*-link' -printf '%p %T@ %l\n' | sort
  }
  state >"$work/before"
  box install --system
  diff "$work/before" <(state)
}

uninstall() {
  box uninstall
  left=$(find "$units" \( -name 'suzatary*' -o -name 'proton*' \) -printf '%f\n')
  test "$left" = suzatary-mine.service
  test ! -e "$HOME/.local/state/suzatary/box"
  # The units' garbage collection roots would keep the app in the store.
  test ! -e "$HOME/.local/state/suzatary/roots"
  test -z "$(systemctl --user list-units --all --no-legend --plain 'suzatary-*' 'proton*' |
    grep -v suzatary-mine)"

  box uninstall --system
  test -z "$(sudo find /etc -lname '/nix/var/nix/profiles/suzatary-box/*')"
  left=$(sudo find /etc -name '*suzatary*' -printf '%f\n')
  test "$left" = suzatary-mine.service
  test ! -e /nix/var/nix/profiles/suzatary-box
}

case $part in
  user) user_units ;;
  root) root_parts ;;
  uninstall) uninstall ;;
  *) echo "box-checks: usage: box-checks.sh user|root|uninstall USER_REPO" >&2; exit 64 ;;
esac
echo "box-checks: $part passed"
