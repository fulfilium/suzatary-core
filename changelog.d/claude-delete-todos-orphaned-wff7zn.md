### Changed

- The web app no longer carries its own copy of the todo list rules (`todo/todos.ts`, `term.ts`, `conflicts.ts`): the Rust page holds them, and the fold vector is now checked against that page.
