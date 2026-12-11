### Fixed
- The bigstore rehearsal scene empties the browser cache before it loads, keeping the device's store, so its page compiles its own views module as a first visit does. It failed at random when an earlier scene's compiled module was handed to it.
