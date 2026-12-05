### Changed
- **The header's rules run in the views module.** The stale banner and its three sentences,
  the unsent toast's step (what is said about acts the box has not taken, once per todo and
  state, and when to step again), the live line's words, the bar and the More sheet drawn from
  the desk's destinations, and who `/api/me` says this tab is, moved from TypeScript to
  `app/pages` (`stale.rs`, `outbox.rs`, `link.rs`, `nav.rs`, `header.rs`, `login.rs`). The
  sentences keep their words. The shell keeps the DOM, the Retry act, the timer and the painter
  that draws a part only when it moved. Nothing stored on the device changes.
