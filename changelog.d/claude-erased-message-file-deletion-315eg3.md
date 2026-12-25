### Fixed

- Erasing a message now also deletes the file that was sent with it, and the copy that the secretary read. A file that another message still holds stays until that one is erased too, and a file that is waiting to be sent stays. The question before an erasure says what the box cannot delete: a file kept private in Drive, the answers and remembered facts that repeat the words, and what Anthropic keeps of the requests.
- An email card whose attached file was erased sends nothing and says why.

### Added

- `suzatary secretary migrate-files` names the files whose every message was erased before this release, and deletes them with `--apply`. Run it once, right after the deploy: until then, erasing a message sent before this release keeps its file.
- When only a page behind your sign-in has the answer, the secretary looks in your mail, files and calendar first, and then asks once for a screenshot or a PDF of that page. It never asks for a password or a code, and it never gives a link to the page.
