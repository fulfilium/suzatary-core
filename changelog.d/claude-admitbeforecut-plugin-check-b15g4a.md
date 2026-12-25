### Changed

- A release is not cut when a plugin that your instance pins will not load with it. The release asks
  the new app before it gives a version number, and it asks you to wait when the binary cache does not
  have that app yet.
- A deploy asks its quick questions first, so a refused store or plugin stops it as soon as the
  builds are fetched.
