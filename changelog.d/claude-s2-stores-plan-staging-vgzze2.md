### Added
- `suzatary todos open --objective <ref>` prices the actions of every store the deployment reads under one todo, `todo:<chain>/<id>` or `todo:+<genesis>/<id>`. Each row also shows its price under the root of its own store, `(own root 63.05%)`, and `--json` carries both as `reading` and `own_root`. A row whose store the objective does not reach reads "outside this objective" and stands last.

### Changed
- The price of a store's actions is one function over the set of stores and an objective; the list without `--objective` calls it with each store's own root.
