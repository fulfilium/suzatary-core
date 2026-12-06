### Changed
- **The lines' skeleton is placed without a set of names when it is filled whole.** A warm load of
  the lines into an empty replica no longer collects every touched name before it places each
  line's heads and what it lacks. The hold's loop fell from a median of 183 ms to 98 ms per load of
  13,000 lines.
