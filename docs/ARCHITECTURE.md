# The architecture

This document explains the shape of the system: what the parts are, what each one means, which
crate owns it, and how a fact goes from a mail to a page. Read it before you change something you
do not know yet. `CLAUDE.md` holds the rules and wins where the two disagree.

Suzatary reads its owner's mail, turns what the mail implies into todos, orders the todos by what
they are worth doing, and proposes the acts that only the owner may allow. Four ideas carry it:

- **A store is a set of objects that only grows.** Each object names the objects it was written
  after, and nothing is edited. A reading of a store is a function of the set, a *fold*, so two
  holders of the same objects always read the same thing.
- **A model proposes, and the owner taps.** The triage agent reads hostile mail, so all it can do is
  file a *card* in the Inbox. The secretary may write the todos that the owner asks it for, and it
  files a card for every act that leaves the box. Only the owner's tap performs a card.
- **A phone is a replica.** A device holds the objects itself, folds them with the box's own code
  and works without the network.
- **A todo is priced by what doing it would change**, not by a number somebody chose for it.

## 1. From a mail to a page

```mermaid
flowchart TB
  server["Mail server"] -->|"1 · sync"| maildir["Maildir and notmuch<br/>a cache"]
  maildir -->|"2 · read, inside a fence"| agent["Triage agent<br/>secretary crate"]
  agent -->|"3 · files a card"| inbox

  subgraph data["The data root: the owner's private repository"]
    inbox[("Inbox store<br/>cards and their phases")]
    chain[("Todo chain<br/>life")]
    lines[("Conversations")]
  end

  inbox -->|"4 · objects"| replica
  subgraph tab["The tab, on a phone or a desktop"]
    replica[("Replica<br/>and the core, app/wasm")] --> pages["Pages<br/>app/pages, painted by web/"]
  end
  pages -->|"5 · the owner's tap, signed"| door["The door<br/>app/server, app/api"]
  door --> executor["The executor<br/>the one performer"]
  executor -->|"6 · a todo changes"| chain
  executor -->|"6 · a mail is sent"| out["SMTP"]
  chain -->|"7 · objects"| replica
  lines <--> secretary["The secretary<br/>through the model port"]
  secretary -->|"proposes"| inbox
```

A mail says that a form is due on Friday. This is its way to the Todos page:

1. **Sync.** `suzatary sync` (`app/io-mail`) copies INBOX and the last seven days into the Maildir,
   and notmuch indexes it. The mail is a cache: the server can always give it again.
2. **Triage.** Every five minutes `scripts/hourly-triage.sh` starts a model run. The run reads each
   message that `state.json` does not hold yet. The mail may be hostile, so the run gets the verbs
   of `suzatary mcp` and nothing else.
3. **A card.** The agent asks for a new todo. Its verb writes a `Proposal::Changes` into the Inbox
   store and no todo exists yet. The secretary may later withdraw the card as a duplicate, or put
   a corrected card in its place, with a reason.
4. **To the phone.** The tab pulls the objects it lacks. The core in its worker folds them, and the
   Inbox page draws the card.
5. **The tap.** The owner taps the card. The tab signs a `Tapped` object that names the card, keeps it
   until the box has it, and posts it. The door asks tailscaled who is calling and asks the trust
   rule whether the key may write.
6. **The effect.** The executor (`app/inbox/src/secretary/executor.rs`, run by
   `app/server/src/serve/executor.rs`) performs the card. Here that appends a `Change` to the `life` chain. For an
   email it would look for the message in the account's Sent and, if it is not there, hand the text
   on the card to `commands::mail::deliver`, the one place that names the mail transport.
7. **Back to the page.** The box's event stream says that the chain grew. The tab pulls the new
   object, prices the list again and draws the todo where its price puts it.

A change that starts with the owner is shorter: the page signs an object, the tab holds it, and the
box takes it at `/api/{chain}/objects`. A question to the secretary is a line in the conversations'
store: the box asks the model, runs the verbs the model asks for, and files what needs a tap as a
card.

**What the owner sees** is three centres: the *list* of what is owed (Todos, with its Typst reading
and the calendar), the *Inbox* of what waits for a decision, and the *conversation* with the
secretary (with its memory and its other conversations). Mail, briefings, settings and About stand
beside them. `Route` in `app/pages/src/route.rs` is the closed list. Four things stay out on
purpose. There is no compose box, because it would be a second way to the mail transport. There is
no snooze, because a todo's own curve already says when it matters. There is no dragging into order,
because the order is computed. A push carries a title, a count and an address, never content.

**How a todo is priced.** A todo has no urgency of its own. A *situation* is a fact about the
owner's life with a judged level. A *group* composes situations and other groups, into one root for
each store. A goal reads what it would be with its open work done, held down by what each open todo
leaves of it. A person says levels (the goal now, and with the todo done), and the library works out
the cost that the todo stores. The price of a
todo compares the root as it is now with the root once the todo is done, so a todo with no link has
no price and stands below every priced row. The number is a *fulfillment*: low means urgent. It is
computed by `app/plan` over the Prodrome's evaluator, on the box and in the tab alike. An objective
may refer to a situation of another store by that store's whole genesis; the reference writes
nothing there and never changes how the other store reads. A person's total objective has a private
store of its own, which holds components and no actions: in the store of their todos it would become
that store's root, and the list would change.

## 2. The units

`context.toml` lists every unit with its dependencies.
`scripts/context.sh` prints what each costs to read. A crate depends only on crates below it, and
`members` in `app/Cargo.toml` lists them bottom up. To learn a crate, read its `README.md` where it is
linked here, and otherwise the head of its `src/lib.rs`.

**The Prodrome** (external, <https://github.com/fulfilium/prodrome>). The database: content-addressed
objects, their DAG and its registers (`prodrome-dag`), data and its printed form (`prodrome-data`),
stores of files (`prodrome-store`), the terms and the evaluator (`prodrome-term`, `prodrome-fpl`), and one
todo as a query (`prodrome-reading`). It knows nothing of mail or of Suzatary. Its `SPEC.md` is the
contract. `app/Cargo.toml` and `flake.nix` pin the same revision.

**The model crates**: what things mean. They hold no I/O, no async and no clock.

| Crate | What it means |
|---|---|
| `address` | what counts as an email address, for the application and for the calendar plugin |
| `base` | the names every crate shares: ids, references, chains, zones, refusals, ports |
| `record` | one todo record: its kinds, its fields and its two markup languages |
| `release` | a release, as a todo whose spec composes its items |
| `store` | a store of signed objects and its replica, at any schema |
| [`skeleton`](../app/skeleton/README.md) | a store pulled as names and parents first, its content by name later |
| `signatures` | who may write: trust, devices, signed requests |
| `todo` | one todo as the folds read it: writing one, viewing one, drawing one |
| `plan` | the work of every store as one priced and ordered list |
| `held` | values a model sees only by placeholder: files, uploads, redaction, the leak guard |
| `memory` | words the owner can erase, each sealed under its own key |
| `mail` | one account's mail as the protocols carry it |
| `health` | what went wrong with a source, and which remedy fixes it |
| `triage` | what the box decided about each message |
| `services` | the sources read by a grant beside mail: Drive, repositories, the web, plugins |
| [`grant`](../app/grant/README.md) | the ways to sign in, as machines that do no I/O |
| `google` | what a calendar plugin learned, and what an event to insert holds |
| `connect` | the declared connections and settings, their secrets and checks |
| `inbox` | proposals, taps and phases: a machine that only climbs |
| `conversations` | a conversation's entries and their fold, and the model's port |
| `lines` | the conversations' store: written, held, opened, replicated |
| `topics` | the readings of a conversation that the browser shares |
| `digest` | a conversation compacted into summaries, and the memories recalled beside it |
| `stores` | every store as one row of a table |
| `cards` | the cards the box files on its own, such as a failing connection |
| [`secretary`](../app/secretary/README.md) | one turn of the secretary or of the triage agent |
| `api` | the routes, the gate's decisions and the wire that the box and the browser share |

The `stores!` table stands above `digest` because its rows name the event type of every store below
it. The in-memory test store is there too, because it takes its lock from that table.

**The interpreters**: how the box does what a model crate describes. They decide nothing. `os`
(files and locks), `io-access` (subprocesses, HTTP, secrets), `io-local` (the box's own documents),
`io-typeset` (Typst), `io-chains` (stores on disk), `io-model` (the `claude` CLI), `io-mail` (IMAP,
SMTP, notmuch) and [`io-sources`](../app/io-sources/README.md) (Drive, GitHub, the web, push). Start
at `io-access/src/run.rs` (every subprocess), `io-chains/src/objects.rs` (a store on disk) and
`io-model/src/model.rs` (the model port).

**The programs.**

- **server** (`app/server`): the HTTP shell. It is handed a built `State` and never reads the
  instance file. Start at `serve/table.rs`, the one table of routes, then the handler you change. `serve/executor.rs` performs a tapped card.
- **[cli](../app/cli/README.md)** (`app/cli`, the binary `suzatary`): one module for each verb, in
  `src/commands/`; `src/verb.rs` is the argument tree and the one `match`. It owns the runtime, the
  instance file (`instance/`), the run of the server (`commands/serve.rs`) and the operator's tap at a
  terminal (`commands/tap.rs`).
- **[plugin](../app/plugin/README.md)** (`app/plugin`): the host of WebAssembly components declared in
  `app/wit/`. Each call gets a fresh store, a time and memory budget, and only the addresses its
  manifest names. [plugin-ics](../app/plugin-ics/README.md) is the calendar plugin, and
  [plugin-fence](../app/plugin-fence/README.md) is a hostile one that tests run against the host.
- **[tooling](../app/tooling/README.md)** (`app/tooling`, the binary `train`): the repository's own
  tool: the gate's verdicts, the release, the data push, the context table.
- **[testkit](../app/testkit/README.md)** makes the fake programs and scratch directories of tests, and
  **script-guards** holds the tests of `scripts/`.

**The browser.**

- **[pages](../app/pages/README.md)** (`app/pages`): each page as a `viewtree` program, a state, a
  `step` and a view. `viewtree`, `tiles` and `prosopon` are the page framework,
  <https://github.com/fulfilium/prosopon>, pinned by revision. `desk.rs` holds the app's tiles.
- **[wasm](../app/wasm/README.md)** (`app/wasm`): the core as the tab runs it, the Prodrome at this
  application's schemas, so that the tab and the box give the same answers.
- **[web](../web/README.md)** (`web/`): the TypeScript that touches the browser, one esbuild bundle
  with no npm package. `src/shell/` and `src/app/` hold what stands around a page. `src/prodrome/` hosts
  any store's replica on a device (the log, the content, the pull) and names no type of this
  application; `src/stores/` holds this application's stores, their questions and the worker that
  answers them. `src/prosopon/` paints the pages' patches, and `scripts/web-inputs.sh` writes it from
  the pinned framework. `docs/WEB-SPEC.md` is its contract.

  The pages' programs run on the page's own thread, and the core and its replicas run in a worker. A
  page in the worker would wait behind the core's store work before it could answer a press, and an
  event's `preventDefault` must be decided while the event is dispatched. The tab therefore loads two
  wasm modules, `views_bg.wasm` for the pages and `prodrome_bg.wasm` for the core. They stay two
  because each thread compiles only the code it runs.

  A page's Typst compiles on the page's thread too; only the editor's has a worker. The first compile
  in a tab holds that thread for 0.3 to 0.6 s (desktop Chrome slowed four times, not measured on a
  phone), so a motion starts only after its Typst is shown.

  Each tab runs its own worker, and so its own core. Two tabs of one device share the log in
  IndexedDB: a message between them only says that the log grew, and each tab reads the new frames
  itself. The content store and the browser's HTTP cache are caches of literals by name, so they
  never hold a wrong value.
- **android** (`android/`): a portal, a WebView onto the box over https with no credential. Native
  code exists only for the operating system's features: links, push, the share sheet, the widget.

**The deployment.**

- **scripts** (`scripts/`): the operator's shell. A decision over data is a verb of a binary, never a
  script's. `merge-gate.sh` is the gate, `deploy.sh` the deploy, `hourly-triage.sh` the triage pass,
  `tool-guard.sh` and `triage-fence.sh` the agent's fence, `wire.sh` and `gen-tokens.mjs` the generators.
- **nix** (`flake.nix`, `nix/`): the packages, the dev shells (`.#triage` is the operator's) and the
  units. `nix/units.nix` holds the units as data. The owner's units are `suzatary-web`,
  `suzatary-triage`, `suzatary-plugins`, `suzatary-mail-idle`, `suzatary-roots`, `suzatary-follows`,
  `suzatary-measure` and `suzatary-nightly-gate`, held by `suzatary-app.target`; two options add
  `suzatary-vault` and `proton-bridge`. Another Linux runs the same Nix-built units as NixOS,
  not a container or a bare binary, because this keeps one definition of each job, of the deploy and
  of the rollback.

A deployment is two repositories. This one names no user, path or store. The owner's private one
holds the data, `instance.toml` and a lock that pins this one, never the reverse. A deploy is a
commit there, made by `scripts/deploy.sh`.

**The manuals** are read at run time: `OPERATOR.md` is the triage agent's and `SECRETARY.md` the
secretary's.

## 3. The stores

Every store is one row of `stores!` in `app/stores/src/stores.rs`. Its tier says where it goes:
*pushed* (committed to the data repository), *local* (on the box and in the vault) or *cache* (built
again by a sync).

| Store | What it holds | Tier |
|---|---|---|
| chain (`events/`, `events-suzatary/`) | the owner's todos (`life`) and the system's own work | pushed |
| inbox | each proposal, and how far it has come | pushed |
| lines | the conversations, every word sealed | pushed |
| line keys | the keys of those words; destroying one erases its words | local |
| memory, memory texts | which facts the secretary keeps, and their words | pushed, local |
| digests, digest texts | the conversations' summaries, and their words | pushed, local |
| decisions | the recorded decisions | pushed |
| topics, topic-aliases | the topics on the secretary's rounds and notes | local |
| asks | each request a person makes of the box that is no card's answer, and what the box answered | local |
| plugin | what a plugin learned, at the schema it declares | cache |
| triage (`state.json`) | which messages were decided, by keyed name | pushed |
| requests | each signed request the box performed | pushed |
| local, uploads, kept | the box's own files, the owner's uploads, the files a verb kept, for the model or for the owner to open | local |

A device holds the Inbox whole. Of every other store it holds the skeleton and some of the content:
a reading over them gives what the box would give at the same skeleton, or names the content it
waits for; it never gives a partial answer. Held by `app/stores/tests/chain_skeleton.rs`.

## 4. The laws a change can break

Each law names the mechanism that holds it. When the mechanism refuses your change, the change is
wrong, not the mechanism.

**Meaning**

- A todo's history is one fulfillment function. A later event never changes how an earlier moment
  reads. Held by the Prodrome's laws and by `suzatary verify --pins`.
- Order is causal and time is data: ancestry alone decides what a write supersedes. Two concurrent
  writes to one register are a conflict, shown whole, never a winner. Held by `prodrome_dag::fold`
  and its laws.
- One evaluator prices, on the box, at the terminal and in the tab. Held by `web/test/wasm.test.ts`
  and the Prodrome's frozen conformance vectors.
- Low fulfillment is urgent. Never flip the renderer.
- A card's phase only climbs. The executor is the one performer of a tap, and no effect runs under
  the store's lock. Held by `app/stores/tests/executor.rs` and `inbox_schema.rs`.
- One box performs effects. A claim on a round is a hold on that box
  (`app/lines/src/secretary/run.rs`), so two boxes that perform from the same stores could each answer
  a question and each send a message. `<data>/FETCHER` names the one box.
- A stored format is frozen once shipped; evolution adds kinds. Held by the `.golden` files beside
  the crates that store (`app/lines/tests/stored.golden`, `app/inbox/tests/inbox_events.golden` and the
  others) and by `suzatary verify --pins`.
- A kept reading is the reading computed again, so nothing marks one stale. It takes one of two
  shapes. A `Table` (`app/base/src/table.rs`) keeps a pure function's answers by a name of what the
  function read: a store's version, a text, files as they stood. What an erasure empties is not in
  that name, so its holder drops the entry. Or the value that owns what was read computes the reading
  when first asked, as a chain's `Readings` (`app/signatures/src/chain_set.rs`) does for each stretch
  between two event dates; a write makes a new value. An answer kept for a length of time (a GitHub
  token) is neither: its source cannot say whether it moved. Held by the law in `table.rs` and
  those in `app/stores/tests/chain_set.rs`.

**Authority**

- The triage agent cannot send and cannot write a chain. Its verbs take an `Agent` record with no
  field that sends. Held by the `compile_fail` doc tests in `app/secretary/src/agent/record.rs`, the
  snapshot `app/secretary/tests/mcp-surface.json` and the fence `scripts/tool-guard.sh`.
- Only the owner's tap performs a proposal, through a `Tap` that `Tap::of_stored` mints from an
  object the door took. Held by `app/cli/tests/writes.rs`.
- The secretary's verb list is closed. Held by `app/secretary/tests/secretary-surface.json`.
- An address is not an identity: every request asks tailscaled whose peer it is, and loopback never
  writes. Held by `app/cli/tests/writes.rs` and `app/cli/tests/gate.rs`.
- A page writes only by handing over signed objects, to `POST /api/{chain}/objects` or
  `POST /api/stores/{store}/objects`. The other POST routes take an error report, a device's request
  to be trusted and a device's report, and none of them writes a chain. Every object taken asks
  `Trust::admits`. Held by `app/cli/tests/writes.rs` and `app/cli/tests/signatures.rs`.
- A secret is set by a tap and never read back. A probe never demands a login: `Consent` has two
  constructors.

**Content and escaping**

- A writer's markup enters through `MarkupSource::checked` and compiles in the closed world
  (no `html`, no `plugin`); data enters through `escaped`. Held by the escape's laws and the
  decoration's `every_row_renders_verified`.
- The browser has three doors: the DOM (`web/src/view/dom.ts`), Typst's HTML through
  `web/src/rich.ts`, and the generated decoders. Held by `scripts/web-static.sh`.
- Every wire type is declared once, in Rust: `app/api/src/wire.rs` names the routes' and
  `app/wasm/src/surface.rs` the core's answers in the tab; the TypeScript is generated.
  `scripts/wire.sh` writes it into `web/src/wire/generated/`, which git ignores, and the type
  check reads the page against it.
- Every identity number is redacted before a model sees it. Held by the redaction laws in
  `app/held/src/redact.rs`.

**The repository**

- Nothing personal is in a tracked file. Held by the leak guards
  (`app/cli/tests/guards/leak.rs`, `scripts/public-tree.sh`).
- A unit's USE stays within `budget.use`, or the unit is listed in `budget.over_use`.
  Held by `app/cli/tests/guards/context.rs`.
- A change lands as a pull request: GitHub runs the tree half of `scripts/merge-gate.sh`, the
  maintainer merges, and `scripts/deploy.sh` runs the live half before it pins a revision.
- An `app/` or `web/` change adds a fragment, `changelog.d/<branch>.md`, that the release cut
  folds. Held by the gate's `changelog` step, which reads the tree with the cut's own code.

## 5. Where to look next

| To | Read |
|---|---|
| write code here | [`AGENTS.md`](../AGENTS.md), and for TypeScript [`TS-STYLE.md`](TS-STYLE.md) |
| change a page | [`app/pages/README.md`](../app/pages/README.md), then [`WEB-SPEC.md`](WEB-SPEC.md) |
| add a route | `app/api/src/wire.rs`, then `app/server/src/serve/table.rs` |
| add a verb for the secretary or the agent | [`app/secretary/README.md`](../app/secretary/README.md) |
| connect a new source | [`app/plugin/README.md`](../app/plugin/README.md) |
| change what is stored | `app/stores/src/stores.rs`, then the Prodrome's `SPEC.md` |
| change who may do what | [`SECURITY.md`](../SECURITY.md) |
| know why a rule is as it is | `suzatary decision list --store memory --grep <word>` |
| see what is being designed | `docs/design/`, listed in [`docs/README.md`](README.md) |
