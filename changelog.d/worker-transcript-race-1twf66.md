### Fixed
- **A test of a lost round no longer fails when the conversation's task reads early.** The task
  that opens a conversation keeps reading it, so it may retry a dead holder's round before a
  tab's next question lands; the test now asserts that each answer follows its question rather
  than one fixed order.
