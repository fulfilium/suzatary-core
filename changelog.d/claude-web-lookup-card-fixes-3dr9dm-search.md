### Changed

- The secretary's web search runs through the box's own Claude command. It runs at once until something from outside is in the round, and asks for one tap after that. The settings page shows "Web search" with the reason while it fails.

### Removed

- The search plugin. A `[[plugins]]` table with no `schema` is refused by name: remove that whole table from the instance file.
