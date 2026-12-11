### Changed
- A push to a phone or an ntfy topic is performed through the `fcm` and `ntfy` sink plugins, and the host keeps a claim for each object it sends, so a retried push is not sent twice. The instance needs a `[[plugins]]` table for each sink it uses.
### Removed
- The host's own ntfy and Firebase code.
