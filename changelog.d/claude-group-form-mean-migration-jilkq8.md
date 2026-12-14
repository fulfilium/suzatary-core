### Changed
- A parent of subtodos is always stored as a `Mean`, with its own price as a member of weight 1. A parent still stored as a `Conj` is no longer read as a group: run `suzatary todo regroup` on each store to write it again as the `Mean` that reads the same.

### Added
- `suzatary todo regroup [--dry-run]`, a one-shot that writes each open `Conj` parent of a chain as a `Mean`, prints how many it found, rewrote and left, and refuses a store the rewrite would leave with a second root.
