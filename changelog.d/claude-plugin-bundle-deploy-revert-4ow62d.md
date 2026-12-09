### Fixed
- A deploy whose instance names a bundle of the plugins repository can finish: the bundles fetched for admission are rooted under `admit-`, so the deploy's own builds match the roots run's and the deploy is no longer reverted.
