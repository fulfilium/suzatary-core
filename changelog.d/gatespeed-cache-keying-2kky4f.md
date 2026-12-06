### Changed
- **The gate's web bundle steps and the browser modules read only what they build from.**
  `build-web` and `nix-web` are kept by `web/`, the scripts and the flake files, so a change to
  `.github`, `context.toml` or a root document no longer runs them. The flake's wasm sources
  leave out the library crates no browser module depends on (`plan`, `secretary`), and a guard
  checks that list against `cargo metadata`.
