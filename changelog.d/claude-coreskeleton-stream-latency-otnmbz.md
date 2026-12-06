### Changed
- **The stream's first answer waits for less.** The worker ends a task after it starts each question, so a later question's decode no longer delays the lines' restore; the lines' log is read from the device while the core loads; and the stream's blocks are stamped as used after they are read, not before the answer.
