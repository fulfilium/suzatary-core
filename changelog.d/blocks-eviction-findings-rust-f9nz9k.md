### Changed
- **The rules for the device's rendered blocks are the core's.** The worker's table of Typst
  HTML, the check that the box answered a key twice differently, the rows a join writes and
  deletes, and the rows a compaction lets go are decided by `Blocks` in the browser module, and
  the TypeScript only reads and writes the device's rows. The stored rows keep their bytes.

### Fixed
- A block the box answered twice differently is no longer written back when the box answers it
  again, and is never answered from the device's row after the worker's table lets the key go.
