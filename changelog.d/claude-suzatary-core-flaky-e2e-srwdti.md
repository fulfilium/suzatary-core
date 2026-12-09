### Fixed
- A new build's worker takes over after Chromium drops the takeover. Chromium drops it when the old worker is asked for a file as it stops, which the page's own workers do at any time, and it does not try again by itself. The old worker now asks the new one to take over each time it has been left alone for a moment.
