### Added
- **A plugin bundle declares its setup in its manifest, under `[setup]`.** The setup names a
  group, a title, the origins its first table allows, one `label` parameter and one `secret`
  step with the words its card shows. The host parses it once and refuses, by name: an unknown
  key, a group outside the closed list, a secret outside the plugin's `PLUGIN_<NAME>_` names,
  a text over 2 KiB, and a step kind, parameter kind or `send` purpose that is not hosted yet.

### Changed
- **Settings offers the calendar because the release ships its bundle.** The calendar's
  Connect card, its secret card and its connection read their words from
  `app/plugin-ics/plugin.toml`, and the host keeps no calendar template of its own. The cards
  read as before. The box now also draws a removal's and a grant's card for the tab. The tab's
  inbox list, which does not hold the release yet, names a calendar's Connect card "the Work
  link" instead of "your Work calendar".
