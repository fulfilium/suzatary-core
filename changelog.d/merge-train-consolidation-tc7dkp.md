### Removed
- **The private merge train is gone.** `scripts/train.sh` keeps four verbs: `nightly`, `live`,
  `live --ruleset` and `admit`. `build`, `land`, `record`, `publish`, `check`, `gate`, `bisect` and
  `set-aside` are deleted with the gate branches, the publication of landed commits and their
  guards. A pull request lands through core's merge queue, and the box judges its live half.
