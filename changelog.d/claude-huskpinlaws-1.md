### Changed
- A store with no record of its heads, as a fresh clone is, is read once on its first read, where it was read twice: one listing and one stat of each object less. On a store of 1,500 objects that is a third fewer file-system calls and about 4 ms of 21.
