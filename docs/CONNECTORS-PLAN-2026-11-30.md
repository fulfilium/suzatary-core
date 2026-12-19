# Every connector a plugin, and the plugins outside this repository (2026-11-30)

Status: open. A design; no stage is built. It extends `docs/PLUGINS-PLAN-2026-10-02.md`, whose
§6 said a path moves "only when touching it anyway pays for the move". The maintainer has now
decided that every connector moves. The maintainer prefers that connectors live outside this
repository, "just so that we can test the separation, so it's easy for people to add their own
connectors for different parts". Connectors for anyone go in the public repository
`fulfilium/suzatary-plugins`. A connector for one deployment goes in that deployment's data
repository, under `plugins/` (PLUGINS-PLAN stage 5). Suzatary keeps the host, the worlds (WIT),
the protocols the host speaks and the admission check. It keeps no connector.

Words used here:

- A **connector** is the code and the data that know one provider: its endpoints, how it signs
  in, how it names folders and what its answers look like.
- A **protocol** is what the host speaks to many providers: HTTPS, IMAP, SMTP and git. A
  protocol is not a connector.
- A **world** is a WIT world: the operations that a component may import, and the one function
  that it exports.
- A **grant** is one named authority that the host holds for a plugin: a credential, an OAuth
  grant or a password. A grant also states the places it may be sent and what it is for (read
  or send). The plugin names a grant. The host resolves the grant, and the plugin never sees its
  value.
- A **bundle** is what a deployment installs: one manifest, zero or more components (each named
  by its sha256), the schemas the components write, and a declared setup form.

## 1. Inventory

Every built-in connector today, read at `origin/master` of 2026-11-30.

| Connector | What it does | How | Credentials | What it writes | Setup (template, card) |
|---|---|---|---|---|---|
| ICS calendar (the one plugin) | reads each calendar's secret iCal link and emits occurrences 7 days back and 60 days ahead | `source` component; `fetch` GET through the host (`app/plugin-ics/src/sync.rs`, `app/plugin/src/host.rs`) | `PLUGIN_ICS_<LABEL>`, a URL whose value is the secret (`app/services/src/plugin/fetch.rs`) | cache store `cache/plugins/ics/store` at `app/plugin-ics/ics.schema` | `ICS` template, one secret step per link (`app/connect/src/connect/catalog.rs:41`) |
| Gmail through lieer (`Sync::Gmail`) | pulls the account's mail; lieer maps labels to notmuch tags | external tool `gmi sync` in the account's maildir (`app/io-mail/src/pullers.rs:125`) | lieer's own grant file in the maildir | maildir `<subdir>/`, notmuch index | `GMAIL` template, a terminal step `gmi init` (`catalog.rs:64`) |
| Gmail send (lieer grant) | sends one tapped message | Gmail API `messages.send` with a token minted from lieer's file (`app/io-mail/src/gmail.rs`, `app/io-mail/src/smtp.rs:322`) | lieer's grant (`gmail.modify`) | nothing; the sent copy comes back through the pull | as above |
| Google account (`Sync::Google`) | mail through lieer on the box's grant; calendars through the Calendar API; one event written per tap | lieer, plus HTTPS with a bearer token (`app/io-mail/src/google.rs`, `app/google/src/google/calendar.rs`) | the box's Google Cloud client (`CLIENT_ID`, `CLIENT_SECRET`) and one refresh grant per account, from an authorization code with PKCE (`app/google/src/google/flow.rs`) | maildir; the calendar's cache store as actor `google` | `GOOGLE` template: `GoogleClient` and `AuthCode` steps; `google_client` and `google_sign_in` acts (`app/inbox/src/secretary/acts.rs`), `app/cards/src/secretary/google_sign_in.rs` |
| Gmail send (box grant) | sends one tapped message | Gmail API with the box's token (`smtp.rs:340`) | the account's Google grant; its scopes decide if it may send (`app/inbox/src/secretary/sending.rs:61`) | nothing | as above |
| Older Gmail search | pulls at most 25 older messages per account for `search_older` | Gmail API search (`app/io-mail/src/older.rs`) | lieer's or the box's grant | `<subdir>/older-all-mail` | none of its own |
| Microsoft mail (`Sync::MsImap`) | pulls every declared folder and the sent folder | in-process IMAP over rustls, XOAUTH2 (`app/io-mail/src/imap.rs`, `pullers.rs`) | device-code refresh grant in the IMAP slot (`app/mail/src/mail/oauth.rs`, `app/io-mail/src/oauth.rs`, `app/mail/src/mail/slot.rs`) | maildir, one leaf per folder; state files | `MS_IMAP` template: `Consent(Imap)`, `Consent(Smtp)` steps (`catalog.rs:88`) |
| Microsoft IDLE | triggers the 5-minute timer early | IMAP IDLE (`app/mail/src/mail/idle.rs`, `suzatary mail idle`) | the IMAP grant | nothing | none |
| Microsoft junk sweep | reads the Junk folder once a month | IMAP `EXAMINE` (`app/io-mail/src/junk.rs`) | the IMAP grant | a junk leaf | none |
| Older Microsoft search | as Gmail's | IMAP `EXAMINE` and `SEARCH` (`older.rs`) | the IMAP grant | `<subdir>/older-inbox` | none |
| Microsoft send | sends one tapped message | SMTP submission with XOAUTH2 through `lettre` (`smtp.rs:53`, `app/io-mail/src/smtp/submission.rs`) | the separate SMTP-slot grant | nothing | the `Consent(Smtp)` step |
| Microsoft calendars | reads calendars; writes one event per tap | Microsoft Graph over HTTPS with a bearer token (`app/google/src/microsoft.rs`, `app/io-mail/src/graph.rs`) | a third device-code grant, the calendar slot | the calendar's cache store as actor `microsoft` | the owner's choice; no template step |
| Proton mail (`Sync::Proton`) | pulls Inbox, custom folders and Sent | external tool `mbsync` against the local Proton Bridge's IMAP on 127.0.0.1:1143 (`pullers.rs`, the data repository's `mbsyncrc`) | `PROTON_BRIDGE_PASSWORD`; the Bridge's certificate | maildir | `PROTON` template: three terminal steps (Bridge login, password, `mbsyncrc`) (`catalog.rs:100`) |
| Proton send | sends from any address the account holds | SMTP to the Bridge on 127.0.0.1:1025, written by hand (`smtp.rs:174`) | the Bridge password | nothing | as above |
| Proton Drive | lists and reads folders in `drive_allow`; writes the owner's confirmed upload to the vault | external tool, the Proton Drive CLI, a closed enum of two reads and two writes (`app/io-sources/src/drive.rs`, `app/services/src/drive.rs`) | the CLI's own session, signed in at a terminal | redacted reads to the model; vault uploads | `DRIVE_CLI` template, a terminal step (`catalog.rs:26`) |
| Web search | one search for the secretary | HTTPS GET of `html.duckduckgo.com`, its HTML read (`app/services/src/web.rs`, `app/io-sources/src/web.rs`) | none | nothing; tainted text to the model | none |
| Web fetch | one URL for the secretary | HTTPS GET over `Ureq::public_only` | none | nothing | none |
| Weather | one line for the briefing | HTTPS GET of `wttr.in` (`app/io-sources/src/weather.rs`, `app/services/src/weather.rs`) | none | nothing | none |
| ntfy | wakes the phone | HTTPS POST to `ntfy.sh` (`app/io-sources/src/notify/ntfy.rs`) | `NTFY_TOPIC` | nothing | `NTFY` template (`catalog.rs:132`) |
| FCM | wakes the phone | a service-account JWT buys a bearer, then one POST per device (`app/io-sources/src/notify/fcm.rs`) | `FCM_SERVICE_ACCOUNT_B64` | nothing | `FCM` template (`catalog.rs:148`) |
| GitHub repositories | bare mirrors read for the secretary; a patch pushed on a tap; a coding session fired | `git` subprocesses with the token in `GIT_CONFIG_*` (`app/io-sources/src/repos.rs`) | the deployment's GitHub tokens (`app/io-access/src/github_tokens.rs`) | bare mirrors | `[repos]`, `[coding]` |
| Model usage | reads the subscription's allowance | HTTPS (`app/services/src/usage.rs`) | the model's sign-in | nothing | `MODEL` template |

Two facts from the inventory shape the rest of this note:

- **The provider-specific code is mostly data around four protocols.** Microsoft and Proton
  mail are the same protocol (IMAP to read, SMTP to send). They differ in an endpoint, a way to
  sign in and folder names. The Google and Microsoft calendars and the ICS feed are the same
  operation (GET some JSON or iCal and read occurrences out of it). The files this table names hold
  14,848 lines. Most of that is protocol code or flow code that stays in the host as general
  pieces. The rest is provider code, which moves.
- **Provider choices live in closed sums today.** These are `Sync` and `Sender`
  (`app/mail/src/mail/account.rs`), `Provider` (`app/google/src/calendar/provider.rs`), `Slot`,
  `TemplateId` and the `CATALOG` array. Each new provider would be one more arm in each of
  them. After the move, a provider is a value that the host reads from a bundle. These sums
  shrink to what the host itself must distinguish: the protocols and the grant flows.

## 2. The worlds

### 2.1 The powers each connector needs

| Connector | Read | Act outward | Sign-in |
|---|---|---|---|
| ICS | GET a URL that is itself the secret | none | none |
| Google Calendar, Graph calendars | GET JSON with headers and a bearer token | write one event, after a tap | OAuth: authorization code with PKCE (Google), device code (Microsoft) |
| Gmail | GET JSON (history, raw messages, search) with a bearer token | send one message, after a tap | the Google grant |
| Microsoft mail | IMAP `LIST`, `EXAMINE`, `SEARCH`, `FETCH BODY.PEEK[]`, `IDLE` | SMTP submission, after a tap | device code, two slots |
| Proton mail | the same IMAP commands, against a loopback Bridge with a pinned certificate | SMTP submission to the Bridge | a password |
| Weather | GET | none | none |
| Web search | GET with a query | none | none |
| ntfy, FCM | none | POST a printed push | a topic name; a service-account key that signs a JWT bearer |
| Proton Drive | an external CLI with its own session | upload to the vault, after a tap | at a terminal |

### 2.2 Four worlds and one kept interface

Each world names the operations it lets a component ask for. The manifest's grants say how far
each operation reaches. An import with no grant in the manifest reaches nothing. For example,
`fetch` with no declared origin refuses every request, as it does today. So a world is the
smallest record of operations that its connectors share. A world is never widened for one
connector. A connector that needs a new operation gets a new world, or a new version of a
world, stated in its own stage.

**`source`** (exists). It exports `sync(cursor, grants) -> (items, cursor)` and imports
`fetch`. Items are events of the schema that the manifest names, and they go into the plugin's
cache store. Calendars, weather and later data providers use it.

`fetch` changes once, at contract 0.6 (stage 4):

- A request may carry headers.
- A request may name a grant, whose bearer the host adds as `Authorization`.
- The method stays GET. Every read that today's connectors make is a GET, and the token
  refresh is the host's own POST.
- What a plugin may reach is an origin plus path prefixes, not only an origin.
- `Authorization`, `Cookie`, `Host`, `Proxy-*` and hop-by-hop headers are refused.

What the change permits a malicious source:

- **Headers.** A plugin can put its own bytes into headers that go to an allowed place. It can
  already do that with the URL's query, so no new data leaves through headers. It cannot set
  the headers that carry an identity.
- **A bearer token by name.** A plugin can read everything the grant reaches. That is the
  purpose of the grant. It cannot learn the token. It cannot send the token anywhere except the
  grant's declared prefixes, because the host attaches the token only to a request that the
  grant admits. The host also withholds an answer that echoes the token's value, as it does for
  link credentials today.
- **Prefixes, not origins.** One origin can serve many APIs. For example,
  `www.googleapis.com` also serves Cloud Storage's JSON API. A source with that whole origin
  could GET `/storage/v1/b/<an attacker's bucket>/o/<data>` and leak data into the attacker's
  access log. With prefixes such as `/calendar/v3/`, it can only call the API that the owner
  agreed to.
- **Limits.** `MAX_FETCHES` (64), the 8 MiB answer cap, the `Budget` of time and memory, no
  redirects and `Ureq::public_only` all stay. A request that a bound stops is a typed refusal,
  and the run is recorded.

**`mailbox`** (new). It exports `pull(ask, cursor) -> (messages, cursor, searched)` and imports
`fetch` and `imap`.

- `ask` is `routine(since)`, `older(query)` or `junk`. One export serves the 5-minute sync, the
  secretary's `search_older` and the monthly junk sweep. Today these are three code paths
  (`sync.rs`, `older.rs` and `junk.rs`, about 2,100 lines).
- A message is `{ leaf, seen, raw }`. `leaf` is one of the account's declared folders, and
  `raw` holds RFC 5322 bytes.
- The host writes each message into the maildir, skips one whose canonical hash the leaf already
  holds, adds `+inbox` by the account's declared inbox leaves, and indexes once.
- `searched` names what the call covered, so "found nothing" still says "here is what I
  searched".

The new import is `imap`. Its `open()` gives a session resource for the account's declared
endpoint, signed in by the host with the declared grant. A session can only `list`,
`examine(folder)`, `search(criteria)`, `fetch-peek(uids)` and `idle`. There is no `SELECT`,
`STORE`, `APPEND`, `COPY`, `MOVE` or `EXPUNGE`. So a mailbox plugin cannot change the server.
This is the `consenttype` rule ("a backfill EXAMINEs") made true for every pull. The plugin
never writes protocol bytes. The host's IMAP client sends every command, so a session can only
speak IMAP.

What `mailbox` permits a malicious plugin, and the bounds:

- **Read the whole account.** That is the purpose. No new channel leaves the box: `fetch` has
  the same bounds as above, and `imap` reaches one declared endpoint.
- **Reach a service on this box.** Proton's endpoint is 127.0.0.1:1143. The host opens a
  loopback endpoint only when the manifest declares it, and the owner's Connect card names it
  ("this plugin reads a service on this box, port 1143"). The connection speaks IMAP through the
  host's client and checks the declared certificate pin. A service that is not IMAP fails at its
  greeting.
- **Land forged mail.** This is the one new power that matters. A plugin could put a "message"
  that no server sent into the corpus, and triage would read it. Bound: a **provenance law**,
  checked by the host for each message before it lands. The bytes are the body of an IMAP
  literal that the host received in this call, or the base64url of the bytes appears in a body
  that `fetch` returned in this call. Gmail's `format=raw` answers have that form. The host
  keeps a digest set of what it received in the call, which the existing answer caps bound. A
  message that fails the law is refused by name, and the run learns nothing.
- **Fill the disk.** Bound: the call's answer caps, and a per-call count of landed messages
  stated in the manifest, at most the host's ceiling.

**`sink`** (new). It exports `render(object) -> list<request>` and imports nothing.

- `object` is a content-addressed value that the core printed: a `Push`, or a tapped
  `CalendarEvent`'s `NewEvent`.
- A request is `{ method, url, headers, body, grant }`.
- The host checks each request: an allowed prefix, a grant declared for writing, POST or PUT,
  and the size caps. The host then performs each object at most once (`effectsframe`).
- What the sink did is confirmed by reading it back. The calendar's source reads the event
  again, and a mismatch files a failing card that names the plugin. The provider's answer does
  not confirm it.

What `sink` permits a malicious plugin:

- It cannot leak anything except the object. It imports nothing, runs in a fresh instance and
  is given only the object.
- It can only write to its declared places, only when the host performs, and only once per
  object.
- The remaining risk: it can render the object wrongly. For example, it could add an attendee
  to an event, so that the provider sends an invitation. The read-back exposes that afterwards,
  and the review of the plugins repository and the owner's admission of the digest prevent it
  beforehand. A sink whose requests could reach third parties must say so in its manifest
  (`reaches = "others"`), and its Connect card says so too.

**`lookup`** (new, staged last). It exports `ask(query) -> items` and imports `fetch`. It is an
answer on demand for one reader and stores nothing. Web search uses it: the DuckDuckGo HTML
reader moves out, and the host's `web` verb keeps its tainted marking. It has the same bounds as
`source`.

**`actor`** (kept as an interface, still unhosted). It is unchanged, and nothing in this plan
needs it.

### 2.3 What is deliberately not a world

- **Sending mail.** The brief suggested an `actor` behind the tap. I depart from that.

  A component in the send path would have to be held to sending exactly the tapped message:
  the envelope `to + cc` and the composed bytes (`conformance::transport`). That leaves it
  nothing to decide, so it would add risk and no function. So sending stays the host's protocol:

  - The bundle *declares* how its account submits: `smtp { endpoint, tls, auth = <grant> }`,
    or `raw-post { url, field, encoding = base64url, grant }` for Gmail's `messages.send`.
  - `commands::mail::deliver` stays the one file that names the transport. It reads the
    submission out of the bundle instead of matching `Sender`.
  - The `Agent` record still holds nothing that sends.
  - A grant used to send must be declared for sending (`purpose = ["send"]`). The host refuses
    to put a read grant on a submission, and a send grant on a read. This is the
    `Slot::Imap`/`Slot::Smtp` separation, stated once for every provider. A provider with one
    credential for both, such as the Proton Bridge password or Google's one grant, declares
    both purposes, and its Connect card says so, as `Sending::granting` does today.
- **Signing in.** The device-code flow, the authorization-code flow with PKCE and the
  service-account JWT bearer flow (RFC 7523, for FCM) are three host flows. A bundle selects
  one with data: the endpoints, the scopes, the client (by grant name) and the redirect, which
  the host derives. `Consent` keeps its two constructors. Google's `CLIENT_STEPS` and `CONSOLE`,
  Microsoft's `Authority` and the scope tables become the bundle's data. A plugin never starts a
  consent.
- **Proton Drive.** See §6.

### 2.4 The worlds as a count of concepts

Today a reader must hold these: one world, one import, and the provider sums `Sync`, `Sender`,
`Provider`, `Slot` and `TemplateId` with the arms each one adds.

After the plan, a reader must hold these: four worlds and two imports (`fetch` and `imap`;
`sink` imports nothing); one `Grant` with a flow, a purpose and its reach; two submissions;
and three sign-in flows. Every provider is a value of those. A new provider adds no arm anywhere.

## 3. The separation

### 3.1 The contract, published

The contract is two things, versioned together as the WIT package's version
(`suzatary:plugin@0.4.0` today):

- `app/wit/*.wit`;
- the **reading schemas**: the registers a Suzatary reading looks for in a plugin's store.
  Today the calendar reads "every store whose schema has the calendar's registers"
  (`calendarplugin`), so those registers are part of the contract. They move to
  `app/wit/schemas/calendar.schema`, and later `weather.schema`.

Publication:

- Development happens in this repository, and `scripts/train.sh release` cuts each release as a
  `v<version>` tag on master. The contract needs no channel of its own: a plugin pins it by
  that tag and the sha256 of the tree `app/wit/` (the WIT and the reading schemas), read from
  the tagged commit by git. `publication.yml` fills the binary cache with the builds of each
  master commit, and from stage 1 those builds include `.#plugin-check`, so an author
  substitutes the harness and does not compile it.
- The contract's version is not the app's version. Most app releases do not touch it.
- A gate step compares `app/wit/` with the text of the last release's contract, and refuses a
  changed text at an unchanged version.

**How the host refuses another version.** A component's import and export names carry their
package version (`suzatary:plugin/fetch@0.4.0`). Before it links anything, `Host::load` reads
the component's type (`Component::component_type`) and returns
`LoadError::Contract { built: <version>, hosts: <versions> }`. Today such a component fails as
`NotASource` with wasmtime's linker text. While the version is 0.x, every minor version is a
break. The host links a set of versions, normally one.

**How a change of the contract reaches the plugins.** In two phases, so no deployment has a gap:

1. A core release links version N+1 beside N, using one generated binding per version.
2. The plugins repository moves its pin to that tag, and its publication builds components for
   N+1. The box moves when a deploy names those digests.
3. A later core release drops N. The host refuses any N component by name, which is why the
   bundles must have moved first.

The plugins repository's nightly CI also runs every plugin against core's `master`
`plugin-check`. A coming break is then a red there before the core release, not after it.

**How a plugin pins the contract.** The plugins repository vendors `app/wit/` at
`wit/deps/suzatary-plugin/`, with a `wit/contract.lock` that names the core tag and the tree's
sha256. CI refuses vendored text that does not match the lock. The lock holds the tree of the
commit it names and no more: it never has to match `master`.

### 3.2 The harness: the admission laws on a machine with no box

The flake output `.#plugin-check`, substituted from the binary cache, runs the
host's own code: the same `Host::load`, `Target::admit` and `plugin::admit`, and the same
`Trial` laws. It does not run a copy.

    plugin-check <bundle-dir>                 # every law, offline, against the bundle's tapes
    plugin-check <bundle-dir> --live --grant PLUGIN_X_Y=env:VAR
                          # one run against real origins; prints the items, writes nothing
    plugin-check <bundle-dir> --compare <maildir|store>
                          # the run's messages or items against an existing copy, by hash

It checks, in order, and stops at the first law that fails:

1. The manifest parses.
2. The component's world and contract version are hosted.
3. It imports nothing outside its world.
4. The schema passes the Prodrome's eight laws.
5. Every **tape** replays. A tape is a recorded list of request and answer pairs in the
   bundle's `tapes/`. A request that is not on the tape is refused, as an origin that is not
   allowed is refused. The tape stands in for the network.
6. The `Trial` laws hold: every item parses and prints back the same; the run is
   deterministic; the run is idempotent from its own cursor.
7. For a mailbox, the provenance law holds.
8. For a sink, every request is within its grants.

It prints the **admission record**: the digests, the contract version, each law and when. The
box keeps the same record in the plugin's ledger and shows it in Settings. So the author of a
plugin and the owner read the same words.

The harness reads no store, secret store or instance file of a deployment. `--live` resolves
grants only from the environment names that the author gives. A tape is plain text: each
answer's body is stored as UTF-8, and `plugin-check` refuses a tape with a binary body, so
every byte of a tape is readable by a scan and none needs an admission. A tape recorded from a
real account must be cut down to synthetic data before it is committed, and the repository's
README says so.

**For a new connector's author**, the path is:

1. Clone `fulfilium/suzatary-plugins`.
2. Copy `examples/source/` (or `mailbox/`, `sink/`). Each holds a manifest, a schema, a pure
   `sync.rs` with native tests, the guest glue in `lib.rs`, and one tape.
3. Write the pure step from (cursor, answers) to (items, cursor), as `app/plugin-ics` does
   today. Test it with `cargo test`.
4. Build with `nix build .#<name>`.
5. Run `nix run .#check -- plugins/<name>`. It passes when it prints an admission record.
6. Open a pull request.

The author never reads Suzatary's code. The WIT, the reading schemas and `plugin-check` are the
whole interface.

### 3.3 The plugins repository

The layout of `fulfilium/suzatary-plugins`:

    wit/                       the vendored contract and contract.lock
    plugins/<name>/            one bundle each: plugin.toml, src/, <name>.schema, tapes/, README.md
    examples/{source,mailbox,sink}/
    flake.nix                  one package per plugin, the check, the wasm32-wasip2 toolchain

Its CI, for every pull request:

- build every plugin reproducibly, twice, and compare the bytes;
- run `plugin-check` with the pinned contract;
- run `cargo test` and `clippy` for the pure crates.

**Its gate before a merge is the box's, as for this repository.** CI runs on GitHub and does
not know the deployment's private terms. So before every merge to `fulfilium/suzatary-plugins`,
the maintainer runs `scripts/pr-scan.sh <pr>` on the box, in a clone of that repository. The
scan reads each commit's files, message and identity, and the pull request's text. A hit or a
scan that did not run whole stops the merge. Tapes are the riskiest files: an author records
one from a real account, and it can hold names, addresses and subjects. Because a tape is
plain text, the scan reads all of it, and no `--admit` is taken for a tape.

The repository has the same `publication.yml` shape as this one: a push to master builds every
plugin's component into the binary cache. A version is a tag `<name>-v<version>`, and the
digests of its components are in a `SHA256SUMS` file at the tagged commit. The repository has
the same rules as this one: public, plain text, nothing personal. A plugin may depend on the
Prodrome's data crate and on published crates. It may not depend on a Suzatary crate. The ICS
plugin's one Suzatary dependency, `suzatary-address`'s `AttendeeName`, is handled in stage 1.

### 3.4 How a deployment names, gets and admits a plugin

`[[plugins]]` gains three keys and loses the bundle paths:

    [[plugins]]
    name = "ics"
    from = "plugins:<commit>#ics"      # or "data:plugins/ics" in the data repository
    component = "sha256:<hex>"         # one per component a bundle holds, by its world
    schema = "sha256:<hex>"

- **The box compiles no plugin**, as it compiles none of the app (`scripts/deploy.sh`).
- A `plugins:` bundle is the plugins repository's flake output at that commit, which holds the
  bundle in a directory named by it (`<link>/<bundle>/plugin.toml`). The deploy
  fetches it from the binary cache that the repository's publication filled, with the same
  bounded wait it uses for the app's builds. When no cache holds the output, the deploy refuses
  and moves nothing.
- A `data:` bundle is private, so it never enters the public cache, and no public CI builds it.
  Its author builds the component with the data repository's own flake, on a machine that is
  not the box. The author runs `plugin-check` there and commits the `.wasm` beside its
  manifest, schema and tapes, under `plugins/<name>/`. The data push carries it to the box like
  any other file of the data tree, so `safe-push.sh`'s allowlist gains `plugins/` in stage 1.
  The box reads the committed bytes, and the digest in the instance must match them. The data
  repository is private and has no public scan, but its tapes are the same risk as above: they
  stay in `plugins/<name>/tapes/`. A bundle that moves to the public repository moves without
  its tapes, which are recorded again from synthetic data and pass `pr-scan.sh` there.
- Either way, the deploy refuses bytes with another digest. It runs `plugin check` against the
  box's host before it moves any unit. The digests bring back PLUGINS-PLAN stage 5's
  `component_sha256`, which the current manifest no longer has.
- So a bundle that fails admission fails the deploy, not the 15-minute timer, and a rollback is
  a deploy of the earlier digests.
- **Adding a bundle, or moving one to another digest, is the owner's tap.** The Connect card,
  which already writes a connection's table (`connections`), lists the bundle's authorities: the
  world, each grant with its flow, purpose and reach, each loopback endpoint, `reaches`, and the
  digest. Who wrote the bundle does not change the check (PLUGINS-PLAN §5).

## 4. The settings cards

A bundle brings its setup as data in its manifest, under `[setup]`. The host renders it with the
cards it already has. This works because `Template` is already data (`connections`,
`setupagentguided`): a group, a title, a table and steps of a closed `StepShape`. The change is
that a template is read from a bundle, not taken from the `CATALOG` constant. `CATALOG` keeps
only what no bundle provides: the data repository's remote and the model.

    [setup]
    group = "mail"                          # the closed Group
    title = "a Proton Mail account"
    params = [
      { name = "email", kind = "address" },
      { name = "send_addresses", kind = "addresses" },
      { name = "inbox_folders", kind = "folders", default = ["Inbox"] },
    ]
    steps = [
      { secret = "BRIDGE_PASSWORD", label = "the Bridge password", text = "...",
        purpose = ["read", "send"] },
    ]

Step kinds are the existing ones, and each takes its words from the bundle:

- `secret`, set by the card or at the terminal;
- `consent { grant }`, a device code;
- `oauth-client { grant }`, today's `GoogleClient`;
- `auth-code { grant }`;
- `choice`, a closed list the bundle declares, such as Microsoft's `organizations` or
  `consumers`.

Rules the host keeps, whatever a manifest says:

- **Secret names.** A bundle names a secret only in `PLUGIN_<NAME>_`, so the app's own keys stay
  out of reach. The value is entered only in the card's write-only field or at the terminal,
  never in a chat (`secretask`).
- **Send secrets.** A secret declared with purpose `send` is set at the terminal only. The host
  spells the command (`suzatary secret set PLUGIN_PROTON_BRIDGE_PASSWORD`), and it never takes
  a command from a manifest. This is today's rule that "a mail transport's secret is set at a
  terminal", now keyed by the grant's purpose instead of by a list of names.
- **No terminal commands from a manifest.** A plugin cannot ask the owner to run a command. Its
  text is shown as text, never as markup, at most 2 KiB a step. This blocks a manifest that tries
  to make the owner paste a command.
- **Failing connections.** These keep their cards by class (`failingconnection`). A plugin's
  refusal already has a typed class (`Fault`, `Refusal`), so the fix card is a function of the
  class and the step that the bundle declared for it.

### 4.1 What stage 1a hosts

Stage 1a hosts `secret` steps only, which is all the calendar needs. `app/plugin-ics/plugin.toml`
declares its setup with the words the `ICS` template had:

    [setup]
    group = "calendar"
    title = "a calendar, by its secret iCal link"
    origins = ["https://outlook.office365.com"]
    params = [{ name = "label", kind = "label" }]
    steps = [
      { secret = "PLUGIN_ICS_{label}", purpose = ["read"],
        label = "your {label} calendar's secret link", text = "..." },
    ]

`Bundle` parses `[setup]` once, into `Setup`, and the host's rules are checks of that parse. Each
refusal is a named `ManifestError`:

- an unknown key, at any level, is `SetupKey`, and a missing one is `SetupMissing`;
- a group outside the closed `Group` is `SetupGroup`;
- a secret outside `PLUGIN_<NAME>_` is `CredentialOutsideNamespace`, the refusal a credential
  already gets, and a secret that is not `PLUGIN_<NAME>_{label}` is `SetupSecret`;
- a title, a label or a text over 2 KiB is `SetupText`;
- a step kind other than `secret`, a parameter kind other than `label`, a `default`, and the
  purpose `send` are `SetupUnhosted`, named as not yet hosted.

These are the choices stage 1a makes beyond the sketch above:

- **`origins` is in `[setup]`.** A plugin's first table needs the origins it may reach. The
  `ICS` template held them, so the bundle now declares them.
- **One parameter.** A bundle's template has one parameter, a `label`, and one `secret` step,
  whose name is `PLUGIN_<NAME>_{label}`. The other parameter kinds wait for the mail stages.
- **`send` is refused.** A send secret is set at the terminal only, and the host spells the
  command. Stage 1a hosts no terminal step for a bundle, so a manifest that declares `send` is
  refused until stage 2 hosts it.
- **The catalog wins a name.** A bundle whose name is a catalog template's (`google`, `model`)
  is not offered. The catalog's template keeps the name.
- **The words travel with the release.** `TemplateId::Bundle` names a bundle's template, and a
  stored act holds only that name. The box reads the words from the release it runs: a card,
  its sentence and the Settings offer are the box's. The tab already asks the box to draw a
  secret's and a connection's card (`ProposalRow::drawn_by_the_box`), and now also a removal's
  and a grant's card, so the tab shows the same words. A reader with no release sees the
  generic words of `Template::unshipped` ("a link of the ics plugin"). One such reader is left:
  the tab's inbox list, whose headline for a calendar's card reads "connect the Work link". The
  next stage hands the tab the release's templates, as the page hands it the memory payload.

## 5. The stages

Each stage is one or more pull requests, gated in full. Each core stage deletes the built-in
code it replaces. Every mail stage keeps continuity in the same way:

1. **Compare before the switch.** At the box's terminal, `suzatary plugin compare --account
   <address> --instance <file>`, run on an instance that already holds the account's table and
   `sync = "plugin"`, must exit 0, which means the same message set, by canonical hash, in each
   declared folder over the routine window.
2. **Switch in one deploy.** One deploy moves the code pin and the account's table together. A
   rollback is a deploy of the earlier rev, with the earlier table.
3. **Duplicates are harmless.** The first pull after the switch starts from an empty cursor. The
   host skips a message whose hash the leaf holds, and the triage queue is gated by hash
   (`hashgatedqueue`), so a message pulled twice is triaged once.
4. **Grants resolve before the switch.** The new grant names are set, or the stored refresh
   grants are moved, before the switch. The deploy's `doctor` refuses an instance with a declared
   name that does not resolve.

**Stage 1. ICS moves to `fulfilium/suzatary-plugins`, unchanged.** This stage is the proof that
the separation works.

- 1a, in core:
  - add `plugin-check` (built into the binary cache by `publication.yml`),
    `LoadError::Contract`, digests and `from` in the manifest, the deploy's fetch from the cache
    and its admission, `plugins/` in `safe-push.sh`'s allowlist, and `[setup]` with `secret`
    steps only (all ICS needs, §4.1). Settings offers the calendar because the release ships a
    bundle that declares it, and `ICS_PLUGIN` and the `ICS` template are deleted;
  - publish the calendar's registers as `app/wit/schemas/calendar.schema`;
  - give `app/plugin-fence` an `emit` mode that turns a fetched fixture body into
    calendar-schema items. Then the host's tests (`app/plugin/tests/fence.rs`), the CLI's
    `tests/plugin.rs` and the web end-to-end calendar fixtures need no connector.
- 1b, in the new repository:
  - move `app/plugin-ics` with its history (a filtered `git subtree split`);
  - give it CI, its own `publication.yml` and the `pr-scan.sh` gate, and tag `ics-v0.1.0`.
  - Its dependency on `suzatary-address` goes. I propose that the host's door enforces the rule
    that "an attendee is a name, never an address", because it is a rule of the calendar's
    reading. The door refuses an item whose attendee is an address. The plugin then keeps a copy
    of the 65-line check of `AttendeeName` so that it emits no refused items. I state this copy
    here instead of making the plugins repository depend on a core crate.
- 1c, in core and the data repository:
  - the instance names the bundle at the commit `ics-v0.1.0` tags, by digest;
  - delete `app/plugin-ics`, the flake's `.#suzatary-plugins` and the `SUZATARY_PLUGINS`
    default (1a already deleted `ICS_PLUGIN` and the `ICS` template). After this, no file in this repository names
    the ICS plugin.
- **Risk:** low. The store is cache tier, so it rebuilds by syncing.
- **Continuity:** the same schema and code give the same items. Before 1c, `plugin-check
  --compare cache/plugins/ics/store` must show no difference, and the cursor carries over
  because the plugin's name is unchanged.

**Stage 2. The `mailbox` world, the `imap` capability, grants as data, and submissions as
data**, at contract 0.5.

- The host gains a `Grant` with a flow, a purpose and its reach. The flows are a password and a
  device code; the authorization code and the JWT bearer wait for stage 4.
- The host gains the read-only IMAP session. It is built from `app/mail/src/mail/imap.rs` and
  `app/io-mail/src/imap.rs`, which leave the mail crates for the host.
- The host gains the provenance law and the generic maildir lander, which takes the lander out
  of `pullers.rs`.
  - Done: the law, the lander and the `mailbox` world at contract 0.5 (`pull(ask, cursor,
    credentials)`, `imap.open(grant)`). The lander was `io-mail`'s `land.rs`, not `pullers.rs`,
    and it moved into `suzatary-plugin` with the maildir leaf. A `Batch` is made only from the
    call's `Received`, and the maildir leaf's one writer is a `Leaf` that holds it, so the
    Microsoft pull, the backfill and the search of older mail write through the same door. The
    dedup key (`canonical_hash`, which needs `mail-parser`) stays in `io-mail` and is passed to
    `land`. `Opens`, the table of accounts behind `imap.open`, has no deployment implementation
    until stage 3 wires Proton's endpoint, certificate pin and user.
- The host gains `Submission::Smtp`. Microsoft's `lettre` path and the Bridge's hand-written
  path become one, held to `conformance::transport`. The hand-written Bridge path was written
  for the Bridge's own behaviour, so this stage runs the transport laws against a recorded
  Bridge session before it deletes the path.
  - Done: the one path is the hand-written conversation, since only it can pin a certificate.
    The grant's flow picks `PLAIN` or `XOAUTH2`, the endpoint's `Trust` and `Reach` say what
    differs between the servers, and `lettre`'s transport is deleted. The laws run against a
    scripted server for both flows, not a recording. The conversation stays in `io-mail` until
    the IMAP session moves into the host with the mailbox world.
- The host links 0.4 and 0.5 together, the ICS plugin is rebuilt for 0.5, and then 0.4 is
  dropped.
  - Done: both are linked, a `source` has one linker for both versions and a `mailbox` one of its
    own, and the ICS plugin is built at 0.5. 0.4 stays (`app/wit/v0.4/plugin.wit`) until the
    plugins repository's bundles have moved; a later pull request drops it.
- The plugins repository gains `imap-mailbox`: one component of the folder-by-folder pull
  strategy (UID windows in the cursor), which Microsoft and Proton both use.
- **Risk:** this is the largest new power (forged mail), so the provenance law and its tests
  land first, before any world can land a message.

**Stage 3. Proton.**

- The `proton` bundle holds: the `imap-mailbox` component by digest; the Bridge endpoint
  127.0.0.1:1143 with STARTTLS and a certificate pin; the grant `BRIDGE_PASSWORD` with purposes
  read and send; the submission `smtp 127.0.0.1:1025`; and the params `send_addresses` and
  `inbox_folders`.
- **Deleted:** `Sync::Proton`, `Sender::Proton`, the `mbsync` puller and `MBSYNC`, `BRIDGE`,
  the `PROTON` template, `mbsyncrc` and the test that pins its `Patterns` to `inbox_folders`. The
  folders are now stated in one place.
- **Gained:** IDLE for Proton through the same session.
- **Risk:** the Bridge's IMAP quirks.
- **Continuity:** the compare at the terminal; the secret renamed from `PROTON_BRIDGE_PASSWORD`
  to `PLUGIN_PROTON_BRIDGE_PASSWORD` before the switch.

**Stage 4. `fetch` at 0.6:** headers, grants by name, path prefixes, and the
authorization-code and JWT-bearer flows. The code of `app/google/src/google/flow.rs` and
`pkce.rs` leaves for the host's grant module, and `scope.rs` becomes bundle data.

- Done: contract 0.6 beside 0.5 and 0.4 (`app/wit/v0.5/plugin.wit` is 0.5 unchanged). A request is
  a target and headers, and a target may name a grant. A manifest declares `headers`, `reach`
  (path prefixes of an origin) and grants whose `flow` is a word or a table (`auth-code`,
  `jwt-bearer`). `flow.rs` and `pkce.rs` are `suzatary_grant::{AuthCode, Verifier, ...}`
  and the Google parts, scopes and endpoints are `app/google/src/google/grant.toml`. The host signs
  in for a fetch in `suzatary_plugin::bearer`, once per call.
- Left for the stages that use it: `Scope` stays a closed enum in `app/google` beside its data,
  since the cards and the send path match its two arms; stage 6 deletes it with them.
  `NeedsLogin::Google` and `io-mail`'s `oauth::post` stay until stage 6. FCM's own assertion
  was deleted in stage 7, piece c, when it became a sink over `JwtBearer`.
  A `device-code` grant gives a bearer for a fetch from stage 5 (see below).

**Stage 5. Microsoft.**

- Done (core half): `Flow::DeviceCode` is data, as the other flows are: `kind = "device-code"`,
  `device`, `token`, `client-id` (a public client, so no secret) and `scope`. `bearer::mint` trades the
  grant's value, read whole as a refresh token, for an access token. The IMAP and SMTP doors take
  a `Credential`, a password or a bearer, and `credential(grant)` is the one reading of a stored
  value into one, so a device-code grant signs in with a minted bearer. A refresh token the token
  endpoint returns is written back under the grant's own name, for device-code and auth-code
  alike. Still to do: the bundle and the migration below.
- Done (piece a): a deployment runs a `mailbox` plugin. A roster account with `sync = "plugin"`
  names its `[[plugins]]` table (`plugin`), its `inbox_folders` and its `kept_folders`, and no
  two accounts name one table. `suzatary sync` loads the table's component at its pin, runs it
  over the one server its grant names (`suzatary_io_mail::plugged`: public reach, the web's
  roots, signed in as the account's address), and lands the answer in the sync's one landing.
  The cursor, `<imap state>/<account>.<table>.cursor`, is kept only when the batch was written.
  `suzatary plugin sync` skips such a table. A server on this box is refused by its reach until
  stage 3 declares a certificate pin.
- Later pieces of this stage, each one pull request that merges whole:
  - **b. The switch and the migration**, in four pull requests, because the host's `[setup]`
    hosts only the `secret` step today (`services/src/plugin/setup.rs` refuses `consent`,
    `oauth-client`, `auth-code` and `choice`), so the `authority` choice and the device-code
    sign-in need that hosting first. A table's grant takes an account's slot when its name ends
    in the slot's word: `PLUGIN_MICROSOFT_IMAP` takes `imap`, `_SMTP` takes `smtp` and
    `_CALENDAR` takes `calendar`. The migration reads the same convention.
    - **b1, done: the grants of the table answer for the account.** A plugin account sends
      through its table's `[submission]` (`Sender::Plugin`, `Submission::declared`). Its sign-in
      state is its table's grant state (`MailGrants` of `Declared`, so `signed_in` and the cards
      read the grants of the table, and no longer a token file). Its calendar is the provider its
      table is named for (`Provider::of_table`, `Provider::is_microsoft`), read and written under
      the table's `calendar` grant (`Tables::calendar_access`), and `calendar_account` asks the
      same. The grant must declare `read` and `send`, since the tapped write sends data out. A plugin
      account with no calendar grant set is offered the sign-in card (b3). A table that names no provider keeps its calendar at Google, as a Gmail account does.
      b3 closed: a sign-in that fails for an administrator's approval read as a failure, not
      as the administrator class.
    - **b2, done: the host's session for the rest.** `mail idle` waits on every plugin account
      through `Session::idle`; the junk sweep asks `Ask::Junk`, and `search_older` asks
      `Ask::Older`. A junk header and an older message arrive as `Message { leaf, seen, raw }`
      with no UID. The contract stays at 0.6, because the host can decide both from what it has:
      - **IDLE.** The host opens its own session on the table's `imap` grant (the slot rule
        above), signed in as the account's address, examines INBOX and waits, as for a built-in
        account (`plugged::watch`). No component runs.
      - **An older answer.** `leaf` names the declared folder the plugin searched, and the
        provenance and declared-leaf laws hold as for a routine pull. The host lands the message
        in that folder's older leaf, `older-<slug>`, read: `Mailbox::older` declares only those
        leaves, each `Kept`, so no batch it makes can reach an inbox leaf, and nothing older is
        tagged `+inbox`. A declared folder named `older-…` is refused by the roster. The host
        keeps the answer's last 25 and counts the rest past the cap. The answer gives no
        server count, so the match count is "at least" the answer's.
      - **A junk answer** is read and never landed: its messages are held to the provenance law
        (`Pulled::read`) and parsed for their headers. Its handle is `JunkId::Digest`, the first
        16 hex digits of the sha256 of the message's bytes, which the law makes the server's
        bytes. `junk_show` asks `Ask::Junk` again and opens the message whose bytes have that
        digest, so the same message has the same handle in every answer. A built-in account
        keeps `JunkId::Uid` until piece c deletes it. `Ask::Junk` carries no day, so the host
        keeps the messages whose `Date` is in the window, and a message with no readable
        `Date`. The digest lists the newest first by the answer's order, oldest first, as a
        server lists UIDs.
    - **b3: the setup hosts `choice` and `consent`.** The `authority` parameter is a `choice`
      (`organizations` or `consumers`) that the bundle's device-code `token` URL names, and the
      device-code sign-in (`suzatary auth` and the tapped `Auth` acts) writes under the grant's
      name for a plugin account.
      - Done: `[setup]` is a link (one secret step) or an account (`address`, one `choice` with
        its `options`, one `consent` per slot's grant, each in the plugin's namespace and ending
        in the slot's word). A device-code flow declares `device`, the endpoint that issues the
        code. `suzatary auth` and the tapped sign-in sign a plugin account in through
        `Signing::begin`, which keeps the refresh token under the table's grant for the slot
        and no other (`Tables::begin_sign_in`). A calendar write that lacks the grant offers
        that card. A refusal that needs an administrator is `Refusal::NeedsAdministrator` and
        reads as `NeedsLogin::AdminApproval` for a plugin grant.
      - **Done: Settings offers the account setup and writes its table.** A setup's `consent`
        steps carry each grant's `flow`, `purpose` and place, and the setup carries the plugin's
        `servers` and `submission`. `{<choice name>}` in any of these texts becomes the option
        the owner chose, so the option lands in each grant's `token` and `device` URLs.
        `Account::table` spells the `[[plugins]]` table, and the setup's parse reads each
        option's table through the manifest parser, so a table written for any listed option
        reads back. `Template::of_setup` gives `Table::Plugin`, which writes that table and a
        `[[mail.accounts]]` entry with `sync = "plugin"`; a text outside the options and an
        address already on the roster are refused by name. The account reads back as a
        connection whose choice is the option whose table equals the one held.
        `calendar_account` offers the calendar sign-in card only when the table declares a
        calendar grant, and refuses by name when it does not.
      - **Done: several accounts of one bundle.** A table's `name` is the table's own: the
        namespace of its credentials and grants (`PLUGIN_<NAME>_…`), the cursor of the account
        it reads, its health key and its fetched link. Its `from` names the bundle it runs
        (`Whence::bundle`): `release:<bundle>`, `plugins:<commit>#<bundle>`, or
        `data:<path>/<bundle>`. The calendar's provider is the bundle's (`Provider::of_table`),
        and an account's connection reads its table's bundle's setup. Settings writes the
        first account of a bundle into a table of the bundle's name, and each further one into
        `<bundle>2`, `<bundle>3`, … (`Declared::new_table`); the setup's grants, spelled in the
        bundle's namespace, are written in the table's (`Account::table`). Two accounts on one
        `authority` are two tables with the same choice. Disconnect removes the account and the
        table it names.
      - The roster entry held no `kept_folders`, since the Sent folder's name follows the
        tenant; piece c gives it `[setup.kept]`. b3 is closed.
    - **b4, done: `suzatary mail move-grants`.** `suzatary_io_mail::move_grants`: `Moves::plan`
      reads each `<tokens>/<account>.json` of an account on `sync = "plugin"` and matches each
      slot it holds to the grant its table declares (`Tables::slot_grant`), as `Found::Move` or
      `Found::Unmatched`. `Moves::perform` writes each value under the grant's name through
      `Holds`, unless that name is already set, and gives `Moved::{Written, AlreadyThere,
      Unmatched}` per slot. It prints names and counts, never a value. The token file stays until
      stage 6. A calendar slot whose grant is not declared for `send` gets a line naming the grant
      and the table, because a tapped calendar write asks for `send` (b1). **Deploy step:** before
      the deploy moves an account to `sync = "plugin"`, the account names a table of its own
      (`microsoft`, `microsoft2`, … for three Microsoft accounts, whatever their `authority`),
      each table's grants are in its own namespace (`PLUGIN_MICROSOFT2_IMAP`), and each
      calendar grant declares `purpose = ["read", "send"]`; the deploy then runs `suzatary mail
      move-grants` once, which moves each account's token file into its own table's grants. A
      `from = "plugins:<commit>"` gains the bundle's name, `plugins:<commit>#<bundle>`. A test
      on a scratch directory holds that the three grants are under the new names with the same
      values, that the token file is unchanged, and that a second run writes nothing.
    - **b5, done: `suzatary plugin compare`.** The compare that step 1 of every mail stage asks for
      exists. It runs the account's table on the routine ask with no cursor and holds the answer
      beside the account's maildir leaves, printing counts and folder names only. The switch of the
      three Microsoft accounts (`msswitch`) no longer waits on it.
  - **c, done: the deletions.** A Microsoft account lives only as a plugin account.
    - Deleted: `Sync::MsImap` and its `MsImap` record, `Authority`, `Sender::Microsoft`,
      `app/google/src/microsoft.rs`, `app/io-mail/src/{dial,server,oauth}.rs`, the read half of
      `graph.rs`, the Microsoft half of `older.rs`, the Microsoft half of `junk.rs`, the
      Microsoft puller and the `suzatary mail backfill` verb (a plugin account's older mail is
      `search_older`), `smtp::microsoft`, `mail::declared`, the `MS_IMAP` template with
      `TemplateId::MsImap`, `AccountKind::Microsoft`, `Params::Microsoft` and `Shape::Microsoft`,
      `MailCredential::Slots`, the two Microsoft first-account providers of `suzatary init`, and
      the token store's removal path (`Removal`, `Revoked`, `Forgotten`: a removed account's
      sign-in is a secret of its table, cleared with the connection's other secrets). The
      Microsoft sign-in state machine of `mail::oauth` (`Protocol`, `refresh_request`,
      `read_silent`, `NeedsLogin::Lapsed`) went with the token store; the device-code reading
      the plugin sign-in shares stays. `JunkId` is the digest alone, a newtype of `u64`.
    - Kept: `Slot`, because it is not the token store's. It is the closed list of the three
      consent acts the inbox stores (`Auth`, `AuthSend`, `AuthCalendar`: shipped constructors)
      and the word a table's grant name ends in (`slot_grant`). `AuthCalendar` asks for the
      `microsoft` table's grant. `Provider::Microsoft`, `is_microsoft` and `of_table` stay, for
      the calendar's actor and the event write.
    - Kept: the one Graph event insert after a tap (`graph.rs`, now only `insert`, signed in by
      `Tables::calendar_write` under the table's calendar grant, which must declare `send`), and
      the token files' reader of `move-grants` (`TokenFiles`, read only), until stage 6.
    - The host no longer reads Microsoft calendars: the `microsoft` bundle's `graph-calendar`
      source does, beside the other plugins. `Provider::reads_google` is the read's one test.
    - The sent folder of a plugin account is the bundle's: `[setup.kept]` names the folders an
      account keeps for each option of its choice (`organizations = ["Sent Items"]`,
      `consumers = ["Sent"]`), and the roster entry the setup writes carries them as
      `kept_folders`.
    - `app/api`'s test world and the cli's test server declare a plugin account. The
      `--connections lapsed` fixture and its end-to-end scene (a Microsoft account's consent to
      send) are deleted with the account they stood on.

- The `microsoft` bundle holds:
  - `imap-mailbox` with the endpoint `outlook.office365.com:993`;
  - a `graph-calendar` source;
  - grants `imap` (read), `smtp` (send) and `calendar` (read and write), each a device code;
  - the param `authority` as a `choice`.
- **Deleted:** `Sync::MsImap`, `Authority`, `Sender::Microsoft`, `Slot`,
  `app/google/src/microsoft.rs`, `app/io-mail/src/graph.rs`, the Microsoft half of `older.rs`,
  and `junk.rs`. The junk sweep becomes `ask = junk`.
- `mail idle` becomes the host's IDLE over every IMAP account.
- **Continuity:** the stored device-code refresh grants are moved to the bundle's grant names
  by a migration that the deploy runs once. This changes a stored format, so it gets a test
  (AGENTS.md §8). The migration is deleted in the next stage.
- **Risk:** Graph's calendar answers. These are pinned today by fixture readings, which become
  the plugin's tapes.

**Stage 6. Google.**

- Done (core half): a tape declares what a bundle's tests need, so a provider bundle's tests are its
  contract test and its tapes, read by the core. `plugin check` runs each tape in the world the
  component exports (`source` or `mailbox`), and a tape declares its grant as a manifest does,
  a `[mailbox]` of folders for a scripted IMAP server, and `[[steps]]` of runs from a cursor with
  an expected outcome or failure. The token endpoint is answered like any other URL.
- Done (core half, piece b): a manifest declares `[submission]`, `kind = "smtp"` (`endpoint`,
  `security`, `grant`) or `kind = "raw-post"` (`url`, `field`, `encoding = "base64url"`, `grant`).
  The grant must be declared in the same manifest, be for sending and reach the endpoint or the
  url, or admission refuses the manifest by name. `Submission::RawPost` is made only through the
  grant's send, and `smtp::gmail()` is the core's Gmail send declared that way, sent by one
  `raw_post::submit` that both `Sender::Gmail` and `Sender::Google` go through. `Sender`, the Google
  puller and the bundle's own `raw-post` table stay for the later pieces.
- Done (core half, piece d): one consent per account. A `[[plugins.grants]]` table with no `flow`
  names a grant another plugin of the instance declares, and gets its name and flow, with its
  own `purpose`, places and `parts`. An authorization-code grant names the `parts` it needs. The
  host asks the token endpoint for only those parts and refuses a sign-in whose kept grant lacks
  one (`GrantLacksParts`, mended by a sign-in). `Consent::of` is what the generic `auth-code` act
  asks: the union of every use's parts, with those the kept grant lacks named as new. The two
  Google bundles then share one grant, and need not become one bundle.
- Done (setup, piece e, the parse and Settings' table): a bundle's `[setup]` hosts the
  authorization code as one `consent` step whose flow is a sum. `SignIn { grant, how }` has
  `How::DeviceCode(Slot)` or `How::AuthCode { client }`, so there is no `auth-code` step kind: the
  plan's `auth-code { grant }` is the consent step with `kind = "auth-code"`, and the host refuses
  a step of that name. An `oauth-client = "<grant>"` step holds the words for the client and
  belongs to the auth-code grant it names, so a setup with an auth-code grant and no client step,
  a client step with no such grant, and a second auth-code grant are each refused by name. The
  grant needs no slot word in its name. `params` may be an `address` alone (`Account.choice` is
  `None`), which a Gmail account is: its connection is `Params::Address`, and its table is written
  with no blank filled. `Template::of_setup` gives `StepShape::Client` and `StepShape::Grant`; a
  step's standing reads the table's grant and the two client secrets its flow names
  (`MailGrants.account`, from `Tables::holds_account` and `Tables::client_of`), so the client is read
  by grant name and not by a Google constant. Settings writes and reads back the account, and
  removing it takes its table.
- Done (piece f, the tapped sign-in): one consent route and one callback route over any table's
  authorization-code grant, `GET /api/oauth/consent/{card}` and `GET /api/oauth/callback`. The act
  is `Act::AuthCode { grant, account }`, the grant named as the table declares it; the tap looks
  the grant up in the account's table and refuses a name that table does not declare. A card's
  `begin` goes `Entering::begin` → `Tables::begin_code_sign_in`, which asks `Consent::of` for the
  parts, reads the client by the two names the flow declares, and draws the state and the PKCE
  verifier per consent. They are held in memory in the same `Open` table the Google consents use
  (now generic over what it holds) and dropped as the callback reads them: a state never drawn, or
  already taken, ends no card and reads no code. The callback calls `CodeSignIn::finish`,
  which trades the code with that verifier and keeps `KeptGrant` under the grant's name only, only
  for the account asked, and only the parts the provider granted of those asked. The two client
  secrets are `Settables` names declared by the table, so the ordinary secret card asks for each;
  `Step::Grant` files the sign-in card once the client is set, and a failing auth-code
  grant files the same card (`failing.rs`). The act is classed as one that may send, so only a
  device's tap performs it. The portal opens the new consent route in a Custom Tab as it does
  Google's, and ends on the same `suzatary://google/<card>/<outcome>` link, so an APK that was not
  updated still ends a consent in the browser.
- Done (piece g, the deletions of the Google mail path): no deployment syncs by `google` or
  `gmail`, and the parser refuses both by its own unknown-variant error. Deleted: `Sync::Gmail`
  and `Sync::Google`, `Sender::Gmail` and `Sender::Google`, the lieer and Google pullers,
  `io-mail`'s Gmail API client, the Google halves of the older-mail search, the `GMAIL` and
  `GOOGLE` templates with `AccountKind` (`Table::Proton` is the one mail account the catalog
  connects), the Gmail-to-Google move of a connection, `StepShape::GoogleClient` and `AuthCode`
  with their `Step`s, `Fix::GoogleSignIn` and `GoogleClient`, the `/api/oauth/google/*` routes,
  `serve/google.rs` with `Consenting` (`Entering` is the table of open consents), `Begun`, the
  Google words of `refused`, Google's code exchange and its redirect, the client file's reader,
  the dev server of a fake Google's consent page and its browser scene, and lieer from the flake.
  Kept: `Act::GoogleClient` and `Act::GoogleSignIn`, read, printed and drawn as one retired card
  and refused at a tap; `Lacking`'s Google forms, which no card fixes; the Google calendar's
  reader, its client and `GOOGLE_GRANT_<ACCOUNT>`, declared as before so that the store reads them;
  `suzatary mail move-grants` and its readers of the old names. A calendar event for an account
  that holds no Google grant is refused by name, because no card signs it in. `Pending` has one
  implementor, the server's `Entered`. Next: the calendars move to
  `googlecalendar` tables, and `Provider`, `app/google`, the old names and `FixThen::Leave`, which
  nothing builds now, go with that move.
- Done (piece h, the calendars' reader): a `googlecalendar` table reads an account's Google
  calendars. As the plugins' README spells it, the table has no flow and names the grant that the
  account's `gmail` table declares, with its own `purpose = ["read"]`, `parts = ["calendar"]` and
  places, so the account signs in once and the switch asks the owner for nothing.
  `Provider::calendar_table` finds the table that reads an account: the table of the provider's
  calendar bundle that names a grant the account's own table declares. The old reader skips such an
  account, and `plugin sync` removes its old store as that of an account no longer read. One line of the sync says which reader read each account.
  `suzatary plugin compare-calendars --account <address>` counts, for each calendar, the occurrences in the reading window as the old
  reader and the table read them, with the calendar names masked, and fails when a count differs.
  The host admits a table's item only when its actor is the table's name and its calendars are
  named `PLUGIN_<TABLE>_…`, so a component that names `PLUGIN_GOOGLE_…` is admitted by a table named
  `google` alone; the second and third table need the component to take its namespace from the
  table.
- Done (core half, `calendartablename`): contract 0.8 beside 0.7 (`app/wit/v0.7/plugin.wit` is 0.7
  unchanged). `sync` takes a third argument, `table`: the name of the table the instance runs the
  component as, which is what `Allowed::name` holds and so the actor `item::admit` demands. It is a
  new version because a changed function type is a change of the contract, and a `source` built
  at 0.7 cannot take another argument. `mailbox` and `sink` are unchanged at 0.8, since one package
  has one version. `plugin check` needs no new field: it runs the component as the name its
  manifest declares, so tapes stay valid. `item::admit` and `Occurrence::of` are unchanged.
  The plugins repository follows after a core release: it moves its pin to 0.8, and
  `googlecalendar`, `graphcalendar` and `ics` take their `PLUGIN_<TABLE>_` namespace from `table`.
  After that the core drops 0.7 (stage 9).
- Done (piece i, the calendars' reader deleted): the four `googlecalendar` tables read every Google
  account, so the core's own reader read nothing and went. Deleted: `app/google`'s Calendar API
  reader and its Google grant types (`Held`, `Scope`, `Scopes`, `KeptGrant`, `Endpoints`, the
  client names and `grant.toml`); `io-mail`'s `google.rs` and `calendar.rs`; the CLI's
  `commands/calendars.rs` (the sync over `Provider`, the line for each account naming its reader,
  the skip of an account a table reads) and `suzatary plugin compare-calendars`;
  `SourceKey::GoogleCalendar` (`google-calendar:<account>`) with its check in `serve/checks.rs`;
  `GOOGLE_GRANT_<ACCOUNT>`, `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` as declared secrets, their
  help words and `Secrets::google_grant`; `Provider::held` and `reads_google`; the sweep that
  retired a pasted Google calendar link once an account's grant read its calendars; `FixThen::Leave`
  with `After::Leave`, which only it built. The stored values (grants, client secrets, token files)
  stay in the owner's store, and no code reads them. About 2,870 lines left `app/`, and about 250
  came in. `Provider` stays with both arms: the table finders, the insert sinks and the stored
  `CalendarEvent` act match on Microsoft. `app/google` stays as the calendar's vocabulary
  (`CalendarName`, `When`, `Occurrence`, `NewEvent`, `window`, `learn_kept`, the schema, the card
  and read-back types) and the classifier of a pasted Google calendar link. The register that
  held `google-calendar:` keys no longer parses them; `suzatary plugin drop-calendar-health` removed
  them on the deployment, ran once, and was deleted with its function.
- Left for stage 6: item 5 only, and it is not moot. The deletions of item 3 leave the
  client's words and the `suzatary auth` verb as they were.
  4. Done: the client's names are the bundle's (`How::AuthCode::names`), which `Account::table` does
     not rename and `AuthCode::declare` parses in the bundle's namespace, so every table of a bundle
     resolves one client and its two secret cards carry the bundle's words (`Words::of_client`).
     The one deployment that held old spellings was respelled on 2026-12-15, and the verb was
     deleted.
  5. `suzatary auth` has no verb for a table's auth-code grant: the sign-in is the tap, and
     there is no CLI twin of the tap.
- The `google` bundle holds:
  - a `gmail` mailbox over `fetch` (history, `format=raw`, search);
  - a `googlecalendar` source;
  - one grant from an authorization code with PKCE, with its client by grant name;
  - the submission `raw-post` to `messages.send`.
- **lieer is retired.** A `Sync::Gmail` account moves by signing in with Google once, which is
  today's `GOOGLE` path.
- **Deleted:** `Sync` (its last arms), `Sender`, `Provider`, `app/google` (3,714 lines;
  what is general already left in stage 4), `app/io-mail/src/{gmail,google,pullers,older}.rs`,
  the `GMAIL` and `GOOGLE` templates, and the `google_client` and `google_sign_in` acts. Piece g
  deleted what is mail; piece i deleted the calendar reader and `io-mail/src/google.rs`. `Provider`
  and `app/google` stay for what the table finders, the stored act and the cards match on. These
  acts become the generic `oauth-client` and `auth-code` acts over a grant.
- **Risk:** `gmi sync` is two-way and pushes changed notmuch tags back to Gmail as labels. The
  plugin pushes nothing. This stage measures what the box pushes today and says in its
  changelog fragment what stops.
- **Continuity:** the compare. lieer's maildir names files by Gmail id, and the plugin names
  them the same way, so a file that is already held is not fetched again.
- **The existing Google client stays.** Stage 6 does not ask the owner for a new client. It moves
  `CLIENT_ID`, `CLIENT_SECRET` and each account's refresh grant to the bundle's grant names, by
  the same kind of one-time migration as stage 5, with a test. Stage 4 keeps `deleted_client` as
  a class of its generic grant, so a deleted client still files a card that names its fix,
  whatever the provider.

**Stage 7. The `sink` world.** The calendar event inserts (Google, Graph), ntfy and FCM move to
sinks. **Deleted:** `app/io-sources/src/notify/{ntfy,fcm}.rs` and the `NTFY` and `FCM`
templates. `Push` stays the core's printed closed sum.

- **Piece a, done (core: the world, hosted and checkable).**
  - Contract 0.7 beside 0.6 (`app/wit/v0.6/plugin.wit` is 0.6 unchanged). `sink` exports
    `render(object) -> list<request>`; a request is `{ method: post | put, url, headers, body,
    grant }`. GET is not a word of the type. `source` and `mailbox` are unchanged.
  - The manifest field is `reaches = "owner" | "others"` (default `owner`). The host refuses
    `others` on a source or a mailbox, and `plugin check` prints it.
  - `Rendered::admit` is the one door to a `Sendable`: a URL under a declared prefix, declared
    headers, a body of at most 256 KiB and a grant that is declared for `send` and reaches the URL.
    A sink may render at most 64 requests for an object. `Request::admit` for `fetch` shares the
    checks of a URL and of a named grant with it, over the use of the grant (`Reads`, `Sends`).
  - `Prepared::perform` signs in with each grant (`bearer::mint`, once for each grant), claims the
    object in a `Ledger` and sends each request in order. A sign-in that fails takes no claim
    (`Performed::Unsigned`), so the caller may try again. The claim comes before the first request
    leaves, so a half-sent object is not sent again; the read-back finds it. The ledger keys
    a claim by the plugin and the digest of the object (`Dir` keeps one file for each claim,
    a test keeps its own in memory). A refused set takes no claim.
  - `plugin check` holds a sink to a tape with a `[sink]` table: the object, and either
    `[[sink.sends]]` (the requests expected, in order) or `refuses` (the words of the refusal).
    The laws are `replays` (the requests are performed against the tape's answers), `items` (every
    request is admitted and is the tape's) and `deterministic` (a second render gives the same).
- **Left, in this order.**
  1. **Piece b, the bundles** (plugins repository): `ntfy` and `fcm` sinks. Both read the object
     of `app/wit/schemas/push.schema`, decided in piece b0.
     - **Done (b0, core): the object.** One object is one push to one address, in
       `to`: ntfy's topic, or FCM's registration token. A push to three devices is three objects,
       each with its own claim in the `Ledger` and its own result, and a sink renders exactly
       one request for an object. The topic travels in the object, not in a manifest prefix: it
       is a secret, a manifest is public, and a sink imports nothing. A ntfy bundle declares the
       relay's origin as its prefix (`https://ntfy.sh/`), and renders that prefix plus the topic.
       The event `Pushed` has `to` (its key), `at`, `actor` and `Printed`'s `title`, `body`,
       `click` and `tag`; the relay is not a field, because each sink is one relay.
       `Printed::object` prints it, and `prodrome_data::literal::parse_literal` over a closed
       `Table` reads it in a guest.
     - **Left, b:** the two bundles and their tapes.
  2. **Piece c, the core switch: done.** `Notify` renders each `Push` for each address
     (the `ntfy` topic, and `<project>/<token>` for each registered phone, the project read from
     the service key the `fcm` table's jwt-bearer grant names, so one credential signs and addresses) through the sink named `ntfy` or `fcm` in
     `[[plugins]]`, and performs it with `Prepared::perform` over a `Dir` ledger in
     `<state>/sinks/<instance>`. The object holds the instant, so two equal pushes are two
     claims; each object is claimed before it is sent, and a claimed object is not sent again. A `404` for a phone is the only status that
     forgets the device; any other non-2xx is a failure the push reports by plugin name. A
     `[setup]` that says `reaches = "others"` makes the setup conversation's first line say so.
     `notify/{ntfy,fcm}.rs`, `ServiceAccount`, `credentials` and `io-access`'s `tokens` are
     deleted, and so are the `NTFY` and `FCM` templates, `Table::Channel`, `Channel` and
     `[notify].channels`. A box pushes when `[[plugins]]` holds a table named `ntfy` or `fcm`; the
     sink's secret is the fcm table's one jwt-bearer grant (the service key); the ntfy table has no grant,
     and its topic is the secret `PLUGIN_NTFY_TOPIC`, read while the table is declared. The Settings overview draws the
     sink as any plugin's line, in the plugins' group. `[notify] fcm_sender` stays; it is the
     number the portal registers with, offered only while an `fcm` table is declared.
  3. **Piece d, the calendar's event inserts** (Google, Graph), each a sink whose provider
     answer is confirmed by the source reading the event back.
     - **Done (d0, core): the object and the read-back.** One object is one insert into the
       default calendar of one account, `app/wit/schemas/event.schema`: the event `Inserted` has
       `event` (its key), `at`, `actor`, `title`, `when` (as the calendar store spells a span),
       `place` and `attendees`. `event` is the tap's `EffectName`, which the sink gives the
       provider as Google's event `id` or Graph's `transactionId`, so a second insert of one tap
       writes no second event. `NewEvent::object` prints it. The object holds no address: the
       sink's table names, with no flow, the grant that the account's own table declares, as the
       `googlecalendar` reader's table does, so the token signs as that account and the URL
       (`calendars/primary`, `me/calendar`) reaches that account's calendar alone. Each account
       has its own sink table, and the ledger keys a claim by the table. A sink that invites
       attendees declares `reaches = "others"`.
       `calendar::Sent::read_back` judges one read of the account's calendar store: `Found` when
       an occurrence's `UID` is `event`, or `event@` and a domain (Google's `iCalUID` of an event
       inserted under the id `event`); `Waiting` when the read began less than ten minutes after
       the request left; `Unlisted` when the event lies outside the span the read lists; and
       `Missing` otherwise. The `graphcalendar` source must name an event that has a
       `transactionId` by it, or a Graph insert never reads back.
     - **Done (d1, plugins repository):** the `googlecalendarinsert` and `graphcalendarinsert` sink
       bundles and their tapes; the `graphcalendar` source reads `transactionId` as the `UID`.
     - **Done (d2, core, roadmap task `sinkcalendarswitch`): the switch and the deletion.** The tap
       finds the account's sink table as `Provider::calendar_table` finds its reader, both through
       `Provider::table_of` over the bundle name (the table of that bundle that names a grant the
       account's mail table declares, so an account whose calendar is on Google and whose mail is
       elsewhere is found through its mail table's Google grant). It prints the object with the
       instant of the tap and performs it with `Prepared::perform` over the `Dir` ledger in
       `<state>/sinks/<instance>`. A 2xx is "sent, to be read back", a Google `409` is held,
       `Performed::Already` is "sent before, to be read back", and `Unsigned` or another status is
       not sent. `suzatary plugin sync` reads back, after a stored sync of an account's calendar
       table, each calendar card the owner tapped in the span the read lists, and a `Missing`
       insert files one todo on the upkeep chain, under an id of the card. A tap again prints a
       new object with the same `event`, so the provider still holds the event once. Deleted:
       `io-mail/src/graph.rs`, `Google::insert`, `insert_url` and `insert_body`, `Inserted`,
       `Tables::calendar_write` with `CalendarToken`, and the `graph` field of `Acting::Real`.

**Stage 8. The `lookup` world and weather.**

- Web search becomes a `lookup` plugin, and weather becomes a `source` at
  `app/wit/schemas/weather.schema`. The briefing reads the weather store by its registers, as the
  calendar does. The pure `verdict` stays in core, because it is the briefing's policy.
- **Done (8a, core):** the schema (key `place/day`, one `Learned` event, registers `low_c`,
  `high_c` and the five slot lists); `suzatary_io_chains::weather::{Answer, Forecasts}` read the
  store's registers, and `suzatary weather` and the secretary's `weather` verb read the store of
  `Instance::weather()`, this box's and each declared plugin's. A day with no answer reads as the
  line `no forecast: the store holds no answer for <day>.`
- **Done (8b, plugins repository):** the `weather` bundle with its tapes, admitted by
  `plugin check`; the instance declares it, and its store, `cache/plugins/weather/store`, replaces
  the host's.
- **Done (8c, core):** the host's writer (`commands/weather.rs::sync`), `io-sources/src/weather.rs`,
  the wttr.in parser, `WeatherError::Unreachable` and `Instance::weather_store`
  are gone; `Instance::weather()` reads the declared plugins' stores alone.
- **Done, a shared fold:** `Calendar::of` reads the events of `suzatary_store::store::frontier`, the
  function the weather reading uses. It still belongs in the Prodrome's `prodrome-declared` beside
  `Registers`.
- **Done (8d, core: the world, hosted and checkable).** Contract 0.8.1 adds `world lookup`:
  `ask(query) -> list<hit>` with `fetch` as its one import, and a hit is `{ title, url, snippet }`,
  the shape `io-sources/src/web.rs` returns. A lookup answers one reader on demand and stores
  nothing. The change is additive (one interface and one world, no changed type), so it is a patch of 0.8:
  the host accepts every 0.8.x, and a plugin built at 0.8.0 loads with no rebuild.
  - The host runs a lookup on the `source` linker and grant code (`Hosted::Lookup`,
    `prepare_lookup`), with `source`'s fetch prefixes, fetch count, time and body caps. The answer
    holds at most 10 hits of at most 64 KiB, each with an http(s) URL (`Hits::admit`). The host
    refuses `reaches = "others"` on a lookup.
  - `plugin check` holds a lookup to a tape with a `[lookup]` table: the query, `fetches` (how many
    fetches are expected) and `[[lookup.items]]`, or `refuses`. The laws are `replays`, `items`
    and `deterministic`. The tape holds a count of fetches because a recorded fetch holds no URL.
  - The fence fixtures gain a `lookup` guest, so the check has a plugin to run.
- **Done (8e, plugins repository):** the `duckduckgo` bundle with its tapes, at contract 0.8.1. Its
  parse is the one core had.
- **Done (8f, core):** the `web` verb's search asks the declared lookup
  (`Deployed::lookup`, `interpreters::web_performed`), and answers that web search is not set up
  when none is declared. A lookup's pin and bundle hold no schema: `Pin` and `bundled::Files` are
  sums, so a lookup with a schema does not parse. The page fetcher in `io-sources/src/web.rs`
  stays, because a fetch is no search.
- **Deleted:** the DuckDuckGo reader. Stage 8 is done.

**Stage 9. Cleanup.** Drop the last old contract version. Run `context.sh` and record the fall
in the reading set. Look again for any arm of a provider sum that is left.

## 6. What does not move

- **The corpus:** notmuch, the maildir, `state.json`, the triage queue and its dedup. A mailbox
  plugin feeds the corpus, and the corpus is how the rest of the app reads mail
  (`mailreads`, `hashgatedqueue`, `dedupkey`).
- **The protocols and flows:** HTTPS (`Ureq::public_only`), the read-only IMAP client, SMTP
  submission, the three sign-in flows, `Consent`, the secret store and the token store. They are
  general and keyed by data, and a provider is a value of them.
- **Web fetch of one URL.** It is a protocol with no provider. Only search has a provider.
- **The model:** the `claude` CLI and its usage endpoint (`claudealone`).
- **The deployment's own git:** the data repository's remote, and the GitHub mirrors, patches
  and coding sessions under `[repos]` and `[coding]`. These are the box's own code host, and
  their provider part is already data (an origin and a token name). A second forge would be the
  reason for a `forge` world.
- **Proton Drive, for now.** It has no API that a component could call without holding the
  account's decryption keys, and a plugin never holds a secret. It stays the host's CLI behind
  `drive::Port`. That port's conformance laws (`app/connect/src/conformance/drive.rs`) become
  the contract of a later `drive` world, which a Google Drive or OneDrive plugin over `fetch`
  could implement first. Redaction of SSN, ITIN, TIN and EIN stays the host's, whatever
  implements the port.
- **The box itself:** tailnet whois and device push tokens.

**Upstream placement.** The `source` host is general over a declared schema: load a component,
check the Prodrome's laws, and learn its items. So are `plugin-check`'s replay and the `Trial`
laws. They name no Suzatary concept except the `PLUGIN_` credential namespace. They are a
candidate for a Prodrome module (`prodrome-source`) once the grant module no longer depends on
app crates. This plan keeps them free of Suzatary types so that they can move, but it does not
move them.
