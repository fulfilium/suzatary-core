### Changed
- The nightly gate's tree half runs on GitHub: `gate.yml` has a daily `schedule` (03:27 UTC) and a `workflow_dispatch`, and runs every lane full on master. The box's `scripts/train.sh nightly` runs the live half alone, and a red live half still files a todo on the upkeep chain. The record of a red tree half is the scheduled run (`gh run list --workflow gate.yml --event schedule`).

### Removed
- The `gate/nightly-*` branch case of `gate.yml`, and the train's wait of one half for a step of the other (`Step.after`), which no plan used any more.
