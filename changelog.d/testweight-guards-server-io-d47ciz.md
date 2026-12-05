### Changed
- **The standing tests of the script guards, the server's web vectors and the
  chain stores are lighter.** Per-case copies are one looped test, the four
  ignored scale measurements and two tests that only read a script's text are
  gone, and each suite writes its shared world once.
