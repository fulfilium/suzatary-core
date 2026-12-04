### Added
- **A `mailbox` world at plugin contract 0.5.** A plugin of that world pulls mail through a
  read-only IMAP session the host opens under a grant the plugin's manifest declares (`list`,
  `examine`, `search`, `fetch-peek` and `idle`, and no command that changes the server), and
  returns messages with the folders and windows it searched. The host links contracts 0.4 and 0.5
  together; the calendar plugin is rebuilt for 0.5. A later release drops 0.4.

### Changed
- **One lander writes every message into a maildir, and the provenance law stands in front of it.**
  The lander and the maildir leaf moved from `suzatary-io-mail` into the plugin host. A message
  reaches a file only when its bytes are bytes the host received in the same call (an IMAP literal,
  or a base64url token of a body `fetch` returned); a message made up, changed, cut short or kept
  from an earlier call is refused by its place in the answer, and the pull's cursor is not
  released. The Microsoft pull, the backfill and the search of older mail write through the same
  door.
