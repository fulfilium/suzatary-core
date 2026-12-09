### Removed
- **The Microsoft token-store path is gone.** A Microsoft account is a plugin account only: its mail, sends, idle, junk sweep, older search and sign-in run under the grants of its `[[plugins]]` table. `Sync::MsImap`, `Authority`, the token store's transport, the built-in IMAP dial and puller, `suzatary mail backfill` and the Microsoft mail template are deleted; `suzatary mail move-grants` still reads the old token files. A tapped calendar event is still written through Graph, signed in with the table's calendar grant.

### Changed
- A bundle's account setup may list the folders an account keeps by the option it chose (`[setup.kept]`), so a plugin account has its sent folder.
- The first-account questions of `suzatary init` offer Gmail and Proton; a Microsoft account is connected from Settings.
