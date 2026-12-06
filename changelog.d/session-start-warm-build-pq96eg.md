### Changed
- **A cloud coding session starts with its build warming.** A `SessionStart` hook runs
  `scripts/session-start.sh`, which prefetches the flake's inputs, then builds the wasm modules with
  Nix and the workspace's tests with cargo in the background. It logs to
  `app/target/session-start.log`, whose last line says when it finished.
