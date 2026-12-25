### Fixed

- Erasing a message now also deletes the file that was sent with it, and the copy that the secretary read, unless the secretary also read the same file from Drive. A file that another message or an earlier attempt still holds stays until that is erased too, and a file picked again after it was sent stays until it is sent and that message is erased. If two pages picked the same file, and one of them sent and erased it, the other asks for the file again. The question before an erasure now also names these files, a file kept private in Drive, and the answers and remembered facts that repeat the words.
- An email card whose attached file was erased sends nothing and says why.

### Added

- `suzatary secretary migrate-files` names the files whose every message was erased before this release, and deletes them with `--apply`. Run it once, right after the deploy: until then, erasing a message sent before this release keeps its file. It also names the erased files it keeps, because nothing shows that they were sent since they were last picked.
- When only a page behind your sign-in has the answer, the secretary looks in your mail, files and calendar first, and then asks once for a screenshot or a PDF of that page. It never asks for a password or a code, and it never gives a link to the page.
