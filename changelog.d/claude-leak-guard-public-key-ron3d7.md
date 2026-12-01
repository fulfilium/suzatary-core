### Added
- `suzatary leaks scan-report` reads the secret scanner's report and admits a `generic-api-key` finding only where it is the `key` field of a whole `Signed(object, key, signature)` literal, a public key. It counts the keys it admits and names none. The leak guard's script calls it in a later change.
