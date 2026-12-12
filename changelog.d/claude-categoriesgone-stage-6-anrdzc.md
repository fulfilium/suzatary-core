### Changed

- A new todo holds no category: the writers store `""` where an old record stores one, and the block of a todo no longer prints `category:`. The kind `ekaTodo` is no longer offered; a record of that kind still reads and draws.
- The instance file has no `[categories]` table, and `suzatary init` has no `--category`. A deployment's file must lose its `[categories]` table in the deploy that carries this release, because the file refuses a field it does not know.
- `/api/me` carries no `categories`, and the page's setting and the tab's app state keep none.
- The agent's and the secretary's `todo_show` prints no `category`, and a card's changes list none.

### Removed

- The roadmap's package column and its check against `context.toml`'s units went with the category in the list's rewrite (`todos open` prints each row's groups in its place). A task's unit is named in its body.
