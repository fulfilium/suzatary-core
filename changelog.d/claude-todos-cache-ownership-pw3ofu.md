### Fixed
- A tab whose chain still waited for objects could throw "null pointer passed to rust" on its next reading: the cached reading was freed before its successor was made, and freed again when that failed. A reading is now freed only once its successor exists.
