### Added

- `nix run .#prosopon-example` builds the Prosopon example application (a counter, a keyed list with a field per row, a block) and serves it on `127.0.0.1:8788` with no deployment behind it; `scripts/prosopon-example.sh` does the same from a checkout. The page is `web/src/example/main.ts`, which mounts the program through `web/src/prosopon/` alone.
- `web/src/prosopon/awaited.ts`: the content a host holds for its blocks, which a block waits for. The application's `blocks.ts` uses it.
- `prosopon::verdict`: what a host does with each of the framework's own effects while a page is hidden or let go, generated into `prosopon.ts` as `VERDICTS`.
