### Changed

- Settings names each connection by what it does for you, such as "Your Work calendar" or
  "Notifications on your phone", in words the plugin gives itself (`does` in its `plugin.toml`).
  A plugin that gives none is "Reading from …" or "Sending through …" and its name. A stored key
  is "the key of" those words.

### Fixed

- The record of how each connection is doing no longer keeps entries of plugins, links and
  devices that were removed: the timer that syncs the plugins deletes them.
