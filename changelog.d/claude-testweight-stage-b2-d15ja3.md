### Changed
- **Fewer tests in the api, server and io-chains crates, and two unread vectors gone.** The
  `standings.json` and `blocks.json` web vectors and their tests are deleted: no web test read them.
  Three tests that another test already covers are deleted, and io-chains uses the test kit's
  `Fixed`, `At` and `ada()`.
