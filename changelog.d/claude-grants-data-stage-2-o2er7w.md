### Added

- A plugin's manifest declares grants by name in `[[plugins.grants]]`. Each grant has a flow
  (`password` or `device-code`), a purpose (`read`, `send` or both, never empty) and one place: a
  server from the plugin's `servers`, or an origin from its `origins` with path prefixes. The file
  is refused when a grant reaches past its plugin's places or namespace.

### Changed

- The read-only IMAP session opens only on a grant that admits a read at its endpoint. A send
  grant, or a read grant for another server, is refused before any address is resolved. The
  sign-in reads the grant's value under its name and signs in by its flow: `LOGIN` for a
  password, XOAUTH2 for a device-code token. The built-in Microsoft pull, junk sweep, older
  search and backfill hold the box's own read grant on `outlook.office365.com:993`.
- What a plugin is allowed (its name, origins, servers, links and grants) is `Allowed`; `Grant`
  now names one authority.
