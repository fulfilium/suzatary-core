### Changed
- A device's report names the build of the page that sends it, and not the build the box serves. `suzatary device list`
  shows each device's last reported build and when it reported.

### Fixed
- A row that comes back because the box refused its write stays in the list. It could go and come back once more within
  a tenth of a second.
