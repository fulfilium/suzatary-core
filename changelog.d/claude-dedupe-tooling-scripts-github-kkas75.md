### Changed

- A refused encoded file is told how it is admitted today: a line of
  `scripts/public-admitted.sha256`, committed, which the maintainer reads in the pull request.
  The words named a verb that no longer exists.

### Removed

- `scripts/train.sh live` and `admit`, and `core-settings --queue`: the poller of a merge queue that
  core never turned on. The live half runs before a deploy and every night, as before.
