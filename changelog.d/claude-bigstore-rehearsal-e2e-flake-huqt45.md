### Fixed
- The bigstore rehearsal scene forgets the origin's HTTP cache and shell cache before it loads, so its page compiles its own views module as a first visit does. It failed at random when an earlier scene's compiled module was handed to it.
