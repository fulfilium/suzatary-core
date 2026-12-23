### Fixed

- `nix run <app>#box -- install --system` works with a Nix from the distribution's own
  packages, as on Debian and Fedora.
- `uninstall` removes the units' garbage collection roots, so a collection can take the
  application.
