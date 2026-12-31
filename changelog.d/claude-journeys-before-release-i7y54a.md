### Changed

- The live half of the merge gate, and so the nightly run, runs the core journeys over a copy of your stores, so a fault that only your own data shows is found before a release and not only at the end of a deploy.

### Fixed

- The journeys' copy of your stores no longer keeps the absolute paths of your instance file, through which the journeys could write their cards into the stores you use.
