### Changed
- Writing a todo's moves in a store with no effects in force no longer puts effects back in force: the moves are written as links through the Prodrome's link writer, and dropping a move there takes the todo out of the goal's group. The todo's payload says whether its store writes links, so the page reads it from the box.
