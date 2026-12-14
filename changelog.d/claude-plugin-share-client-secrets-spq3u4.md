### Fixed
- `suzatary plugin share-client` no longer fails with "the secret store refused PLUGIN_GMAIL_CLIENT_ID". It declared only the tables' old client names, so the bundle's names read as unset. It now declares the instance's own names and the old ones together.
