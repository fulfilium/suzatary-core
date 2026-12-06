### Changed
- **The unit tests of nineteen crates are lighter.** Per-case tests are folded into one looped
  test per law, and tests that only checked a pure transform, a fact a type proves, or what
  another test already asserts are deleted. Every test of a stored format, a privacy or security
  boundary, an order or a fold law stays.
