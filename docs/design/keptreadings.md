# Kept readings

A kept reading means exactly what the reading means; keeping it is only how it runs. Two shapes
hold that, and a reading that a person waits for takes one of them.

## Keyed by what was read: `suzatary_base::table::Table`

A `Table` tabulates a pure function in memory. The key is content: the function's name, and the
name of everything the function reads (a store's heads by `suzatary_store::store::Version`, a
text, a set of files as they stood). When what was read changes, the key changes, so nothing is
marked stale and no call has to remember to. A key that is given two values is a finding, and the
table computes again. Its one law is that an answer from the table is the answer computed again,
whatever was asked, forgotten or dropped before.

A `Table` drops the key used longest ago, or keeps every key until the caller retains some
(`Keep`). Words that an erasure empties are not in any head, so their holder retains its keys or is
emptied when a word goes (`secretary::digest::Kept`).

## Owned by what was read: a lazy part of an immutable value

A chain's readings (`suzatary_signatures::chain_set::Readings`) own the chain's objects and its
policy, and compute each reading when first asked. There is no key, because no function takes the
reading and the objects apart.

- A fold reads only the events dated at or before its instant, so its answer is one value on each
  stretch between two event dates. `Readings` holds one slot for each stretch.
- The end of a stretch is the date of the next event. A reading of several chains holds until the
  earliest of their ends (`NextChange::sooner`).
- An append makes a new value. It shares the objects and none of the readings: every stretch it
  leaves alone is in the past, where no request asks. A `Table` over the dated events would share
  them, at the price of a name for each stretch, so the chain's readings do not use one.
- Prices, links and next changes also read the instant inside a stretch, so they are computed for
  each request.

`Stretches` moves to the Prodrome beside its `Linked::stretch` when a second reader needs it.

## Not a kept reading

An answer kept for a length of time (`Remembering` in the server's gate, a GitHub token) has no key
that names what it read: the source cannot be asked whether it moved. It says how old it may be,
and it is a different idea.
