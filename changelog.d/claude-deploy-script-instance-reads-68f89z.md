### Fixed

- `scripts/deploy.sh <rev> --instance <file>` now reads the carried instance in every check before it commits it. The ignores check and the app address were read from the served instance, so a deploy whose instance has a new form (the plugin table of 2.1.323) stopped with `missing field 'from'` and moved nothing.
