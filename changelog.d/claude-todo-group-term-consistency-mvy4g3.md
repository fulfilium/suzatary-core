### Fixed
- A group whose last member is removed now reads as a fulfilled action (`Flat(1.0)`), and dropping it from its parent leaves the store one root. A todo written again with no term keeps the group term it had, and `todos open` and the plan both read that term.
