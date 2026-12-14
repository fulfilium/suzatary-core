### Added
- `suzatary todo update --members` takes `todo:<chain>/<id>` and `todo:+<genesis>/<id>` beside a bare id, to attach or detach a todo of another store. The group stores `RefIn(<whole genesis>, <id>)`: the chain's name or the genesis prefix is read once, here, and never stored. A todo with a price of its own still takes members of its own store alone.

### Changed
- Door 1 judges each `RefIn` of a write to a public store as it judges a mention: it refuses one whose store is a private chain's genesis, and one that names its store by a name, which a public store's readers do not hold.
