### Changed
- **A todo chain is pulled as a skeleton, and its objects' words are fetched by name.** The box
  serves `GET /api/<chain>/skeleton`: each object's name, parents, size and header (the todo, the
  instant, the actor, and which register the event writes). The tab fetches the literals from
  `…/content` into the device's content rows, the structure and each register's frontier first,
  and a reading of a chain answers only when the core holds every literal a fold reads, never a
  reading of part. A chain the box cannot be asked the rest of is read as a failure; the others
  still read.
- **The lines, the inbox and the chains share one fetch loop and one claim on the content rows.**
  The chains join the one sweep of the device's content, which waits until the chains served are
  named and every store has heard the box.
- **A device holding a chain in the earlier form loses no act.** The earlier copy is kept aside
  whole. Every write it holds that the box has not taken, and every one the box refused, is
  carried with its answer into the new form and kept on the device first. The exchange posts them;
  the earlier copy is let go once none of them waits to be posted. Its rows are pulled again as a
  skeleton. `GET /api/<chain>/objects` stays, with the inbox's and the stores', until stage 6.
