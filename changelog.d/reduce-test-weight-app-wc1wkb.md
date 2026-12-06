### Changed
- **The unit tests of the cli, plugin, health, services and io-mail crates are lighter.** Per-case
  tests are folded into one looped test per law, and tests that only checked a pure transform, a
  fact a type proves, or what another test already asserts are deleted. The test kit
  (`suzatary_testkit::world`) now holds the fixed entropy, Ada's address, the Gmail account, the
  vault fake and the one-chain deployment that several crates each wrote; those crates use it.
