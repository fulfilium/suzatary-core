### Added
- **A plugin account is watched, swept and searched as a Microsoft account is.** `mail idle`
  waits on an account with `sync = "plugin"` over a session on its table's `imap` grant. The junk
  digest reads its Junk through its plugin, and `search_older` asks its plugin for older mail and
  lands the answer read in the older leaf of each folder the answer names, never in an inbox
  leaf. A plugin account's folder may not be named `older-…`.

### Changed
- **A Junk message's handle is an `id`, not a `uid`.** `junk_digest` rows carry `id` and
  `junk_show` takes it: `uid:<n>` for a Microsoft account, `sha256:<16 hex digits>` of the
  message's bytes for a plugin account, whose answer carries no UID.
