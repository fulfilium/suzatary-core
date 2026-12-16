### Added
- A deploy that ends live appends one `<time> live <number>` line to `deploy.log`, beside the roots directory in the state directory, for each pull request merged since the app the lock named before. A rollback and a second deploy of the same release write nothing. A `[[measures]]` entry with `source = "deploy.merge_to_live"` names that file in `deploy_log`.
