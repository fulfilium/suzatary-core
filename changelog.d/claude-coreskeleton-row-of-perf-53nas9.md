### Changed
- **A load of the lines' snapshot clones fewer names.** A replica holds its nodes in a vector sorted
  by name, so building one clones no name, and each distinct name and key of the lines' snapshot is
  parsed once and cloned after. A native load of 20,000 lines fell from 56.9 to 46.4 ms; the
  browser scene's `row_of` did not change within its spread.
