### Fixed

- A page's content fetch no longer resolves while the reader still lacks a name that a prefetch was reading or asking the box for. The fetch machine now reads such a name from the device again in the page's lane, which hands it to the reader, and settles the page's wait only then.
