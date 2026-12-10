### Added
- `suzatary migrate-plan-value` prints three counts of what the Prodrome's plan value, form C, changes in an instance's plan trees, and with `--write` puts each todo's priority or deadline under its offset.

### Changed
- The Prodrome is pinned at 8d18d0c. In a plan, a done todo reads 1 and a todo that is missed now stays in its objective at its missed reading.
- An objective's plan tree is a weighted `Mean`. A parent whose subtodo weighs more than 1, such as the plan's root, is stored as a `Mean` with explicit weights.
