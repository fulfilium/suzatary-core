### Changed
- The Todos page, the tab's tree, `/api/<chain>/tree` and `todos open` list the open todos by the situations they move: a situation stands once, with the todos that move it beneath it, and a todo that moves two situations stands under each. The todos that move none stand in the last section, "Moves no situation". A price prints as the gain of doing the todo, in thousandths of the root's value (`+195‰`), not as a percent. The flat grouping leaves out the situations as it leaves out the groups.
- `GET /api/<chain>/prices` sends each priced todo's price as `Open` or `Missed`, so a todo past its deadline keeps its moves in the tab.

### Removed
- `todos open --grouped`: the list is grouped by default.
