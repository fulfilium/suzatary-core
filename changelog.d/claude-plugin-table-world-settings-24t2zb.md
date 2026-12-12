### Fixed
- The 15-minute `plugin sync` runs only the tables whose bundle is a source. The push sinks `ntfy` and `fcm` and the calendar insert tables are no longer loaded as sources, so the timer unit stops failing on them; `plugin sync <name>` refuses a sink and a mail reader by name.
- A sink's Settings line reads its last delivery, which the sink path now records under `plugin:<name>`. A mail reader's table is drawn by its account in the Mail group alone, not as a line that nothing checks.
