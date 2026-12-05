### Changed
- **`plugin check` hosts every world a bundle uses, and a tape declares its grant.** The check reads
  the world from the component: a `sync` export runs as a `source`, a `pull` export as a
  `mailbox`. A tape may declare the grant a run is given (`reach`, `headers`, `servers` and
  `[[grants]]`, read by the code that reads an instance's `[[plugins]]` table), a `[mailbox]` (the
  user, the ask and the folders a scripted IMAP server holds) and `[[steps]]`, further runs from
  the cursor the one before left, each with the `items` it answers or the `fails` words its error
  says. A grant's token endpoint is answered by an ordinary `[[answers]]` entry. The four laws
  hold for a mailbox, with a message admitted by the provenance law in place of an item admitted by
  a schema; a new law, `steps`, holds a tape's scripted runs. Every tape that existed still reads.
  The scripted IMAP server is always built now, so the `scripted` cargo feature is gone.
