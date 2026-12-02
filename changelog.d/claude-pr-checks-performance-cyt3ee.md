### Changed

- A pull request's checks run only the lanes whose steps read a path it changes: `scripts/merge-gate.sh --affected <rev>` names them from the same declarations that key the kept passes, and a lane it does not name ends green at once with "skipped: no affected path". The Rust tests run in three lanes instead of one, and each lane no longer frees disk, fetches its shell before its caches, or uploads passes on a pull request.

### Fixed

- The web tests and the browser scenes are split into units again on GitHub's runners: the gate's import graph now leaves out the generated `viewtree` wire, which no checkout holds before `web-inputs`, so the graph no longer fails and runs both steps whole.
