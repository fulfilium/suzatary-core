### Fixed

- An "Always allow" rule for one part of a site no longer lets through an address that climbs out
  of that part, such as `site/path/../other`. The secretary asks you for such a page instead.
