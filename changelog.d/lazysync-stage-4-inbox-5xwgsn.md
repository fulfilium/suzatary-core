### Changed
- **The inbox is pulled as a skeleton, and a card's words are fetched by name.** The box serves
  `GET /api/stores/inbox/skeleton`: each inbox object's name, parents, size and header (its
  proposal, and for a response its phase). The tab fetches the literals it reads from
  `…/inbox/content` into the device's content rows, the open proposals' first, and a reading of
  the inbox answers only when it holds every literal a fold of it reads, never a reading of part.
  The inbox's content rows are kept and dropped with the lines' by one sweep, once both stores
  have heard the box.
- **A device holding the inbox as whole objects reads it again once.** The inbox's stored form is
  new. A copy of the earlier form is kept aside on the device, not read and not dropped, and the
  inbox is pulled as a skeleton from nothing. `GET /api/stores/inbox/objects` stays, for the
  box's own tests, until the chains move.
