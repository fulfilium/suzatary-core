### Fixed
- A store with no effects in force, such as one migrated by `todos migrate-links`, prices every open todo in the app, in `todos open`, `todos replay` and on every page, as the Prodrome's own list does. A linked todo no longer reads "Moves no situation"; a store that still holds effects reads as before.
