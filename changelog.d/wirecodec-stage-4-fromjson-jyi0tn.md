### Changed
- **A page reads its flags and its inputs by the same reader as its answers.** The views module
  no longer parses a flag, an input or a reply into a generic value first. This removes the
  generated reader of each flags type and of each envelope, so the views module is smaller and
  starts faster. A page's flags must now name every field of its type, a nullable one included,
  as the painter has always written them.
