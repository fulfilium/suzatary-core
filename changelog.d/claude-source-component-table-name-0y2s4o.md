### Added
- Plugin contract 0.8. A `source`'s `sync` is told the name of the table it runs as, so one component can name its calendars `PLUGIN_<TABLE>_…` for each of several tables, as the host demands of an item's actor and calendar. The host links 0.4 to 0.8; `mailbox` and `sink` are unchanged at 0.8. `plugin check` passes the name the tape's manifest declares, so tapes stay valid.
