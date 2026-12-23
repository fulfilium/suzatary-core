### Changed

- A post to a chain and a post to a store are read, ordered and checked by the
  same code, against the history that the box already holds. The box no longer
  builds a second copy of that history to look for faults in a post.
