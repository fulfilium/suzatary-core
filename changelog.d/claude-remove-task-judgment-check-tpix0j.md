### Removed
- The check of whether a task helped its goal as much as it said (`todos replay --moves` and `--after`, and the measured source `store.moves_come_true`). An instance file that still names `store.moves_come_true` must drop that `[[measures]]` table.
