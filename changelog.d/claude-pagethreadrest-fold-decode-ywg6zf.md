### Changed
- **The worker fetches and checks the box's fold.** The page no longer runs the fold's decoder: the worker answers the box's own text once it has accepted its shape, and the page parses it once.
- **The worker opens the stores' event stream.** The page no longer decodes a frame of `/api/stores/events`: the worker reads it and says a store's name and whether its heads moved.
