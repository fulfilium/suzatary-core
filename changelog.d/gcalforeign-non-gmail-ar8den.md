### Changed
- An account whose mail table is a device-code table, such as a Microsoft one, can keep its Google calendar in a `googlecalendar` table: the mail table declares the Google authorization-code grant for the calendar part, the `googlecalendar` table names it, and `move-grants` moves the account's old Google grant and client to it.
