### Added

- `suzatary plugin compare --account <address>` runs an account's mailbox table on the routine ask and holds its answer beside the account's maildir. For each declared folder it prints how many messages both hold, only the plugin's answer holds and only the maildir holds, by canonical hash, and it exits non-zero when they differ. It lands nothing and keeps no cursor, state file or message.
