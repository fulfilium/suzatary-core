### Fixed

- Reload brings the version the box serves when you press it. The browser could drop the new version's
  turn to take over when the page asked for something at the same moment, and the old one stayed in charge
  of the page. And when two versions came one after the other, Reload went looking for the first, which was
  gone, and opened the old one. A device gets this mend with the first reload after it is on this version.
