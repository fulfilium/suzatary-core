### Changed
- The box answers a todo chain's fold without reading the chain again: a reading is kept for every instant between two events of the chain, so a request at the time now reuses it. On a store of 2000 todos with 20 rewrites each, the Inbox draws in 1.1 s instead of 15.8 s.
