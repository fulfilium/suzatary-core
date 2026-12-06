### Added
- **A plugin account sends, shows its sign-in and keeps its calendar through its table.** An
  account with `sync = "plugin"` sends through the `[submission]` of its `[[plugins]]` table,
  signed in by the grant that table declares for sending. Its sign-in state is the state of the
  table's grants, which a grant takes by the last word of its name (`PLUGIN_MICROSOFT_IMAP` is the
  account's `imap`), so the card that asks for a sign-in no longer reads a token file for it. A
  table named for a calendar provider keeps that provider's calendars: a table named `microsoft`
  reads the account's Graph calendars and writes a tapped event under its `calendar` grant. A
  table that names no provider keeps its calendars at Google.
