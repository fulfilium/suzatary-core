### Changed

- The plugin host has a read-only IMAP session (`suzatary_plugin::imap::Session`): it can list, examine, search, fetch with `BODY.PEEK` and idle, and has no command that changes the server. Each literal it reads is recorded for the provenance law. Its endpoint refuses an address on this box that the account does not declare, and a certificate that is not the declared pin, before the greeting. No plugin world uses it yet.
- The routine Microsoft pull, the backfill, the junk sweep, the search of older mail and `suzatary mail idle` read through that session. Every pull now `EXAMINE`s its folder; the routine pull then `SELECT`s a folder only when it owes `\Seen` flags for mail read on the box, and refuses to store them when the folder's UIDVALIDITY changed in between.
- The Proton Bridge's SMTP submission checks its pinned certificate with the host's `Pin`.
