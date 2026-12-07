### Changed

- The page framework's vocabulary between a page and its host (`Effect`, `Input`, `Reply`, `Sub`, `Slot`) is the crate `prosopon`, which depends on no crate of this application; `context.toml` names the framework units and the context guard refuses a dependency from one on any other unit.
