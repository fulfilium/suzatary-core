### Changed
- **A cloud session starts with its build warming.** A `SessionStart` hook prefetches the flake's
  inputs and builds the wasm modules and the cargo tests in the background (`app/target/session-start.log`).
