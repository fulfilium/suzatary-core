### Fixed
- The live half's pages scene prints the box's time per route. The server logged only signed requests, and a page's reads are not signed, so no "box requests" line came out. With `suzatary::requests` at debug it now logs every request, read or signed.
