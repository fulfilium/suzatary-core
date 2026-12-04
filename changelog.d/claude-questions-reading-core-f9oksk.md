### Changed
- **The worker's reading session takes its rules from the core.** Three rules that
  `questions.ts` decided now run in `app/wasm`: which chains moved since the reading set
  was last named (`Session`), the conversations list's fetch-and-read-again loop (`Relist`),
  and what a conversation asked for by name is when the device does not hold it yet (`seek`).
  A window also asks the core which of the box's cards the page already holds. The worker
  still holds the transport, and nothing stored on the device changes.
