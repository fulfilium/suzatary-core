### Fixed
- A mail you approved is not sent a second time when the box's stores come back from a backup: the box looks for it in
  Sent before every send, and sends only after a sync that began two minutes after the server started has read the whole
  account. In the first minutes after a start, an approved mail waits for that sync; an account read through a mail
  plugin waits for the first sync that brings nothing new.
- A card whose act ran is answered once and says so, also when a step after the act failed. Its outcome names that step.
