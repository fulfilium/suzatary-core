### Changed
- **The secretary is one stream.** Every new round goes to the default
  conversation. The New topic page and button are gone, and so are the
  `secretary topics carry` and `secretary topics backfill` verbs, whose work is
  done on this deployment. A page from before this change is refused with 426
  (`CLIENT_MIN` is 18).
- **A topic write made offline survives a new epoch of the topic stores.** A tab
  keeps each topic write until the box holds its events. When a store starts
  over, the tab lets those events go and plans each write again over the new
  reading, in the order it was made.
