### Changed

- A pull request that changes only settings, documents, a workflow that is not the gate's, or a
  test no program is built from skips the checks that never read them. Every tracked path has a
  place that says whose checks read it, and a check that reads a path it declared it does not is
  red at once, because the file is not there when it runs.
