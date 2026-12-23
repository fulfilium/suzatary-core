### Changed

- A held chain is read once for each version of its store: the todo list and the set of chains
  take the reading that the store already keeps, so the first card of a page takes less work.
