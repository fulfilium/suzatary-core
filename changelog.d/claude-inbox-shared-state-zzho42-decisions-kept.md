### Changed
- The Inbox opens sooner on a device with many todos: a chain's decisions are read again only when the box answered with
  a new reading of that chain, and no longer each time any todo store on the device moves. In a test on made-up data on a
  slow device (1,200 todos) the first card came after a median 9.5 s where it took 11.2 s, and on a second opening after
  8.4 s where it took 9.3 s.
