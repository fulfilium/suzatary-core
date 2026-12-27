### Fixed
- A mail you approved is not sent a second time when the box's stores come back from a backup: the box looks for it in
  Sent before every send, and sends only after a sync that began two minutes after the server started has read the
  account. In the first minutes after a start, an approved mail waits for that sync.
