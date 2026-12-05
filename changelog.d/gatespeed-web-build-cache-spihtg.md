### Changed
- **The merge gate keeps `build-web` and `nix-web` by the content of the modules the bundle loads.**
  Like the web tests and scenes, the two steps read `web/` and the wasm modules and the wire that
  `web-inputs` makes, by content, and no source under `app/`. A Rust change that leaves those
  outputs equal runs neither step; a moved output, a change to a script that builds the bundle, or
  an output the gate cannot name runs both.
