### Changed
- **A write refuses a wait that cannot be followed.** A `waitingOn` that names a
  todo of its own chain as `todo:<chain>/<id>` is refused if the chain holds no
  such todo, if the todo names itself, or if the todo it names already waits on
  it through open todos. The check is one function, `suzatary_todo::waits`,
  called by `build_todo` and `update_todo`, so the CLI, the web routes and the
  secretary's cards refuse alike. Other text in `waitingOn`, and references into
  another chain, are not judged. Waits already on a chain are read as before.
- **`todo show` prints the price the list orders by.** Its answer gains
  `reading`: `Own`, or `Raised` with the percent and the todo that waits on it,
  read from the same list `todos open` prints.
