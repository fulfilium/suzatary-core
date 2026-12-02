### Added
- **`suzatary plugin check <bundle>` and `.#plugin-check` hold a plugin to the host's laws
  offline.** A bundle is a directory with `plugin.toml`, its component, its schema and one or more
  tapes. A tape is a plain-text record of the requests a run makes and their answers, the grant the
  run is given and the instant it is replayed at, and it stands in for the network: a request that
  is not on the tape is never sent. The check loads the component with the host's own code under
  each tape's grant and holds it to four laws: it replays, its items admit into its schema, it is
  deterministic, and it is idempotent from its own cursor. It prints an admission record with the
  contract version and the sha256 of the component and of the schema, and reads no deployment.
  The calendar plugin ships as such a bundle with one tape of invented calendars, and the gate
  checks it.

### Changed
- **A plugin built against another contract version is refused by its version.** The host reads
  the component's type before it links anything and names the version the component was built
  against and the versions the host links, instead of the linker's own words.
- **The calendar's reading schema is published with the plugin contract**, as
  `app/wit/schemas/calendar.schema`. The calendar plugin ships it as its schema, and the
  calendar reads any store whose schema has its registers.
- The plugin host's tests, the plugin sync test and the browser tests' calendar now use the fence
  plugin's `emit` mode, so they build no calendar connector.
