### Fixed

- `suzatary mail idle` watches only the accounts whose plugin table has a grant for IMAP.
  A Gmail account was watched too: its session failed and was tried again for ever, and
  `suzatary doctor` listed it as watched.
- `suzatary secretary review` says how many cards stay open when an earlier review of the day
  held them all. It said that no card was open.
- A tap that changes `instance.toml` keeps the file's mode. It made a private file readable to
  every user of the box.
