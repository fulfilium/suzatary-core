### Changed
- **The stop test that writes a question with no nudge no longer races the conversation's task.**
  The task `open` starts could read the conversation after the test's write and answer the
  question, so the stop was refused with "nothing here is being answered". The test now waits
  until that task has left the table, and `secretary.rs` shares the same wait. No product code
  changed.
