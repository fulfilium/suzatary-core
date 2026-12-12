### Changed

- The secretary's and the triage agent's `todo_add` and `propose_changes` take no `category`, and `todo_add` takes no `kind`. A new card attaches its todo to a group with `parent`, and a todo with no parent is shown as "Not attached".
- `context` lists the open groups by id and title in the place of the category vocabulary, and `list_open_todos` prints each todo's `groups`.
- A card can hold a `members` act, which attaches todos to a group and detaches them from it. A stored card that names a category still reads, and performing it writes none.
