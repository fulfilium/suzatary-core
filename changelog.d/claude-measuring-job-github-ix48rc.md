### Changed

- `suzatary measure` reads GitHub's public API with no token and no reviewer's log. It gets two
  new readings, the share of pull request gates that end within 20 minutes and the number of green
  nights. `reviewer.launch_to_merge` is now `github.first_commit_to_merge` and
  `reviewer.no_send_back` is `github.no_send_back`, which reads the marked comments and the commits
  after them. A rerun that cured a red gate now counts as a flake. The secret
  `SUZATARY_MEASURE_TOKEN` is gone.
