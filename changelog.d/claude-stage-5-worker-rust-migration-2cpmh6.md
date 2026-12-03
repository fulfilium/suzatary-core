### Changed

- The sync bars' rules are now the core's: how many bytes a pull brings and how many came, what a fetch has asked for and settled, and the sentence of each bar (`Syncing the inbox · 2 of 40 KB`). The worker keeps each store's sync in the core and tells the page the lines to draw. A pull whose last piece leaves nothing lacking now hides its bar at that piece, not at the next message.
- The sentences of what this device left out are now the core's: the line over the joined readings, and the words of a copy that is behind, does not read, or is partly kept aside. A reader tells the cause, and the core finds the words and whether a reset cures it.
- The live line's heads (`live — heads 3f09bafc200d…, 2 more`) are worded by the views module.
