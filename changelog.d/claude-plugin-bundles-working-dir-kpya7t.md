### Fixed
- The plugins service roots each fetched plugin bundle at the bundle, not at the app's own source: `plugin-bundles.sh` runs its `nix build` from `/`, whatever directory its caller is in.
