### Fixed
- Two writers to one secret store, in different processes (the server, a CLI command, a terminal), no longer lose a write: every call takes a lock file beside the store's spec file, shared for a read and exclusive for a write, and waits for it at most the call's timeout.
