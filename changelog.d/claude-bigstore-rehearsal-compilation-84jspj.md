### Fixed
- The page thread no longer compiles the core's `local_decisions` while a page draws. The core's worker runs it once on an embedded fold before it hands the compiled module to the page.
