### Changed

- `suzatary todo add` and `todo update` now write through the function the app's worker runs, so they take its limits on text length, and a todo may be added with no category on any kind (it files under "other"). A blank `--rationale` is stored as "Set by hand in the app." instead of being refused.
