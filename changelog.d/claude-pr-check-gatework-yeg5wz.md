### Changed

- A pull request that changes only settings, documents, a workflow that is not the gate's, or a
  test no program is built from skips the checks that never read them. Every tracked path has a
  place that says whose checks read it, and the checks that build no
  web run without the files outside `app/` they declare they do not read.
