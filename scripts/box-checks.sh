#!/usr/bin/env bash
# `box-checks.sh user|root|uninstall|serves USER_REPO`: `nix run .#box` checked against the real
# systemd of the machine this runs on, which it changes. It runs from the checkout, as a user with
# XDG_RUNTIME_DIR, a running user manager and passwordless sudo.
#
# `user` installs the units, `root` the parts under /etc, `uninstall` removes both. The machine has
# no tailnet and no user data, so a job of a unit may fail: these check links, enablement and
# generations, and no job's success but the certificate's, whose `tailscale` is a stub.
#
# `serves` is what "a new box works" means. On a machine with Nix for all users, git, gpg and pass,
# it follows AGENT.md's install up to the sign-ins for an invented person at USER_REPO, which must
# not exist, with this checkout's `box` and a lock on the newest published commit, and then: the
# server answers at the box's tailnet name, is still up minutes later and after a restart, and no
# path of the application was built on this machine. `tailscale` and `tailscaled` are stubs, and
# the tailnet address is on an interface nothing outside can reach. It prints the commit it
# installed, the time to the first answer and the bytes received. Where no cache holds any recent
# commit of master it gives no verdict, and says so.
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
    # The timers by name, sorted: `show` with a pattern lists them in no fixed order.
    local timers
    timers=$(systemctl --user list-units --plain --no-legend 'suzatary-*.timer' | awk '{ print $1 }' | sort)
    # shellcheck disable=SC2086 # one argument for each timer
    systemctl --user show -p Id -p ActiveEnterTimestampMonotonic \
      proton-bridge.service suzatary-roots.path $timers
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

# /usr/bin/tailscale, which the units call. `ip -4` prints ADDRESS, or nothing as a machine with
# no tailnet address does; `cert --cert-file CERT --key-file KEY DOMAIN` runs CERT_COMMANDS.
tailscale_stub() {
  sudo tee /usr/bin/tailscale >/dev/null <<STUB
#!/bin/sh
case "\$1 \$2" in
  'ip -4') echo '$1' ;;
  'cert --cert-file') $2 ;;
esac
STUB
  sudo chmod 755 /usr/bin/tailscale
}

root_parts() {
  tailscale_stub '' 'echo "cert of $6" >"$3"; umask 077; echo key >"$5"'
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

# A tailnet of one machine: its address on a dummy interface, the certificate a self-signed one,
# and a tailscaled that knows that address as this box itself.
tailnet_stubs() {
  sudo ip link add suzatary0 type dummy
  sudo ip addr add "$address/32" dev suzatary0
  sudo ip link set suzatary0 up
  # By its path: the certificate unit's own PATH has no openssl.
  tailscale_stub "$address" 'umask 077; /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=$6" -addext "subjectAltName=DNS:$6" -keyout "$5" -out "$3"; chmod 644 "$3"'
  cat >"$work/tailscaled" <<HANDLER
#!/usr/bin/env bash
read -r _ path _
while IFS= read -r line && [ "\$line" != \$'\r' ]; do :; done
case \$path in
  */whois*) body='{"UserProfile":{"LoginName":"$login"},"Node":{"Name":"$domain.","StableID":"box"}}' ;;
  *) body='{"BackendState":"Running","Self":{"ID":"box"}}' ;;
esac
printf 'HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n%s' "\$body"
HANDLER
  chmod 755 "$work" "$work/tailscaled"
  socat=$(nix build --inputs-from . --no-link --print-out-paths nixpkgs#socat)/bin/socat
  sudo mkdir -p /run/tailscale
  sudo systemd-run --unit=box-checks-tailscaled \
    "$socat" UNIX-LISTEN:/run/tailscale/tailscaled.sock,fork,mode=666 "EXEC:$work/tailscaled"
}

# The newest commit of master whose application a cache holds: a newer one is not published yet.
held_commit() {
  local rev status
  git fetch -q --depth 30 origin master || return
  for rev in $(git rev-list --first-parent FETCH_HEAD); do
    status=0
    bash scripts/app-builds.sh --held "git+$upstream?ref=master&rev=$rev" || status=$?
    case $status in
      0) echo "$rev"; return ;;
      75) echo "box-checks: no cache holds $rev yet" >&2 ;;
      *) return "$status" ;;
    esac
  done
  return 75
}

# AGENT.md's sections 4.1 to 4.7, for Ada.
begin_user_repository() {
  local core=$PWD fingerprint
  gpg --batch --passphrase '' --quick-gen-key "Ada's box <box@example.invalid>" default default never
  fingerprint=$(gpg --list-secret-keys --with-colons | awk -F: '/^fpr/ {print $10; exit}')
  pass init "$fingerprint"
  mkdir "$user_repo"
  cd "$user_repo"
  nix flake init -t "git+$upstream?ref=master&rev=$rev#user"
  chmod +x suzatary
  sed -i "s|https://example.invalid/suzatary-core|$upstream|" flake.nix
  git init -q -b master
  git add -A
  nix flake lock --override-input suzatary "git+$upstream?ref=master&rev=$rev"
  ./suzatary tool secretspec config global init --provider pass --profile default
  ./suzatary init --name Ada --zone Europe/London --box "$domain" \
    --login "$login" --email "$login" --mail-provider proton
  ./suzatary device init
  uname -n >FETCHER
  mkdir -p local
  echo Ada >local/personal-terms.txt
  git config user.name Ada
  git config user.email box@example.invalid
  git add -A
  git commit -q -m Begin
  same "" "$(git status --short)"
  ./suzatary verify
  cd "$core"
}

answer() {
  curl -fsS --max-time 10 --resolve "$domain:443:$address" \
    --cacert /var/lib/suzatary/tls/cert.pem "https://$domain/api/about"
}

# Waits up to half an hour: the first start of the web unit still builds the operator's shell.
await_answer() {
  local deadline=$((SECONDS + 1800))
  until answer; do
    ((SECONDS < deadline)) || return 1
    sleep 5
  done
  echo
}

received() { cat "/sys/class/net/$interface/statistics/rx_bytes"; }

serves() {
  address=100.64.0.1 domain=box.example.test login=her@example.invalid
  upstream=$(git remote get-url origin)
  # A prompt the guide did not tell a person about ends the check instead of waiting.
  exec </dev/null
  # `systemctl start` waits for the roots run, so the units' journal is printed as it is written.
  sudo journalctl -f -n 0 -u suzatary-tls --user-unit suzatary-roots --user-unit suzatary-web &
  trap "kill $!" EXIT

  # The guide's own lines that let Nix download the application.
  lines=$(sed -n "s/^ *\$ echo '\(extra-[a-z-]* = [^']*\)' | sudo tee -a .*/\1/p" AGENT.md)
  same 2 "$(grep -c . <<<"$lines")"
  sudo tee -a /etc/nix/nix.conf <<<"$lines"
  sudo systemctl try-restart nix-daemon.service
  tailnet_stubs
  local status=0
  rev=$(held_commit) || status=$?
  if ((status == 75)); then
    echo "box-checks: no verdict: no cache holds any of the last 30 commits of master"
    return 0
  fi
  ((status == 0)) || return "$status"
  echo "box-checks: installing $rev of $upstream"

  interface=$(ip -o route show default | awk '{ print $5; exit }')
  local bytes=$(received) start=$SECONDS
  begin_user_repository
  box install "$user_repo"
  sed -i "s/^}/  web.tlsDomain = \"$domain\";\n}/" "$conf"
  sudo loginctl enable-linger "$USER"
  box install --system
  bash scripts/followed.sh first "$user_repo" "$upstream" master
  systemctl --user start suzatary-roots
  await_answer
  echo "box-checks: first answer $((SECONDS - start)) s after an empty machine with Nix and the tools," \
    "$((($(received) - bytes) / 1048576)) MiB received"

  local roots=$HOME/.local/state/suzatary/roots sigs
  sigs=$(nix path-info -r --sigs "$roots"/lock-{bin,train,dist,plugins} "$roots/app")
  if grep -w ultimate <<<"$sigs"; then
    echo "box-checks: the paths above were built on this machine" >&2
    return 1
  fi

  since() { systemctl --user show -p ActiveEnterTimestampMonotonic suzatary-web; }
  local up=$(since)
  sleep 300
  same "$up" "$(since)"
  answer
  systemctl --user restart suzatary-web
  await_answer
  systemctl --user is-active suzatary-web
}

case $part in
  user) user_units ;;
  root) root_parts ;;
  uninstall) uninstall ;;
  serves) serves ;;
  *) echo "box-checks: usage: box-checks.sh user|root|uninstall|serves USER_REPO" >&2; exit 64 ;;
esac
echo "box-checks: $part passed"
