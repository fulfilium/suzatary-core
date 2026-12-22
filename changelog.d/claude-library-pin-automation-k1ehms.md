### Changed

- `scripts/pin.sh <library> <rev>` moves a library's pin: every file that holds the revision, what
  `flake.lock` says of it, and `app/Cargo.lock`. It works where Nix cannot download the source.
- The repository keeps no list of a library's exports: `docs/libraries.md` and its gate step are
  gone, and AGENTS.md names the command that prints a library's catalogue.
