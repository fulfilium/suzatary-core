### Changed

- A todo's link to a goal is stored with the todo, as the part of the goal's shortfall that the todo closes. A person states and reads levels: `--moves +goal=0.7` is the goal's level once the todo is done, and `+goal=0.7/0.4` also its level if the deadline is missed. `suzatary todo show`, the cards and the page print `60 → 70%, 40% if missed`.
- Completing or cancelling a todo writes nothing on its goals. The plan reads the completion, and a group above the goal follows it.
- An edit that sets one goal twice is refused.
- A todo that moves nothing has no price, and its page says "moves no situation".
- `suzatary todos replay --moves` and the measure of what came true compare the level a completion claimed with the next judgment of the goal.
- A page built before this release must reload before it can write.

### Added

- `suzatary todo add` takes `--moves` and `--due`, as `todo update` does.
- `suzatary todos migrate-work --chain NAME [--levels FILE]` moves the links that a goal's spec holds to the todos. Run it once for each store. The next release removes it.

### Removed

- `suzatary todos migrate-links` and `suzatary todos trial`.
- The likelihood and the cap of a move.
- The moves box on a todo's page. The new form follows in the same release.
