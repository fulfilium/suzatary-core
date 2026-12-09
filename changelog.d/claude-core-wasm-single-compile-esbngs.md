### Changed
- The page no longer compiles a second copy of the core's WebAssembly module. The core's worker compiles it once and hands it to the page, which makes its own core from it, so a warm first draw is about 0.3 s sooner on a slow device.
