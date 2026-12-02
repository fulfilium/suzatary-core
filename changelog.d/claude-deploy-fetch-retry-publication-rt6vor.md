### Fixed
- **A deploy whose publication run succeeded fetches the release, though nix remembers the miss.**
  The nix-daemon keeps the first fetch's miss for its `narinfo-cache-negative-ttl`, and an
  untrusted user cannot lower that per fetch. The deploy now fetches again every 20 s for at most
  300 s, and past that it names the bound and the host's TTL. The option it passed for this had
  no effect and is removed. A host should set `nix.settings.narinfo-cache-negative-ttl` to 60.
