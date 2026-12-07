### Changed
- **The store, signature, round and public-store tests are shorter and state the same checks.**
  `stores.rs` and `signatures.rs` now go through the scene combinator, and `public_store.rs`
  checks each command's outcome by the combinator's rows. `rounds.rs`, which starts no server,
  shares its steps between tests. The combinator gained a rooted, signing box, signed and unsigned
  posts and reads, a reply's raw text and headers, and the two outcomes of a command. No product
  code changed.
