# suzatary-plugin

The plugin host. It runs a WebAssembly component of `app/wit/plugin.wit`'s `source` world with
its grant.

## Use

- `Host::new` holds one wasmtime engine and linker; `Host::load` loads a component and refuses
  one built against another contract version (`LoadError::Contract`) or one that imports a WASI
  filesystem or sockets.
- Each call runs in a fresh store under a `Budget` of time and memory. `fetch` crosses
  `suzatary_services::plugin::Target::admit`, and a credential is resolved by name inside the host.
- `Run` and `Synced` describe a call's result; `RunError` says why a call stopped.
- A `Tape` is the network, the secret store and the wall clock of a replayed run. A `Trial` runs a
  source over one and holds it to each `Law` in order; `suzatary plugin check` is its user.
- `imap::Session` is the read-only IMAP session: `list`, `examine`, `search`, `fetch_peek`, `idle`.
  `imap::Endpoint::connect` refuses an address outside the declared `Reach` and a certificate
  that is not the declared `Pin` before the greeting. `imap::Marking` adds the routine pull's
  one write, `\Seen`. The feature `scripted` gives `imap::scripted`, the scripted server.

## Depends on

`suzatary-base`, `suzatary-health`, `suzatary-mail`, `suzatary-triage`, `suzatary-services`,
`suzatary-secretary`, `suzatary-io-access` and the Prodrome.

## Develop

`cargo test -p suzatary-plugin`; `tests/fence.rs` runs `app/plugin-fence` against every fence.
