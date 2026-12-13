### Removed
- A todo has no price term of its own, and nothing writes one. `todo add` and `todo update` lose `--priority`, `--deadline` (with `--deadline-start`, `--deadline-end` and `--lead-up-days`) and `--parent`; a new todo's term is absent, a todo is attached by `--moves` and dated by `--due`, and `--rationale` explains a cycle (`--recur-days`, `--periodic-days`) or nothing. The agents' `todo_add` and `propose_changes` lose `priority` and `deadline_*`; a `reprice` sets a situation's level, as `level`. The add and edit sheets offer no cycle, a cycle after a pass, or a cycle on the calendar. A todo's date can be written by the CLI and by a card, not yet by the sheet.

### Changed
- `prodrome pages` and the tab list a todo by the price of the situations it moves, with the todos that move none last, as `todos open` does. The mail-health, token-expiry and calendar read-back todos are filed with no term, and the last two carry their date as the todo's due date.
