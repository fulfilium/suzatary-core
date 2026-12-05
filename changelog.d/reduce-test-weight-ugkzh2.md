### Changed
- **The api and stores test suites are lighter.** Tests that only printed a timing, tests another
  test already covers, and copies of one test's set-up are gone. The test kit now holds the
  counting entropy, the stopped clock, the owner and the seeded shuffle that the suites shared.
