### Added
- A `googlecalendar` table reads an account's Google calendars. The table names the grant that the account's `gmail` table declares, with its own `read` and `calendar`, and the account is not asked to sign in again. `suzatary plugin compare-calendars --account <address>` counts, for each calendar, the occurrences in the reading window as the old reader and the table read them, masks the calendar names, and exits non-zero when a count differs; it lands nothing and keeps no cursor.

### Changed
- `suzatary plugin sync` no longer reads the calendars of an account that a `googlecalendar` table reads, and removes the old reader's store of it. Its output has one line for each account naming the reader: `google <address>` for the old reader, `calendars <address>: read by its table <table>` for a table.
