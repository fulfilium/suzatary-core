### Added

- On a Linux that is not NixOS, `nix run <app>#box -- install` installs and updates the user
  units, `rollback` returns to the units before and `uninstall` removes them. It prints the
  `sudo` lines that only the person may run.
