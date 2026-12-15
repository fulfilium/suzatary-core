### Changed
- The e2e fixture generates todos on any chain it serves (`--todos <chain>=<count>`), and `scripts/web-e2e.sh` takes `SUZATARY_E2E_TODOS_UPKEEP`, so the first-load bench can read an Inbox over a second chain of the live size.
