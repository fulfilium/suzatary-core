### Changed

- Asking to replace a stored secret in Settings is now an ask the device writes and the box answers, as a build is: the box files the card to type the new value in, and `POST /api/secretary/replace/<handle>` is gone. The page no longer waits for the box to file the card, and says that the card comes to the line. A page older than this release is told to reload.
