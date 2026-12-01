### Changed

- A host's rebuild with the NixOS module compiles nothing of the app: the app's package carries the Junk churn seed, and the module's `junkSeed` option is gone.
