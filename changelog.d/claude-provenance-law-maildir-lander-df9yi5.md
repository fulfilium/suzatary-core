### Added

- The plugin host has the provenance law that a mailbox plugin's messages will pass before they land: a message is admitted only when its bytes are an IMAP literal or a whole base64url token of a fetched body that the host received in the same call. No plugin world uses it yet.
- The lander (`suzatary_io_mail::land`) writes pulled messages into an account's declared leaves, skips a message whose canonical hash the leaf already holds, indexes once and tags the inbox leaves `+inbox`. The sync now indexes and tags through it, with the same commands and the same report line.
