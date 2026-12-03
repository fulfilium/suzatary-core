### Fixed

- The law that the agent's `context` costs what the store holds, and not its square, counts the call's allocations and their bytes over 1,000, 2,000 and 4,000 lines instead of comparing two CPU times, so a coarse clock or a loaded machine no longer fails it.
