### Changed
- A store's objectives are todos of the store. An objective is a todo whose function is the mean of its members' functions, and the todo `plan` is the root, the geometric mean of the objectives weighted by strictness (a weight is a repeated reference). Every objective takes the mean of its members at −4, so an urgent todo keeps its place however many satisfied todos share its objective. `todos open`, `todo show` and `GET /api/<chain>/prices` read the plan tree from the store, so an objective has a history, a signature and an author, and replicates with the store.
- `todo update <id> --members +a,-b` attaches and detaches a todo's members, and `todo update <id> --mean <p>` makes its function the mean of its members with exponent `p`. `release items` makes the same revision.
- A todo that no objective names has no price and keeps its own reading. A release attached to an objective is read through to its items.

### Added
- `suzatary migrate-objectives <objectives.toml> --chain <chain>` moves a store's `objectives.toml` into the store once, each objective at −4 and the root weighted by the file's order, strictest first. Without `--write` it prints each open todo's price under the new todos and writes nothing.

### Removed
- The reader of `objectives.toml`, and the roadmap push's carrying of that file.
