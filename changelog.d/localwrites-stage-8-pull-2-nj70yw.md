### Changed

- Revealing a held number or file is now a signed read, `GET /api/held/reveal?handle=…`, answered once and never tagged, so no `ETag` stands for the value; `POST /api/held/reveal` and the `/api/act/` 405 are gone, and no page waits on an act any more. The box's record of a reveal keeps the path without the handle. A page older than this release is told to reload.
