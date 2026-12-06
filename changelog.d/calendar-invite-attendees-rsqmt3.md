### Added
- **The secretary can propose a calendar invite.** A Google `calendar_event` act takes `attendees`.
  The card lists them before the tap; the tap adds a Google Meet link and sends the invitations
  from the owner's Google account. An event without attendees is written as before, and a stored
  act without them reads unchanged. A Microsoft event takes no attendees.
