### Changed
- **A `[[plugins]]` table pins the bundle it runs by digest.** It names where the bundle comes from,
  `from = "release:<bundle>"` (a bundle this repository's release ships), `"plugins:<commit>"` (the
  public plugins repository at a commit, fetched from the binary cache) or `"data:<path>"` (a
  bundle committed in the data repository). It also names the sha256 of the component and of the
  schema (`component = "sha256:…"`, `schema = "sha256:…"`) in place of their paths. Every sync
  refuses bytes of another digest. `.#plugin-check` prints both digests. **An instance must be
  rewritten in the deploy that brings this**: pass the new table with `scripts/deploy.sh <rev>
  --instance <file>`.
- **A deploy admits every plugin's bundle before it moves any unit.** It fetches the public
  repository's bundles from the binary cache (`scripts/plugin-bundles.sh`), and the new binary's
  `suzatary plugin admit` holds each bundle to the digests its table pins and to the host's laws
  over the bundle's tapes. A bundle it refuses moves nothing.
- `.#suzatary-plugins` holds one directory per bundle (`ics/`), and the data push stages the data
  repository's `plugins/`.
