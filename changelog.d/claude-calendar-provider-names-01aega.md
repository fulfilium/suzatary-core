### Changed

- A calendar row names its calendar by the provider's name for it, not by the account's folder and a code. A calendar whose name is not stored yet reads as before until its next sync.
- Stored format: the calendar schema gains a `name` field and register, so its content hash moves. Each plugin store at the old schema is emptied and read again by the next sync; no migration runs. Before the deploy, take the counts-only readings of the calendar stores on a scratch copy.
- A bundle that still pins the old schema keeps its own store at that schema and writes no name, so its calendars read as before until the bundle moves its pin.
