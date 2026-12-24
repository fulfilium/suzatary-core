### Changed

- `suzatary todos open` says what each todo does for the goals it serves, as `todo show` does:
  `The household papers are filed 45 → 90%`, with the todo's deadline and, where one is ahead,
  the level the goal reaches if it passes (`45 → 90%, 10% if missed`). It printed the gain as a
  number per thousand, which read `+0‰` for most rows. The order of the rows is the same, and
  `--json` still holds the price that a program sorts by.
- `GET …/prices` carries the same levels for each open todo.
