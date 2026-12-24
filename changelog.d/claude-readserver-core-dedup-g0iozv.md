### Changed

- A post to a chain and a post to a store are read, ordered and checked by the
  same code. The check that looks for faults in a post now reads the history
  that the box already holds, and no longer builds a second copy of it.
