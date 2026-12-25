### Fixed

- Reload always brings the new version. The browser could drop the new version's turn to take over when
  the page asked for something at the same moment, and the page then stayed on the old one until it was
  loaded again.
