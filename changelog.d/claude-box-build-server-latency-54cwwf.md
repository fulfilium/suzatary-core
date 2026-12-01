### Fixed

- The web server answers a person at once while the box builds or tests: the units that answer a person run in a heavy-weight serving slice, and everything the box runs for itself (a train, the nightly, a deploy's build, the roots run, the plugin and follow syncs, the vault) runs in a light-weight background slice, with `nice` 19 and idle I/O. The two share the cores by weight only under contention, so a background job still uses all of an idle box.
