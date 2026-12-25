### Fixed

- The measuring job counts whole gates alone. The short run of a draft pull request no longer counts as a fast green gate, and no longer turns a later red into one that no change made. Runs that started before this release have no mark and are still counted, until they leave the measured window.
