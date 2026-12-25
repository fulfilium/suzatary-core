### Fixed

- The Inbox opens sooner on a device that holds nothing, where the todos are many. The Todos page,
  which stays open behind it, walked its whole list once for each of its rows, on each reading.
  A page asks for all the rendered text it places in one question, and no longer in one for each todo.
