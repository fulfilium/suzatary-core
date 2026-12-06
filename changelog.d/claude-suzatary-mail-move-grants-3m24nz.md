### Added
- **`suzatary mail move-grants` moves a plugin account's stored sign-ins.** For each account on
  `sync = "plugin"` it writes the refresh token of each slot of its token file under the grant its
  table declares for that slot, unless that name is already set. It prints names and counts, never
  a value, and a second run writes nothing. A calendar grant not declared for `send` is named.
