### Added
- **Several accounts of one plugin bundle.** A `[[plugins]]` table's `name` is the table's own (its grants' namespace, its account's cursor), and its `from` names the bundle it runs, so two Microsoft accounts on the same `authority` are two tables of one bundle. Settings writes a further account of a bundle into a new table, `<bundle>2`, `<bundle>3` and so on, with its grants in that table's namespace, and Disconnect removes the account's own table.

### Changed
- A bundle from the plugins repository is spelt `from = "plugins:<commit>#<bundle>"`, and the last segment of a `data:` path is the bundle's name. An instance file with `from = "plugins:<commit>"` is refused until it names the bundle.
- A plugin account's calendar provider is its table's bundle, not its table's name.
