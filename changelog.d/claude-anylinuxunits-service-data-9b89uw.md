### Changed

- The box's user units are written once, as data (`nix/units.nix`). The NixOS module prints them,
  and `lib.<system>.units` in the flake builds them for a Linux that is not NixOS.
- A `services.suzatary` user, path or checkout may no longer hold `%`, a quote, a backslash, a
  control character or an outer space, which a unit file reads as syntax.
- To override a Suzatary unit, set `services.suzatary.units`, not `systemd.user.services`.
- Before you deploy this version, point the NixOS configuration's `suzatary` input at it (or a
  later one) and run `nixos-rebuild switch`. A deploy before the rebuild leaves the web app
  refusing to start, because the unit's PATH has no `tailscale` yet.
