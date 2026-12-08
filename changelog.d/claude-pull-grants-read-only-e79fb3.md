### Fixed
- A table that declares a read grant and a send-only grant can now be read. A pull is lent the grants that read, so the mail plugin no longer refuses with "expected the one grant to read"; the send grant stays the host's, for submission.
