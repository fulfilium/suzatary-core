### Changed
- **The pages read every answer with a smaller reader.** A page now reads the
  box's answers through the Prodrome's `FromJson`, which reads a checked tape
  of the JSON, and no longer through serde's `Deserialize`. The views module is
  about 987 KB smaller (4,882,296 to 3,895,405 bytes) and 81 KB smaller after
  brotli (846,962 to 765,634 bytes). The answers a page shows are the same.
- The Prodrome moves from `7049bdd0` to `955b7440`. This brings `prodrome-json`
  (the tape reader and `#[derive(FromJson)]`), a group of objects admitted
  whole or not at all, the one list of several stores, a check of the objects
  a DAG does not hold yet, and the digest's water marks.
- A device-code consent card is three arms of `ProposedAct` (`auth`,
  `auth_send`, `auth_calendar`) in place of one untagged arm. The JSON is the
  same.
- The typesetter's name carries the new revision, so each kept render's key
  changes once.
