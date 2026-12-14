### Removed
- The box no longer answers 426 to a request for the `conversations` store, which the lines replaced. A tab no longer reads a draft kept as a plain string, a rendered-block row that records no sealed words, the acts an earlier build kept in a chain's row, or an earlier build's copy of a store or chain; a browser that still holds one ignores it, and the box gives the store again. The settings page no longer lists such copies.

### Fixed
- An act sealed just after another tab landed the box's answer fetches the objects it lacks before it is sealed, where it was refused with "waits for 1 objects not on this device yet".
