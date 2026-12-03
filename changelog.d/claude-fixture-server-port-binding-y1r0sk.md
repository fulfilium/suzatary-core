### Changed
- **A fixture server binds a port the system picks and says which.** Under the fixture build,
  `suzatary serve` over an instance whose `app_url` and `[web.serving] port` name port 0 binds
  first, reads the address the socket was given, and builds its door and its `app_url` from it. It
  prints `{"base":"<url>"}` once it listens. The browser lane and the cargo tests that start a
  server read that line, and no longer guess a free port or start a server again when its port
  was taken. A production serve binds its fixed port and prints what it printed before.
