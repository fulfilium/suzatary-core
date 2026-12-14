### Fixed
- A server started with `--no-noticing` now files no card of its own by any path. Before, only the hourly filing was skipped, so the patch sweep, a tap, a sign-in and an instance-file change still filed cards on the copy, and the live smoke's page check read one of them half filed. The patch sweep also closes no card on such a server.
