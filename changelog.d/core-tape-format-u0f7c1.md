### Added
- **A tape scripts a world that changes between runs.** A `[[steps]]` entry may carry
  `[[steps.answers]]` (a URL answered anew), `[[steps.folders]]` (a mailbox folder replaced under a
  new `uidvalidity`) and `[[steps.arrivals]]` (mail that arrives), and may say `window = N`, a bound
  on what the run answers. A message may carry its `uid` and `date`. At the top, `fails = "words"`
  says the first run fails, as a lapsed grant makes it, and `fixpoint = "last"` says the first
  listing stops part-way, so the idempotent law is asked after the last step.

### Changed
- **The scripted IMAP server answers a search by its keys.** `SINCE`, `BEFORE`, `FROM`, `TO`,
  `SUBJECT` and `BODY` match as RFC 9051 reads them, and a tape's mailbox no longer answers every
  message to every search.
