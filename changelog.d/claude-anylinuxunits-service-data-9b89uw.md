### Changed

- The box's user units are written once, as data (`nix/units.nix`). The NixOS module prints them,
  and `lib.<system>.units` in the flake builds them for a Linux that is not NixOS.
- A `services.suzatary` user, path or checkout may no longer hold `%`, a quote, a backslash, a
  control character or an outer space, which a unit file reads as syntax.
- To override a Suzatary unit, set `services.suzatary.units`, not `systemd.user.services`.
