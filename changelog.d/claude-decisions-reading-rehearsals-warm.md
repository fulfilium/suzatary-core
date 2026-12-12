### Fixed
- The page thread no longer compiles wasm functions as the stream draws when the core hands its module over late: the core worker calls `local_decisions` through its export over a fold that reaches the decode failure and drop paths of a real fold, and the rehearsal worker calls `fold_key` and `fold_until`.
