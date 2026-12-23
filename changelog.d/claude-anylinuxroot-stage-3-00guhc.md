### Added

- On a Linux that is not NixOS, `nix run <app>#box -- install --system` puts the root parts
  under `/etc`: the certificate's service and weekly timer, port 443's sysctl and the units'
  resource settings. A person there serves on 443 with a certificate that renews itself.

### Fixed

- The certificate's job no longer changes, as root, the owner or mode of a path inside a
  directory the person owns. Root mints into its own directory and the person's account writes
  the two files.
