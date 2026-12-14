### Changed
- The Inbox overview no longer decrypts every stored secret each time it runs. The box keeps what `secretspec check` said about a `pass` store until one of the store's files or the spec file changes, so the "secrets" part of the overview falls from about one second per fifteen stored names to a stat of the store's files. A store of another provider is read each time, as before.
