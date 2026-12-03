### Changed

- The Typst editor's rules are one Rust step (`app/pages/src/editor.rs`): it takes what the textarea and the worker say and returns what to draw and what to ask. The TypeScript keeps the textarea, the worker and the two-second guard.

### Fixed

- A completion taken from the editor's menu now reaches the page's text at once, not only at the next keystroke.
