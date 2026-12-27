### Fixed
- A todo opened just after the page loads no longer says that a trusted device may not write. Until the device has
  read whom the box trusts, the page shows Done as it does on a writing device, and the box judges the change.
- The notice and the Done button change as soon as the device knows its standing. They could wait behind
  "1 update, Show" while a row was open. A new device sees the notice once its first sync is whole.
