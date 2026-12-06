### Added
- **One sign-in to an account serves every bundle that reads it.** A `[[plugins.grants]]` table
  with no `flow` names a grant another plugin of the instance declares, and uses its sign-in for
  its own purpose, places and parts.

### Changed
- **An authorization-code grant names the `parts` it needs.** A sign-in asks the provider for only
  those parts, and fails with "sign in again" when the kept grant lacks one.
