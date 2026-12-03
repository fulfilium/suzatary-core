### Changed

- The lines' content fetch is decided by one machine in Rust with no IO (`replica::fetch` in the store crate): which names are read from the device, which go to the box in which answer, and when each waiting read is settled. `content.ts` only performs its effects. The bounds of one content answer come from the API crate, so the page no longer keeps its own copy of them.

### Fixed

- A name the progress bar was told is asked of the box, then found on the device by a later read, is now said to have come; before, its bytes stayed counted as asked.
- A raised bound of answers out takes effect at the next event of any kind, not only at the next answer.
