# The background class for a script a person runs at a terminal. A script that builds or tests
# sources this file and runs `background "$0" "$@"` before its first heavy command; the box's
# serving units (nix/nixos-module.nix) then keep the cores whenever the two compete.
#
# The class is the user slice `suzatary-background.slice` (a low CPU and I/O weight, which share
# the cores by weight only under contention), with `nice` 19 and idle I/O inside it. Where
# systemd cannot run a user scope (a container, a CI runner), `nice` and idle I/O alone.
# A script that is already in the class (the nightly unit's, or a second call) returns.

# background <command...>: runs <command> in the class, replacing this process; returns at once
# when this process is already in the class.
background() {
  local slice=suzatary-background.slice
  if grep -q "$slice" /proc/self/cgroup; then
    return 0
  fi
  if systemd-run --user --scope --quiet "--slice=$slice" -- true 2>/dev/null; then
    exec systemd-run --user --scope --quiet "--slice=$slice" -- nice -n 19 ionice -c 3 "$@"
  fi
  if (($(nice) >= 19)); then
    return 0
  fi
  exec nice -n 19 ionice -c 3 "$@"
}
