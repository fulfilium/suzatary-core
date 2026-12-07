### Fixed
- **A Google calendar with long event descriptions syncs again.** The events request now asks
  Google only for the fields the reader decodes, so the answer's size depends on the number of
  events and not on their descriptions or attachments. Before, one page of whole events passed
  the 1 MiB limit on an answer and every sync failed.
