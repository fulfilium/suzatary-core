### Changed

- Opening a page again does a little less work: holding fetched text no longer compares the whole
  store before and after, and a store is asked once, not twice, for what it lacks.
