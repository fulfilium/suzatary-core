### Changed

- The e2e fixture is the cargo build's (`scripts/app-build.sh --fixture`), which the gate's `build` step builds and the e2e lanes compile over master's kept build, instead of a Nix build of the workspace that each e2e lane waited for.
- A pull request's `pr-nix` lane builds none of the deploy's outputs itself: a `build (app)` job builds the binary and the plugins while `build (web)` builds the web modules, and the lane imports both.
- The gate's store keeps the flake's inputs, so the guards stop fetching them on every run.
- The gate's test pool starts its test executables longest first, by the times the last train's gate recorded, instead of in cargo's package order.

### Fixed

- The publication run's push job fetches the served paths over HTTP/1.1, after a NAR from cache.nixos.org broke mid-stream over HTTP/2 and the resumed download was refused (416).
