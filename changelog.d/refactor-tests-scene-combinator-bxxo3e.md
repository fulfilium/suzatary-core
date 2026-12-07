### Changed
- **The connection and Google sign-in tests are shorter and state the same checks.** The two
  suites that cover connection cards and "Sign in with Google" now go through the scene
  combinator of `secretary.rs`. The combinator gained a second named writer, the tap and
  dismiss steps, a reading step, the overview's lines and a length check. No product code
  changed.
