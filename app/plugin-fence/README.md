# suzatary-plugin-fence

A hostile source plugin, used by `app/plugin/tests/fence.rs`: each call tries one attack on the
plugin host's fences. Its `emit` mode stands in for a connector in the CLI's `tests/plugin.rs`
and the web end-to-end calendar fixtures. The deployed app never loads it.

## Use

The cursor names the mode and its argument (`<mode> <argument>`). With no cursor the mode is
`emit`: each lent credential's body is the items, one per line, and the cursor it returns is
`emit` again. With the `escapee` feature it targets a world that also imports a filesystem and
a network, which the host must refuse to load.

## Depends on

`wit-bindgen` alone.

## Develop

The flake builds the components (`.#suzatary-plugin-fence`) beside the calendar's reading
schema, so its output stands in for a calendar bundle; the workspace only lints the library.
