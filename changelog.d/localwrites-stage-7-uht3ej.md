### Changed

- Confirming a todo, and undoing or redoing its last act, no longer ask the box to spell the event. The tab spells it from the todo's history it holds, with the same function the box used, and keeps it as any other act, so it works with no network. `POST /api/<chain>/author` still answers `add` and `update`.
