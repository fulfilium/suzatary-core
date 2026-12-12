### Changed
- The weather plugin is the only writer of the weather: `suzatary plugin sync` no longer fetches wttr.in, and the outbound list no longer names it. `suzatary weather` reads the stores of the declared plugins, as before.
- The calendar's reading folds the events a store's registers hold, through the same `frontier` function the weather reading uses.
