#!/usr/bin/env bash
# `box-vm.sh IMAGE`: boots that cloud image in qemu, installs the box there with a stub
# `tailscale`, reboots it, and checks what came back. It needs nix and /dev/kvm. The guest reaches
# the network through qemu and joins no tailnet.
set -euo pipefail
shopt -s inherit_errexit

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

die() {
  echo "box-vm: $*" >&2
  exit 1
}

# name, checksum, address, the SELinux mode it boots in (`-`: it has none), and the packages
# AGENT.md has the owner install there: the four tools, a Nix with a daemon, and what else that
# distribution needs for it.
images='
debian sha512:95353a3ba8480eb3560ccbb6cff82738d9d0fb066cc30fff9ce8d6978468f8cb82d5b935b8f150d3f481f33dba62be6b2236e7a79111e33569762269867a2e42 https://cloud.debian.org/images/cloud/trixie/20261217-2695/debian-13-genericcloud-amd64-20261217-2695.qcow2 - git,jq,pass,gnupg,nix-setup-systemd,dbus-user-session
fedora sha256:50bdc5e70f6a24f540932d15411c1c6ae9fcfa40fb990d876d83c5cc823b2ad0 https://download.fedoraproject.org/pub/fedora/linux/releases/45/Cloud/x86_64/images/Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2 Enforcing git,jq,pass,gnupg2,nix-daemon,nix-legacy,policycoreutils-python-utils
'

[ $# = 1 ] || die "usage: box-vm.sh IMAGE"
image=$1
row=$(grep "^$image " <<<"$images") || die "no image named $image"
read -r _ sum url selinux packages <<<"$row"

[ -r /dev/kvm ] && [ -w /dev/kvm ] || die "/dev/kvm is not readable and writable here"
command -v cloud-localds >/dev/null ||
  exec nix --extra-experimental-features 'nix-command flakes' shell --inputs-from "$repo" \
    nixpkgs#qemu_kvm nixpkgs#cloud-utils nixpkgs#openssh -c bash "${BASH_SOURCE[0]}" "$image"

socket=$(sed -n 's/^const TAILSCALED_SOCKET: &str = "\(.*\)";$/\1/p' "$repo/app/cli/src/paths.rs")
[ -n "$socket" ] || die "app/cli/src/paths.rs names no tailscaled socket"

cache=${XDG_CACHE_HOME:-$HOME/.cache}/suzatary-vm
base=$cache/${url##*/}
mkdir -p "$cache"
# A mirror that stalls is left after a minute under 1 MB/s, and a retry may be sent to another.
[ -e "$base" ] || curl -fsSL --retry 3 --speed-limit 1000000 --speed-time 60 -o "$base.part" "$url"
[ -e "$base" ] || mv "$base.part" "$base"
echo "${sum#*:}  $base" | "${sum%%:*}sum" -c -

work=$(mktemp -d)
port=$((20000 + RANDOM % 20000))
ssh-keygen -q -t ed25519 -N '' -f "$work/key"

guest() {
  ssh -F /dev/null -i "$work/key" -p "$port" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null \
    -o LogLevel=ERROR -o ConnectTimeout=10 -o ServerAliveInterval=30 "$1@127.0.0.1" "${@:2}"
}
# A script from stdin, run in the guest by that user with any arguments.
in_guest() { guest "$1" bash -euo pipefail -s -- "${@:2}"; }

stop() {
  local status=$?
  if [ "$status" != 0 ]; then
    echo "box-vm: failed; what the guest says:"
    guest root 'getenforce; systemctl --failed --no-pager; journalctl -b --no-pager -g "avc: +denied|status=203/EXEC|suzatary" | tail -n 150' ||
      tail -n 80 "$work/console.log" || true
  fi
  [ ! -e "$work/qemu.pid" ] || kill "$(cat "$work/qemu.pid")" || true
  rm -rf -- "$work" # qemu removes its pidfile as it exits
}
trap stop EXIT

phase() { echo "== $image: $* (${SECONDS}s)"; }

cat >"$work/user-data" <<EOF
#cloud-config
disable_root: false
users:
  - name: root
    ssh_authorized_keys: ["$(cat "$work/key.pub")"]
  - name: ada
    shell: /bin/bash
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    ssh_authorized_keys: ["$(cat "$work/key.pub")"]
package_update: true
packages: [$packages]
runcmd:
  - echo 'experimental-features = nix-command flakes' >>/etc/nix/nix.conf
  - if getent group nix-users; then usermod -aG nix-users ada; fi
  # Fedora's policy gives the daemon's socket no label, and systemd may not create it under the
  # default one.
  - if command -v semanage; then semanage fcontext -a -t var_run_t '/nix/var/nix/daemon-socket(/.*)?'; restorecon -RF /nix/var/nix/daemon-socket; fi
  - systemctl enable nix-daemon.socket
  - systemctl restart nix-daemon.socket
  - systemctl try-restart nix-daemon.service
EOF
cloud-localds "$work/seed.img" "$work/user-data"
qemu-img create -q -f qcow2 -b "$base" -F qcow2 "$work/disk.qcow2" 40G
qemu-system-x86_64 -enable-kvm -cpu host -smp 4 -m 8G -display none -daemonize \
  -pidfile "$work/qemu.pid" -serial "file:$work/console.log" \
  -drive "file=$work/disk.qcow2,if=virtio" -drive "file=$work/seed.img,if=virtio,format=raw" \
  -netdev "user,id=net,hostfwd=tcp:127.0.0.1:$port-:22" -device virtio-net-pci,netdev=net

wait_for_ssh() {
  for _ in $(seq 120); do
    guest root true 2>/dev/null && return
    sleep 5
  done
  die "the guest did not answer on ssh"
}

phase "boot"
wait_for_ssh
# 2 is "done, with a warning".
guest root cloud-init status --wait || [ $? = 2 ]
in_guest root "$selinux" <<'EOF'
grep PRETTY_NAME /etc/os-release
systemctl --version | head -n1
nix --version
mode=$(getenforce 2>/dev/null || echo -)
echo "SELinux: $mode"
test "$mode" = "$1"
command -v git jq pass gpg nix-store
id ada
loginctl enable-linger ada
EOF

phase "copy the checkout"
git -C "$repo" ls-files -z --cached --others --exclude-standard |
  tar -C "$repo" --null -T - -cz | guest ada 'mkdir suzatary && tar -xz -C suzatary'

phase "install (points 4)"
guest ada 'cd suzatary && bash scripts/box-checks.sh user "$HOME/user-repo"'
guest ada 'cd suzatary && bash scripts/box-checks.sh root "$HOME/user-repo"'

phase "link the app"
# What `suzatary-roots` does last, with the checkout's own source and no build of the application:
# the web unit then runs our wrapper and our `serve-web.sh`.
in_guest ada <<'EOF'
cd suzatary
source=$(nix eval --raw --impure --expr "(builtins.getFlake \"path:$PWD\").outPath")
nix build --out-link "$HOME/.local/state/suzatary/roots/app" "$source"
touch "$HOME/user-repo/instance.toml"
EOF

phase "git and nix fetch over HTTPS in a unit's environment (point 2)"
in_guest ada <<'EOF'
read -ra unit <<<"$(systemctl --user show -p Environment --value suzatary-web.service)"
run() { systemd-run --user --quiet --wait --pipe --collect "${unit[@]/#/--setenv=}" bash -c "$1"; }
run 'command -v git nix'
run 'git ls-remote https://github.com/NixOS/nixpkgs HEAD'
run 'nix store prefetch-file https://cache.nixos.org/nix-cache-info'
EOF

phase "reboot"
boot=$(guest root cat /proc/sys/kernel/random/boot_id)
guest root systemctl reboot || true
for _ in $(seq 60); do
  next=$(guest root cat /proc/sys/kernel/random/boot_id 2>/dev/null) && [ "$next" != "$boot" ] && break
  sleep 5
done
[ -n "${next:-}" ] && [ "$next" != "$boot" ] || die "the guest did not come back"

phase "after the reboot (points 1 and 5)"
# As root alone: a login of `ada` would start their manager, and lingering has to have done that.
in_guest root <<'EOF'
uid=$(id -u ada)
test "$(loginctl show-user ada -p Linger --value)" = yes
test "$(systemctl is-active "user@$uid.service")" = active
echo "lingering: user@$uid.service is active with no login of ada"
as_ada() { runuser -u ada -- env XDG_RUNTIME_DIR="/run/user/$uid" HOME=/home/ada "$@"; }

# `running` counts: a timer names no next time while its job runs, and a boot can start one.
is_armed() {
  local timer=$1 state
  shift
  state=$("$@" show -p SubState --value "$timer")
  echo "$timer: $state, next $("$@" show -p NextElapseUSecRealtime --value "$timer")"
  test "$state" = waiting || test "$state" = running
}

profile=/home/ada/.local/state/suzatary/box/profile
timers=$(cd "$profile" && grep -l '^\[Install\]' -- *.timer)
for timer in $timers; do
  test "$(as_ada systemctl --user is-enabled "$timer")" = enabled
  is_armed "$timer" as_ada systemctl --user
done
test "$(systemctl is-enabled suzatary-tls.timer)" = enabled
is_armed suzatary-tls.timer systemctl

said='serve-web: no tailscale IPv4'
for _ in $(seq 60); do
  journalctl -b _SYSTEMD_USER_UNIT=suzatary-web.service | grep "$said" >/dev/null && break
  sleep 5
done
journalctl -b --no-pager _SYSTEMD_USER_UNIT=suzatary-web.service | tail -n 8
journalctl -b _SYSTEMD_USER_UNIT=suzatary-web.service | grep "$said" >/dev/null
as_ada systemctl --user show -p ActiveState -p SubState -p NRestarts suzatary-web.service

port=$(sysctl -n net.ipv4.ip_unprivileged_port_start)
echo "ip_unprivileged_port_start = $port"
test "$port" = 443

controllers=$(cat "/sys/fs/cgroup/user.slice/user-$uid.slice/user@$uid.service/cgroup.controllers")
echo "user@$uid.service controllers: $controllers"
grep -qw io <<<"$controllers"

# journalctl exits 1 when nothing matches.
denied=$(journalctl -b --no-pager -g 'avc: +denied' || [ $? = 1 ])
echo "SELinux: $(getenforce 2>/dev/null || echo none); AVC denials since boot: $(grep -c denied <<<"$denied" || true)"
grep denied <<<"$denied" | tail -n 40 || true
refused=$(journalctl -b --no-pager -g 'status=203/EXEC|Failed at step EXEC' || [ $? = 1 ])
echo "$refused"
if grep -E 'suzatary|proton' <<<"$refused" || grep -E 'denied.*(suzatary|nix)' <<<"$denied"; then exit 1; fi
EOF

phase "uninstall (point 6)"
guest ada 'cd suzatary && bash scripts/box-checks.sh uninstall "$HOME/user-repo"'

phase "the tailscaled socket of Tailscale's own package (point 3)"
in_guest root "$socket" <<'EOF'
rm /usr/bin/tailscale
curl -fsSL --retry 3 https://tailscale.com/install.sh | sh
systemctl cat tailscaled.service | grep -E '^ExecStart|sock|RuntimeDirectory'
systemctl start tailscaled.service
for _ in $(seq 30); do [ -S "$1" ] || sleep 1; done
test -S "$1"
echo "tailscaled listens on $1, the path app/cli/src/paths.rs holds"
EOF

phase "passed"
