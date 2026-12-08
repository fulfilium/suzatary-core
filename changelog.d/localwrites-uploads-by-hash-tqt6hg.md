### Changed

- A file picked in the secretary's composer is put as its bytes, under the name its SHA-256 gives it (`PUT /api/uploads/<sha256>`), instead of being posted as base64 text. The box refuses bytes that do not hash to the name, keeps the same file once however often it is put, and a line naming a file the box does not hold yet waits and is taken once the file arrives, where it used to be refused for good. `POST /api/secretary/attachments` is gone, and a page older than this release is told to reload.
