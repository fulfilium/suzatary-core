### Changed
- The typesetter's name is now made from typst's version and a hash of the sources of the Prodrome's `prodrome-typst-wasm`, not from the Prodrome's revision, so a pin that leaves typst-wasm as it was renders no block again. Every kept rendered block is keyed once under the new name.
