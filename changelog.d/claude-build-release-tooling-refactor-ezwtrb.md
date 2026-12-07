### Changed

- `scripts/train.sh` runs core's settings (`core-settings`) and the signature adoption (`adopt-signatures`), and publication.yml runs the cache measure (`cache-unserved`) from the flake's `suzatary-tooling`, as typed code in `app/tooling`; `scripts/core-settings.sh`, `scripts/cache-unserved.sh` and `scripts/adopt-signatures.sh` are gone. A red nightly gate files its todo from the same program, with no child `train.sh`.
- `train table read`, `train failing`, `train locked` and `train live --ruleset` are gone, with the shell that called them.
