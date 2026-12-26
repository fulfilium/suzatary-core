### Fixed

- A new Linux box can start: `scripts/followed.sh first` pins the app your lock names, which the first run of `suzatary-roots` refused to do without.
- The install guide lets a Linux box other than NixOS download the app from the project's cache, and no longer stops at a secretspec prompt.
- `./suzatary init` on a new box finds the app's own `secretspec.toml` and `secretspec`; it stopped with "the secret store has no spec file".
