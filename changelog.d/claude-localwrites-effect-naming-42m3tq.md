### Changed

- Each effect a tapped card performs is named by its proposal: a sent message's `Message-ID`, a
  calendar event's id (Google) or `transactionId` (Microsoft), a patch's branch and a coding
  session's link. The same proposal performed again names the same effect.
- A Google Calendar insert of an id the calendar already holds is an outcome that names the event,
  and adds nothing again.
- `suzatary send` names its message by its own instant and process, as before.
