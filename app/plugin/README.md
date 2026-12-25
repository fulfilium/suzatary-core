# suzatary-plugin

The plugin host. It runs a WebAssembly component of `app/wit/plugin.wit`'s `source`, `mailbox` or
`sink` world with its grant, lands the mail a `mailbox` returns, and sends the requests a `sink`
renders for an object, once.

## Use

- `Host::new` holds one wasmtime engine and a linker for each world; `Host::load` loads a `source`
  and `Host::load_mailbox` a `mailbox`. Both refuse a component built against a contract version
  outside the 0.x line the host links (`LoadError::Contract`; `CONTRACT`, 0.8.1, any 0.8.x loads)
  or one that imports a
  WASI filesystem or sockets.
- `MailSource::pull(effects, opens, ask, cursor)` runs a mailbox. `opens` (`imap::Opens`) is the
  one way `imap.open(grant)` makes a session. The answer is a `Pulled`, and `Pulled::admit(account)`
  is the only way to a `land::Batch`: it holds every message to the provenance law and every leaf
  to the account's declared ones, and releases the cursor only then.
- `land::land` writes batches and indexes once. `land::Folder` lists and creates a maildir leaf,
  and its one writer, `Leaf`, writes only bytes the call's `Received` holds.
- Each call runs in a fresh store under a `Budget` of time and memory. `fetch` crosses
  `suzatary_services::plugin::Request::admit`, and a credential is resolved by name inside the host.
  A request carries headers the manifest declares and may name a grant: the host signs in
  with the grant's flow (`DeviceCode`, `AuthCode`, `JwtBearer`), once per call, and sends the token
  as `Authorization` to a URL the grant reaches. When the token endpoint returns a new refresh
  token, the host writes it back under the grant's own name (`Keeps`, `Rotated`); a plugin never
  sees it.
  An authorization-code sign-in asks for only the parts its plugin's use needs, and is refused
  (`GrantLacksParts`) when the kept grant does not hold one of them.
  A sign-in that has ended is refused as `SignInNeeded`, and a mailbox run it stops is
  `RunError::SignIn`: only the owner signing in again ends either.
- `Sink::prepare(effects, object)` renders an `Object` and admits every request or none.
  `Prepared::perform(effects, ledger)` signs in with each grant (a failure takes no claim), claims
  the object in the `Ledger` (`Dir`: one file for each claim) and sends the requests once.
- `Run` and `Synced` describe a call's result; `RunError` gives the reason a call stopped.
- A `Tape` is a `World` for its trial and one for each scripted `Step`: the network, the secret
  store, the wall clock and, for a mailbox, its folders, each step's world being the tape's with
  every change up to it. A `Trial` runs a source over the first and holds it to each `Law` in
  order; `suzatary plugin check` is its user. The grammar is in the module doc of `tape.rs`.
- `imap::Session` is the read-only IMAP session: `list`, `examine`, `search`, `fetch_peek`, `idle`.
  `imap::Endpoint::connect` refuses an address outside the declared `Reach` and a certificate
  that is not the declared `Pin` before the greeting. It signs in with a `Credential`, a
  password or a bearer, and `credential(grant)` is the one reading of a grant's stored value into
  one. The feature `scripted`
  gives `imap::scripted`, the scripted server.

## Where a connector lives

A connector for anyone belongs in the public repository `suzatary-plugins`, and one for a single
deployment in that deployment's data repository, under `plugins/`. This repository holds the host,
the worlds, the protocols the host speaks and the admission check. The calendar, `app/plugin-ics`,
is the one connector still here; add no other.

## Depends on

`suzatary-base`, `suzatary-health`, `suzatary-mail`, `suzatary-triage`, `suzatary-services`,
`suzatary-secretary`, `suzatary-io-access` and the Prodrome.

## Develop

`cargo test -p suzatary-plugin`; `tests/fence.rs` runs `app/plugin-fence` against every fence.
