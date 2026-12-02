### Changed
- **A deploy compiles none of the app.** `scripts/deploy.sh` fetches the binary, the web bundle
  and the plugins from the binary cache that the release's publication run fills. When the cache
  does not hold them yet, it waits for that run (at most an hour, with a line every three
  minutes) and then fetches. A failed, missing or unfinished run stops the deploy with the run's
  address and what to do; the box never builds the app in its place. The live half's builds
  come from the cache too. Run the deploy right after `scripts/release.sh`.
