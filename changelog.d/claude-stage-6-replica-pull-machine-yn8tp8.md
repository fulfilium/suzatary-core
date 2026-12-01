### Changed
- Every store's pull on a device is one machine in the store library (`replica::pull`), with no IO: the worker reports each event and performs each effect. `replicasync.ts` is the one host for the stores, the chains and the lines; `linesync.ts` keeps only the lines' own work, and `web/src/prodrome/pieces.ts` is deleted.
- An answer from the box that does not read on the device is said once and asked again only when the box moves, the copy is reset or the page loads again; it was asked again every minute.
- A move of a store the device did not keep is said and the pull goes on; for the stores of objects it cut the pull.
- Every store reads another tab's appends when that tab wakes it; only the lines did.
- A pull's answer that is not JSON at all offers a reload, as an answer of the wrong shape did; it was retried after a wait without a word.
