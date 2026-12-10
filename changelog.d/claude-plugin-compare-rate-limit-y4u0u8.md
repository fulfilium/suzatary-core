### Changed
- `suzatary plugin compare` asks again after a failed call, as the next sync tick would: it waits 60 seconds, keeps the cursor and prints one line to stderr, and it ends with the last failure after 5 failed calls in a row. A larger account that a provider's rate limit stopped partway can now be compared.
