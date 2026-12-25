# suzatary-skeleton

A device's replica of a store the box serves as a skeleton, and the wire that carries it. Nothing
here names a Suzatary store: a store gives its header.

## Use

- `skeleton_wire!` declares a store's node and payload (`GET …/skeleton`) from its header type.
  `node::parts` makes the node of one object, and `wire::Frontier` and `wire::Heads` are what
  every piece carries.
- `replica::Skeleton<H>` is the replica: pieces joined, landed whole, kept as a snapshot and as
  frames (`replica::frame`, `replica::unframe`). `H` is a `replica::Header`: what a fold of the
  store reads of an object without its literal.
- `prints::Prints` holds the literals fetched by name, each admitted against its name by the
  caller. A reading of the store is made of every literal a fold reads, or it waits for them.

## Depends on

`suzatary-store` and the Prodrome's `prodrome-data`.

## Develop

`cargo test -p suzatary-skeleton`.
