### Changed
- **A memoised reading is keyed by a version.** `store::Version` names the stores a reading reads, each at its heads, and an optional argument; `store::memoised` takes it in place of one store. The overview's inbox asks use it; its build is read each time, since it reads the instant.
