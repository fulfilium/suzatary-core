### Added

- `./suzatary doctor` says what a box lacks for the units to serve: lingering is off, the port
  the web unit binds is one only root may give, or Tailscale does not answer. Each line says
  what to run.

### Fixed

- A deploy that refuses names the command for the system the box runs: `nixos-rebuild switch`
  on NixOS, `box -- install` on another Linux.
- The setup text covers NixOS and another Linux with Nix. It says to set `web.tlsDomain` in
  `box.nix`, to give git a name before the first commit, and how to check that flakes are on.
