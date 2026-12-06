### Added
- **A mail account can be read by a `mailbox` plugin.** An account with `sync = "plugin"` names a
  `[[plugins]]` table (`plugin`), its `inbox_folders` and its `kept_folders`. `suzatary sync`
  loads the table's component, runs it over the server its grant names (the public internet,
  checked against the web's roots, signed in as the account's address), and lands its answer
  through the provenance law into the account's maildir in the same landing as every other
  account. The plugin's cursor is kept only when its batch was written. `suzatary plugin sync`
  does not run such a table, and an account that names no declared table stops the instance
  from opening.
