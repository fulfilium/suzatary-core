### Changed

- When you move the deadline of a todo, the app now reads the new one: after it passes, the todo is
  missed and stands at 100%, at the end of the list. Before, a todo whose deadline was moved was
  never missed and stayed near the top. If you can still do it, give it a new deadline. Percentages
  before the deadline can move a little too, because a plan looks at the days ahead.
- A missed todo that has no percentage of its own no longer raises the percentage of its goal.

### Fixed

- A page at rest reads the todos again only when a percentage changes. Before, in a list with goals
  it read all of them again and again while nothing moved.
