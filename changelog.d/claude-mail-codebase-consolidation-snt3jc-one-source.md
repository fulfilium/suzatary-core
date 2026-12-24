### Changed

- A search of older mail no longer answers `too_large`.
  The number was always 0, so the secretary reads one field fewer.

### Removed

- The box's own IMAP pull, which no command ran.
  `mbsync` and the mail plugins bring the mail, as before.
- The box's own Google calendar listing and naming, which the calendar plugin replaced.
