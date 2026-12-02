# suzatary-plugin-ics

The reference calendar plugin: a `source` component that reads each calendar's secret iCal
link through the host and emits one event of the calendar's reading schema
(`app/wit/schemas/calendar.schema`) per occurrence in a window around today.

## Use

The host loads it as a component; the binary's `suzatary plugin sync` runs it. The manifest
declares each calendar as a credential (`PLUGIN_ICS_*`), so the link never enters the plugin's
memory. `item` is the event it emits, and `sync` the pure step from a feed to items.

## Depends on

The Prodrome, and `wit-bindgen` for the component glue in `guest`.

## Develop

`cargo test -p suzatary-plugin-ics` tests the plain Rust natively. The flake builds the bundle,
`.#suzatary-plugins`: `plugin.toml`, `ics.wasm`, the schema and `tapes/`. `nix run .#plugin-check --
<that output>` holds it to the host's laws over its tapes.
