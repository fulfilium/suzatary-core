### Changed
- `release items` writes a release's spec as the mean of one completion reading per item: each item reads 0 until it is completed and 1 after, whatever its own price says. A release is an action and no longer a group. A release written before this change reads no items until `release items` is run on it again.
