### Fixed

- `suzatary verify --pins` and `suzatary prodrome record --pins` take the heads, the pin claims and
  the priced count from one reading of each chain, so a write that lands during the check no longer
  fails it with a head "that is no object it reads".
