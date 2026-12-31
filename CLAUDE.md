# CLAUDE.md — Suzatary

The owner's secretary system: FPL-driven typst todos + autonomous 7-account mail
triage on this box (the fetcher). Three Claude roles: the **main assistant
session** (full tools, talks to the owner), the **5-minute triage agent**
(MCP-restricted; manual `OPERATOR.md`), and the **secretary** (a conversation
in the app; manual `SECRETARY.md`), trusted to
author as `assistant` and still unable to send. This file is the constitution:
the rules a session obeys on every turn. [`AGENTS.md`](AGENTS.md) is the style
guide for the Rust, the TypeScript, the comments and the written English. The
private history, verbatim, lives in the deployment's data repository,
`docs/CLAUDE-history.md`: grep it before assuming something was never tried.

**The project's memory**: each rule's history is a decision in `memory/`, named
by `(→ id)`; AGENTS.md's "The project's memory" says how to read and propose one.

## The core principle

**Nothing load-bearing is left to memory or discipline.** Every invariant lives
in a mechanism — a type, a test, a gate, a lock — and what cannot be
mechanized (irreversible or outward-facing acts) gets the owner's explicit
confirm. Everything below derives from this.

## Code (the principle applied to programs)

- The code follows [`AGENTS.md`](AGENTS.md): sums over records with a flag,
  smart constructors, total functions, exhaustive matches, a pure core with
  effects at the edge, typed errors, no backward compatibility (its §10;
  → `movetonew`). Tools are pinned in the flake (`.#triage` is the operator
  env).
- **The language is Rust**, rustls and never OpenSSL, and ONE of it (→
  `rustlanguage`). **A data push verifies the data, never the code**:
  `train data-push` runs no cargo and builds nothing (→ `datapushverifiesdata`).
  Per clone: `git config blame.ignoreRevsFile .git-blame-ignore-revs` (→
  `blameignorerevs`).
- **The web app is held to the same standard**: a page is a `viewtree` program
  in `app/pages`, and the TypeScript paints the patches it returns; the web's
  laws are its tests (`docs/WEB-SPEC.md` holds the three doors and the laws no
  test can check), and the cast ceiling in `scripts/web-static.sh` only moves
  down (→ `purepages`). The TypeScript follows `docs/TS-STYLE.md` (→
  `tsstyle`).
- **The look is the owner's design system**, `@local/typst-design`;
  `app/pages/src/look.rs` is the one `Look` the page's tokens are written from,
  and `tokens.typ` names each colour role of the app's own, which
  `scripts/gen-tokens.mjs` prints. Keep no second definition of a colour, mark
  or template; HTML pages carry classes, not colours (→ `designsystem`).
- **The record is the app's**: `app/record/src/record.rs` holds `Record`, its
  vocabulary, the `mk_*` constructors and the two source languages
  (`MarkupSource`, `StringSource`) (→ `recordisapp`). A `MarkupSource` has
  three doors: `checked` (a writer's markup, compiled in the CLOSED WORLD and
  passed by the tripwire), `escaped` (DATA, chosen by the field) and
  `from_chain` (stored bytes) (→ `markupdoors`). On a SHIPPED kind `""` means
  absent, never `None`. Every fold is a projection of the core's registers,
  read once per instant by `believed::Believed`; nothing reads the
  linearisation as an order between a todo's registers.
- **No JSON for todos, anywhere in the repo**: the chain is the database; the
  JSON that exists is not todos (`state.json`, mail dedup). Every other store
  is a prodrome of its own schema, and none writes to the TODO chain: the
  secretary's memory with erasable words (→ `secretarymemory`), its digest (→
  `digests`, `compactasking`), the conversations (→ `conversationsstore`),
  their words sealed per slot (→ `lockedwords`; after a change to the
  redaction rules, run `suzatary secretary migrate-scrub`, → `migratescrub`),
  and the recorded decisions (→ `recordeddecisions`). An erasure and a
  migrate-scrub empty every holder in `secretary::holder::Holder` before the sweep
  destroys a key; the erase card names each holder out of the box's reach
  and how long its copy stays, and a replay keeps only a status and a digest.
- **A change lands as a series, not a monolith**: one logical change per
  commit — the primitive, the operation, the route, the wire, the page, the
  docs — each buildable and tested on its own, because a commit of thousands
  of lines cannot be bisected or explained by `git blame`. A single-commit
  branch is fast-forwarded, not merged with `--no-ff`. An agent brief says
  this in as many words.
- **An agent can read what it changes**: `context.toml` names the units, and
  `scripts/context.sh` prints what each costs to USE (README and public
  interface, ≤ 25k tokens) and to DEVELOP (≤ 500k). The goal is no unit over
  either, and the table names each unit still over. The gate refuses a unit
  that crosses the USE budget (the units over it before the check stand in
  `budget.over_use`), and the shipped wasm modules' brotli total against one
  ceiling that stands for a phone's first load. It keeps no other budget: a
  limit stays only where a person would feel it (→ `contextbudget`).

## Semantics (the FPL layer)

- **A todo's history is one fulfillment function**: every transition is a
  `Piece` of one `Piecewise` derived by `flatten`, never authored. Pricing a
  todo by its bare spec is a bug. Append any later event and every earlier
  moment reads the same (→ `onefulfillment`).
- **ORDER IS CAUSAL, TIME IS DATA**: ancestry alone decides what a write
  supersedes; `at` is data. No clock decides who wins; concurrent writes to
  one register are a conflict to show and settle (→ `ordercausal`). A
  `Change` rests on its todo's HEADS (→ `changeheads`).
- **The inbox is a schema of its own, a machine that only climbs**: one
  inflationary state register, a `Phase` ordered by "further along"; a
  proposal in conflict performs nothing, and `submit.lock` covers only the
  append of an outcome to a card that still takes it, never an effect (→
  `inboxschema`). A proposal is priced by the todo
  it serves, through `chain_set::ChainSet` (→ `proposalpriced`). A remember
  card names its words and never holds them (→ `remembercard`).
- **A register holds its frontier** (`prodrome_dag::fold`): the writes to one
  (todo, kind) that no later write to it descends from. One candidate is a
  value; more is a CONFLICT the app shows WHOLE and the next write settles.
  Nothing picks a winner: a conflict prices as its most urgent world
  (`Least`), and a reading that can show only one record takes the candidate
  of the least object name and says so. The fold is a monoid action
  (`extend`, law-tested); no read path keeps state.
- **One todo as the folds see it is one query**, `prodrome_reading::view`, the
  same reading on the server and in the browser (→ `onequery`).
- **The % IS a fulfillment: LOW = urgent**, sort ascending. Conjunction = power
  mean, p = −4 — read p_mean as a graded ∀—∃ quantifier, not a
  connective (⊤ is no unit: a Flat(1.0) member dilutes, test-pinned). Parent
  value = offset δ∈[−1,1], corrected form x·(1−|δ|)+max(0,δ). ⚠️
  Never re-flip the renderer; if data looks inverted, ask the owner.
- Deadlines bound WHEN, not stakes: missing-it-hurts → low %; merely moot
  (forms, small recoverable costs) → floor ~70% even on the last day.
- **THE SCALE HAS ANCHORS**: 10: life-threatening, this hour. 20: an
  irreversible legal or financial blow tomorrow. 35–45: a real consequence
  within weeks (a government filing). 50–65: work that matters this month.
  70–85: errands, forms, habits. 90+: parked. Every writer prices against the
  table in OPERATOR.md and SECRETARY.md, never by feel (→ `scaleanchors`).
- `waitingOn` only when nothing we can do — one unblocking email from us
  means `none`. Meetings are never todos (test: anything owed AFTER it ends?);
  recurring-but-never-done items (a standing feedback request) aren't either.
- **One evaluator prices**: the Prodrome's Rust core. Its conformance vectors
  are FROZEN: a disagreement is a finding, never a file to refresh. Here,
  `suzatary verify --pins` holds each chain to its pin in `pins.toml` beside
  the instance file: its stored format, its DAG, its pinned heads and its
  prices; the merge gate's live half runs the candidate's verb (→
  `oneevaluator`).
- Typst only DRAWS a fulfillment the core wrote in: the number on a page, in a
  block and in a briefing is one `prodrome_reading::view::entries` call, and
  `suzatary todos open` prices with the same function. A todo has no PDF (→
  `nopdf`).
- Term algebra: atoms `Flat|Decay|Curve`; ops
  `Conj|Offset|Gate|Importance|OffsetBy`; temporal `Shift|Within|After`;
  `Piecewise` for a todo's whole history; event Env `Completed|Cancelled`.
  Semantics: the Prodrome's SPEC.md §7 (github.com/fulfilium/prodrome),
  and a private research repository. Terms never hold callables. A Cancelled upstream
  prices as moot (1.0) and MUST be surfaced by reporting, never silently. Never
  trust compile-time numbers: reads come from the chain (`fold::content`,
  `specs`, `env`; absence in the last IS openness) and typst is render-only.
- Semantics, not just evaluation, are pinned: the Prodrome's
  `core/tests/all/calibration.rs` (monotone / spanning / smooth / toward-the-forbidden-failure). Known shape:
  strict p over a long `Within` window is a cliff — strictness goes inside
  horizons, and the meta-conjunction across them takes p = 0.

## Limits (stated, not hidden)

- **A price orders the todos of one store.** It is not a level on the anchored
  scale: it moves toward 1 as a store gains goals. Each store is priced under
  its own root, so where `todos open` lists several stores together, the order
  between two stores does not say which matters more.

- **One writer model, over a DAG**: every writer (the box, the phone, the
  agent's run) appends a `Change(genesis, deps, event)` over its todo's HEADS
  in the replica it holds. Heads are SETS everywhere and nothing joins them.
  Legacy envelopes are read forever and written by nothing; an empty store's
  first write is a `Genesis`. An append rereads the whole store (about 250 ms)
  (→ `onewritermodel`).
- **Wall clocks.** `at` is the writer's clock, and nothing clamps what a phone
  claims. An instant is a UTC point in time; a DAY is the owner's, in
  `[persona] zone`. A wrong clock produces a future-dated object, which
  `verify` reports and nothing rewrites; a fold reads events with `at <= t`.
  Equal-instant contradictions resolve deterministically but arbitrarily, by
  canonical print. `signatures::CLIENT_MIN` refuses an older bundle with 426 (→
  `instantsutc`).
- **Sampling.** `Within` is evaluated at 65 evenly spaced points; a composite
  term's curve (Conj, Offset, Gate, Shift, Within, Importance, After) is drawn
  from 96 samples plus its transitions, and its knots say `exact: false`.
  Flat, Decay, Curve and Piecewise of those are exact.
- **Signatures are the deployment's, from `[signatures] root`**: every writer
  signs, every write route asks `Trust::admits`, the one door, and the
  readings still fold under `Untrusted`. A key is revoked at the terminal alone
  (`suzatary device revoke`), which drops its push tokens and refuses the tailnet
  node it last asked from, unless a trusted key still asks from there, until
  `device admit`; the wipe (`410`) clears the tab's copy and the portal's native
  stores. Removing the device from the tailnet is still the real cut-off: its
  login can join again as a new node. A tab that has not
  heard the box for `lease.DAYS` days and holds no unsent act wipes when it next
  runs, and then downloads the whole store again (a cold sync, slow: todo
  `coldsyncslow`); until then, and on a phone whose page never runs again, the
  synced words sit unencrypted in its storage, behind the phone's own lock alone.
  A public store holds no signature or key object: the push right proves its
  writes (→ `signatures`).
- **Ancestry is a bitset per object** (`prodrome_dag::registers`): per
  (genesis, todo) for changes, over every object for legacy ones — O(n²) bits
  for a legacy store, fine at thousands; the core states the same limit.
- **Trust is a set of names.** A chain's untrusted actors are the whole
  policy: no per-event trust, no capability, no revocation. One rule, the
  core's `binds`, applies it, through the host's `Policy<E>` over a store's
  schema; `chains::ChainPolicy.untrusted` is this deployment's, one per chain.

## Evidence (the principle applied to claims)

- **"Found nothing" requires "here's what I searched."** The routine sync is
  INBOX + 7 days; anything older or elsewhere needs the secretary's
  `search_older` (→ `syncanddeepsearch`). The queue is HASH-gated, not
  read-flag-gated (→ `hashgatedqueue`). Sent = continuous everywhere. **Junk
  syncs only where an account names it in `inbox_folders`** (else the monthly
  `junksweep`). Every folder an account declares syncs on its own, and one the
  server does not list fails the account by name. A folder is not an account.
  `suzatary mail idle` only triggers the 5-minute timer early (→ `mailidle`).
- Read full bodies (`suzatary show` strips HTML); never truncate. Never read
  suppressed stderr as a negative result.
- **The open list is swept, by proposal**, once a day after `review`: the
  round reads the whole open list and files cards that close one todo or
  reprice one situation, each with a `why` and the evidence it rests on: a
  later `mail:`, another open todo that asks for the same, or the todo itself
  when the day it names is past. Its one other write ends a standing card that
  a later mail, shown for that card, says is over. Age is not evidence, and an
  answered question is not put again until a todo it names says something new
  (→ `opensweep`).
- `state.json` (root) is the sole dedup authority; notmuch tags aren't truth.
  It holds only an HMAC per message; the rest is box-local `local/mail.json`
  (→ `dedupkey`).
- **Probes never demand logins**, and that is a TYPE: `Consent` has two
  constructors, `given_at_a_terminal` and `given_by_tap`. A search of older
  mail `EXAMINE`s, so it cannot mutate the server (→ `consenttype`).
- Facts that look wrong but aren't: `mbsyncrc`'s `Patterns` ↔
  `inbox_folders` must match (test-pinned, `app/cli/tests`); briefing cron
  hour is UTC on purpose (10:03 UTC is the owner's early morning).
- ⚠️ Every nix devShell exports `SOURCE_DATE_EPOCH=315532800`, and typst
  honours it in `datetime.today()`: inside `.#triage` today is 1980-01-01 to
  typst, so every date it compares with today is wrong. Every typst the box
  runs unsets it; clear it before believing a `typst query` result.

## Irreversibles (the principle where mechanisms end)

- **Every outbound email: show the owner final recipients/subject/body, get
  explicit confirm of THAT text.** "Send it" never carries to a new draft. Same
  for rebuilds/sudo/service changes — capability (passwordless sudo) is not
  permission. All 7 accounts send (the plugin accounts by their tables' submissions, Proton
  Bridge); Bcc unsupported by design.
- **Sending is structurally human-only, as a TYPE**: the agent's verbs take an
  `Agent` record, whose fields hold no `Notify`, no `Whois` and nothing that
  sends, so a send verb would not compile (one file per effect and per record,
  as `app/secretary/src/agent/record.rs`; its `compile_fail` doc tests and the
  field-by-field destructuring are the pin; the verb list's snapshot is
  `app/secretary/tests/mcp-surface.json`). `suzatary_io_mail::corpus::Operator`
  holds no send path either. `suzatary send` over `suzatary_io_mail::smtp` is
  the one command that reaches outward, and the SMTP grant is a separate consent
  from the IMAP one, in a separate slot, so a leaked IMAP token cannot send;
  Gmail's one grant reads and sends, so its sign-in card counts as one that
  sends (`Sending::of`). Do not "helpfully" add a send MCP tool.
- **The secretary proposes and the owner taps**: only a signed `Tapped` object
  that the inbox's door took turns a proposal into mail, and the executor
  performs it through a `Tap` that `Tap::of_stored` mints at the device seat;
  the door refuses a card that sends to the root key, and the tap names a card,
  never a body. Exactly ONE file names the transport,
  `commands::mail::deliver` (→ `secretaryproposes`).
- **A proposal carries its reasons and can be answered no**: `why` and
  `sources` are required, and dismissing sits behind the same `Tap`. `suzatary
  tap` is the operator's tap at a terminal, and the inbox's door refuses it on
  every card that sends (→ `proposalreasons`).
- **A proposal can be the box's own act** (`Consent`, `Secret`), performed by the
  same `Tap` through `Perform`, held in no record (→ `boxacts`).

## Containment (the agent reads attacker-controlled mail)

Threat model: an injected email can at worst mis-triage or write bad todo text
— never shell/network/credentials/outbound.

- **The fence is `scripts/tool-guard.sh`**: a PreToolUse hook, matcher `.*`,
  that permits `mcp__suzatary__*` plus `ToolSearch` and exits 2 on everything
  else, INCLUDING tools that do not exist yet. ⚠️ `permissions.allow` is NOT
  an exclusive allowlist. ⚠️ Never deny `ToolSearch`: the verbs are DEFERRED
  tools loaded through it (→ `toolguard`).
  The fence closes what the agent can call, and `crossSessionInbound: "refuse"`
  in `.claude/triage-settings.json` and in the model calls'
  `.claude/secretary-settings.json` closes what other Claude sessions can say
  to it.
- Containment is aimed at the AGENT: it lives in
  `.claude/triage-settings.json`, filled and probed by `scripts/triage-fence.sh`
  and passed with `--strict-mcp-config`, never in `.claude/settings.json`,
  which every interactive session loads (→ `fenceattheagent`).
- Removal is checkable; a blocklist is not. The write verbs round-trip what
  they render and refuse a difference, and the agent's markup compiles in the
  closed world, where `html` and `plugin` do not exist. Its text stays
  provisional: `(unconfirmed)` and served as SOURCE until `suzatary todo
  confirm` (→ `closedworldmarkup`).
- **The fence has a type behind it**: `suzatary mcp`'s verbs are pure handlers
  over an `Agent` record with nothing outward; the verb list is closed and
  snapshotted; every write's actor is the constant `agent::WRITES_AS`.
  `tool-guard.sh` stays as the belt (→ `agentrecord`).
- **Agent content is MARKED, not hidden**: every reader tags a triage-authored
  todo `(unconfirmed)` where it stands, never moved or sunk. Confirmation is
  `suzatary todo confirm <id>`, human-only, with no MCP twin (→
  `markednothidden`).
- ⚠️ **The agent's writes do not reach a chain; they are cards**: the agent
  holds the secretary's verb types, its `Holds` files a `Proposal::Changes`
  card, one per todo, and only the owner's tap performs it. It reads the chain
  and never writes it (→ `triagecards`).
- **The secretary reviews the triage cards**: it withdraws duplicates and noise
  with a REQUIRED `why`, corrects what a card says where its sources show it
  wrong, leaves the rest for the owner, and never performs one; the next brief
  offers each withdrawal back as a card the owner's tap applies
  (`secretary::undo`; SECRETARY.md; → `secretaryreviews`).
- ⚠️ **A request from this box is local wherever it dials**: the gate answers
  this box's own node as `Local`, which reads and never writes; a failed lookup
  refuses (→ `localnode`).
- **Replica writes widen none of it.** `POST /api/{chain}/objects` needs a named
  tailnet peer in `web.act_as` and the CSRF triple; loopback may not write. The
  client gains `at` and the ORDER, both always data (SPEC §1). It does not gain
  the ACTOR (the box refuses any object whose event names an actor other than
  the poster's mapped one, so a page cannot write as `triage`) nor a name (the
  box rehashes every literal by REPRINTING it).
- `Read(<glob>)` scoping is enforced; `Bash()` and `Edit()` argument scoping is
  NOT. Remaining layers, each live-fire tested: the edit-guard hook and the
  data push's allowlist (→ `fencelayers`).
- Agent runs are STATELESS by design (→ `statelessagent`). The agent reads the
  secretary's memory in the owner's words alone and never writes it (→
  `agentreadsmemory`).
- **Proton Drive is the secretary's by permission**: a closed enum of two reads
  and two writes, `[secretary] drive_allow`, and every SSN/ITIN/TIN/EIN
  redacted before a model sees it; the triage agent gets no Drive (→
  `protondrive`), matched over one normalised copy of the text, whatever its
  digits, dashes or spaces. A PDF or an image reaches the model as itself
  unless its text names such a number or the PDF holds a form (→
  `filesasthemselves`). A file the owner sends that names one is kept private
  in the vault folder, on the owner's say (→ `vault`). A revealed held file leaves the
  app only by the owner's tap on its save link.
- Secrets never in git, URLs, logs or transcripts: static → secretspec/pass
  (audited), rotating caches → owner-managed, vaulted. SSN/TIN never in this
  repo; resume_typst/thesis are PUBLIC.
- ⚠️ **A plugin's manifest is its whole grant**: a WebAssembly component of
  one world of `app/wit/plugin.wit` (`source`, `mailbox`, `sink`), with no WASI
  filesystem or sockets, credentials resolved by the host, origins allowed by
  its manifest, and every call bounded (→ `plugins`). The calendar is the
  first; its titles are tainted, its store is cache tier, and nothing writes
  from it to a chain (→ `calendarplugin`).
- ⚠️ **A coding session is the owner's tap, and the routine's brief is the
  fence**: the secretary only proposes a `Task`; the box never merges, builds
  or promotes a cloud branch, and `scripts/deploy.sh` stays the only deploy
  (→ `codingsession`).
- ⚠️ **The app talks to Claude alone, through the `claude` CLI**; the model is
  a PORT in the core, and changing a model is an edit of the instance file (→
  `claudealone`).
- ⚠️ **The app may set a secret, and may never read one back**: a tapped
  Secret card with a `Settable` name, the value on stdin and `Secret`-wrapped,
  the writing capability in no record (→ `settings`). The box files its own
  setup cards: a declared secret that does not resolve (→ `noticedsecret`), a
  failing connection by its class (→ `failingconnection`), a model when none
  answers (→ `modelbootstrap`); a connection is a template read back out of the
  instance (→ `connections`), and the settings page is read-only (→
  `settingspage`).
- ⚠️ **A secret is asked for in the Inbox, never in a chat**: the tap is the
  write, and the value has no field in any type. Nothing in a session ever
  needs a secret's VALUE, only its name — if a step seems to need one pasted
  here, the step is wrong (→ `secretask`).
- **The code repository holds nothing personal, mechanically**: the guards
  check every tracked file against box-local term lists (→ `nothingpersonal`),
  the leak guard checks the public tree (→ `publictree`), and every published
  byte is plain text both checks read or is admitted by digest at a terminal
  (→ `publishedplaintext`). `memory/` is published, so the same guards read it.
  The terms are the box's alone, so before a merge the maintainer runs
  `scripts/pr-scan.sh <pr>` on the box, which prints each hit's place and never
  the term. **An admission is a person's word about BYTES; its path says where
  they stand today**: to move an admitted file, move it, its line and its
  fingerprint, nothing more.

## Operations

- **One fetcher** (named in `<data>/FETCHER`; `suzatary up` refuses elsewhere) —
  activation, not restoration, is what splits brains. The lock is
  hostname-based: accident prevention, not adversary-proof (a clone named
  exactly as the fetcher would pass).
- Recovery = restore key (the owner's LastPass) + one Proton login:
  `bootstrap-box.sh` beside the daily encrypted vault on Drive, seven kept (pass
  store, GPG, OAuth caches, Bridge state, assistant memory; never transcripts
  or mail). Docs live at Drive `/shared-with-me/the owner Documents`.
- Triage auth: ~1-year `claude setup-token` in pass (re-mint ~Aug 2027).
- **Layout.** THERE IS NO PYTHON and THERE IS ONE WORKSPACE. `app/` is the
  application, one crate per concern; `context.toml`'s units name them and what
  each depends on; `cli` is the one binary, ORGANISED BY VERB
  (`cli/src/commands/<verb>.rs`). A new module goes into the crate whose concern
  it is, or into a new crate when none is. `web/` is the frontend, `android/`
  the portal, `scripts/` the operator's shell, `nix/` the deployment, `memory/`
  the project's memory (→ `nopython`).
- **THERE ARE TWO CHAINS**: `life` (the owner's todos) is FIRST, and `[upkeep]
  chain` names the system's own work. **The routing rule**: anything about the
  SYSTEM (a failing gate, a flaky test, a broken sync) goes to upkeep; anything
  about THE OWNER'S LIFE goes to `life`. Routes take the chain as a path segment
  (→ `twochains`).
- **The Prodrome is a dependency, not a directory**, taken BY REVISION, the same
  sha in `app/Cargo.toml` and `flake.nix`. Its `SPEC.md` is the database's
  contract and its `conformance/` is FROZEN. The tab's wasm module is this
  repository's own, `app/wasm` (→ `prodromedependency`). A unit depends on the
  smallest set of the library's crates it needs, the data crate `prodrome-data` first;
  `prodrome-core` is a facade, kept for its law kit.
- The shell carries NO INTERPRETER: decisions over JSON are verbs of the binary
  (→ `nointerpreter`). **`suzatary` is NOT on PATH in `.#triage`**: scripts and
  prompts run `nix develop .#triage -c scripts/app-bin.sh <verb>`, always the
  deployed program, and `scripts/app-build.sh` builds a dev loop (→
  `notonpath`).
- **A worktree is not a sandbox**: a fixture that talks to notmuch uses ABSOLUTE
  paths under the agent's scratch dir and its own `NOTMUCH_CONFIG`; a brief
  that can touch mail, secrets, units or roots forbids the live ones by name;
  the reviewer reads any `notmuch-config` an agent wrote before merging (→
  `worktreenotsandbox`).
- **The merge gate is `scripts/merge-gate.sh`**: a pull request merges only
  after the tree half is green on GitHub, and a deploy moves only after the live
  half is green on the box (→ `mergegate`). `--no-live` is the tree half,
  `--only-live` the live half that reads the owner's stores; `--list` names each
  step's half, what it reads beside the tree, and its reads (→ `gatehalves`). A
  step's pass is kept by what it reads. Every tracked path has a place in
  `app/tooling/src/steps/places.rs`, which says whose steps read it; a guard
  names a path that has none, and every step reads it until then (→
  `gatekeptpasses`, `gatebuildonce`, `codespacewarm`).
- **A change lands as a pull request to this repository**, opened as a draft,
  which runs only the quick lanes. The maintainer marks it ready once
  accepted, which runs the whole tree half (`.github/workflows/gate.yml`), and
  merges it when that is green and `scripts/pr-scan.sh <pr>` is clean. No merge
  waits on the box (AGENTS.md, "How a change lands").
- **Deploy is a commit to the user repository, by `scripts/deploy.sh`, and
  nothing else.** Before the lock moves it runs, at exactly the revision it pins, the new
  `verify` and plugin admission and then the live half against the served
  stores (its journeys after the restart); a refusal, a red live half or one with no verdict moves nothing. The nightly gate runs the live half on master
  and files a todo on red; its tree half, without the lanes that need a pull request, runs on GitHub
  on a schedule (`gate.yml`), where the run is the record. A rollback is a
  deploy of an earlier rev; committing or pushing in a dev checkout deploys
  nothing. Never hand-roll the deploy's wait for a `suzatary-roots` run's
  `Result=success` (→ `deploy`).
- **A store is read by the mark of its last hold**, so everything that writes
  one moves together. The deploy pauses the timers and the mail watcher while
  the units move, and ends non-zero naming any that did not start again. A live
  store is written only by a binary at the deployed pin of the store library.
  After a pull, merge or restore of the data tree, run
  `scripts/app-bin.sh --deployed prodrome record` with the deployment's
  instance, and `verify` names a store left behind. The lines' store DEPENDS
  on it, being its program's alone: where it is skipped, the lines' heads
  are recorded at the latest by the first data push after the box's next
  write, and a removal the box's watch missed stops the push until a person
  acts. A write by a binary of another pin is cured only by a restart of the
  server (→ `storemarks`).
- **Two roots dirs**: the units link into `~/.local/state/suzatary/roots`
  (`SUZATARY_ROOTS`); `app-bin.sh`, `web-dist.sh` and `root-serving.sh` without
  it link into `…/roots-dev`, so a dev build cannot repoint what the units run.
  The roots refresh when the lock moves, and `roots/app` moves last (→
  `rootsrefresh`).
- **A record is shown as a block** (`suzatary_record::decoration`): `raise_block`
  prints it as `#kind(fields)[body]`, and typst is READ with typst's own parser
  only to check that a write renders as what was built.
- `suzatary todos open` is the one list of every chain and followed store, a
  blocker never less urgent than what waits on it; `--chain life` is the
  owner's list the briefing reads.
- **The server is `app/`, in Rust** (`suzatary serve`, axum, default
  127.0.0.1:8787; the unit binds the tailnet via `scripts/serve-web.sh`).
  - Reads are GETs. The ONE chain write is `POST /api/{chain}/objects`, a
    replica handing over its objects; its rule compiles each record's markup in
    the closed world, since a tab holds no compiler. `app/cli/tests/writes.rs`
    pins that nothing else answers a POST.
  - A tab is a trusted actor exactly when the local Tailscale daemon names its
    peer as a login in `web.act_as` (the actor is that mapping's value, never a
    request field) AND the request carries the CSRF half whois cannot cover:
    `X-Suzatary-Act: 1` (it forces a CORS preflight; the server sends no CORS
    header), `Content-Type: application/json`, and not labelled cross-site by
    the browser.
  - `authoring::confirm_todo`, `build_todo` and `update_todo` are one function
    each. `suzatary todo add` and `update` and the tab's worker write through
    `authored::add` and `update`, one function over them, and a card of the
    agent or the secretary reaches the same builders when the owner taps it:
    callers differ only in the ACTOR and in the id they name. A `parent` makes
    the new todo a subtodo in ONE act.
  - It does everything semantic and authors NO HTML (plain text, JSON and
    Typst); every HTML string it sends is typst's, unaltered.
  - **The deployment is `instance.toml`**, read only by the binary and checked
    at startup; `suzatary doctor` prints what it read (→ `instancefile`).
  - **An address is not an identity**: every request asks tailscaled whose peer
    it is, loopback included; a proxy's header or a foreign `Host` is refused;
    every answer carries `serve::POLICY` (→ `addressnotidentity`).
  - **Mail** is read-only: notmuch as a subprocess, bodies as capped text, the
    agent's disposition a BADGE, never a filter (→ `mailreads`).
- **`web/` is the app's frontend**: one esbuild bundle, no framework, no npm;
  a page's logic is Rust over a view tree and the TypeScript paints (→
  `onelanguageeach`). The rules:
  - The browser never computes a fulfillment of its own: it runs the same
    core as `suzatary-wasm` (→ `onebrowserevaluator`).
  - **Escaping is the DOM** (`web/src/view/dom.ts`) with ONE exception:
    **typst's HTML is the one string the browser parses, through
    `web/src/rich.ts`**, refused by the tripwire if it holds an element, an
    attribute or a URL typst never writes; `scripts/web-static.sh` fails on any other
    `innerHTML`. Mail bodies are `textContent` (→ `typstfirst`).
  - **The phone is a replica**: an act is sealed in the tab; a REFUSED object
    stays local and NAMED, never retried (→ `phonereplica`).
  - **A reference has ONE text form** that prints and parses (`todo:life/x`;
    `todo:+<genesis>/x`, a todo by its store's genesis, the one a public store holds;
    `mail:<hash>`, `thread:<id>`, `briefing:<day>`,
    `proposal:<conversation>/<n>`; `suzatary_base::reference::Reference`),
    because a model writes text. A link between todos is derived from content,
    never a stored kind.
  - **Local-first, and staleness is DATED**: the service worker keeps the SHELL
    and nothing else (→ `shellworker`).
  - Wire types AND their decoders are generated from `app/api/src/wire.rs` and
    the `wire/` modules of the crates below it (`scripts/wire.sh`), and `api.ts`
    names each route once over `http.ts`.
  - **A todo's body and detail are edited as Typst**; the box is still the one
    that refuses (→ `typsteditor`).
  - **Browser tests are the UI's evidence; screenshots are for the eye**
    (`scripts/web-e2e.sh`, headless chromium over CDP, against real `suzatary
    serve` fixtures). The fixture's whois lives behind a cargo feature
    `.#suzatary` does not enable: a feature the deployed build does not compile
    is stronger than a flag.
- **THE INSTANCE FILE HAS TWO ROOTS, NOT ONE**, `CodeRoot` and `DataRoot`; the
  data lives in the PRIVATE data repository, and `instance.toml` here is an
  ignored link to it. Never hand-type the data tree's path: reach for
  `$SUZATARY_REPO`/`$SUZATARY_INSTANCE` or the module's options (→ `tworoots`).
- **The Android app is a PORTAL**: a WebView onto the box, https only, no
  credential, no fold or HTML in Java; native only for OS integration. Every
  APK update MUST use the same signing key (→ `androidportal`).
- **Prodrome** (`events/`): the todo system's own VCS, a content-addressed
  Merkle DAG of events, fold = function of the event SET; shipped kinds' fields
  are frozen and evolution adds kinds; NO tree object (→ `prodromechain`).
- Traps: never patchelf the Drive CLI (Bun payload); nixos consumes this repo
  as a LOCKED path input — `nix flake lock --update-input suzatary` before
  rebuild; mail is a rebuildable cache, never committed.
- x86_64 derivations build on a Codespace remote builder, made from an empty
  PERSONAL repository, never an org's; after a lock change
  re-root the dependency builds, and never `--no-link` a build whose artifacts
  should survive the next collection (→ `remotebuilder`).
- Briefings live in the assistant chat, never systemd/email.
- **Operating checks**:
  - `cargo check` a merge of parallel work before pushing it; a clean rebase
    can still not compile (→ `checkmerges`).
  - `git merge -q` hides a refused merge: check `git log -1` before deleting a
    branch (→ `quietmerge`).
  - Check `df` before believing a build failure (→ `checkdisk`).
  - Ask what a test is about before deleting it with its scaffolding (→
    `askwhattest`).
  - Grep for importers before believing a module has one consumer (→
    `grepimporters`).
  - Before blaming the app for a held port, run `tailscale serve status` (→
    `tailscaleserve`).
  - Set `set -o pipefail` inside `bash -c`; it does not cross it (→
    `pipefail`).
  - Restart a guard only in the same `&&` chain as what it guards (→
    `restartguard`).
  - A guard refusing its author is the guard working: teach it, never bypass
    it (→ `guardrefusesauthor`).
  - A pipeline's status is its LAST command's (→ `pipelinestatus`).
  - `nixos-rebuild switch` re-activates `timers.target` and unpauses timers (→
    `timersreactivate`).
  - Before any claim about a unit's cadence, check what runs: `systemctl
    --user show -p FragmentPath <unit>` (→ `repoisnotbox`).
- **A commit message is a claim about a diff**: `scripts/hooks/commit-msg`
  requires a tracked file the message names to be in the staged diff or
  declared in a `Mentions:` trailer. Per clone: `git config core.hooksPath
  scripts/hooks` (→ `commitclaim`, `hookspath`).

## Versioning, changelog, roadmap

- **THE VERSION IS A READING OF THE ROADMAP**: a release is a todo of the public
  roadmap store whose spec composes its items, declared in the `releases.toml`
  beside that store; `scripts/train.sh release` cuts it from master and one
  roadmap commit (`Tasks:`), and completes there the `Completes:` todos of the
  pull requests merged since the last release. Never set the version by hand;
  how a PR names what it completes is AGENTS.md's "Releases and `Completes:`" (→
  `versionreading`). The version is no compiled input: the binary reads
  `app/release.toml` at run time (→ `versionnotcompiled`). The contracts keep
  their own snapshots (`app/secretary/tests/mcp-surface.json`, the stored
  vocabularies in `app/*/tests/*.golden`), so widening one fails a test instead
  of drifting.
- `CHANGELOG.md` — what changed, per release, written only by a release. A
  pull request's entry is its own fragment, `changelog.d/<branch>.md`, which
  the release cut folds and deletes; the merge gate's `changelog` step refuses
  an `app/` or `web/` change that adds no fragment, and any edit to
  `CHANGELOG.md` outside a release.
- **A release is a `v<version>` tag**, made by `scripts/train.sh release` alone.
  It builds no APK: the operator starts the public app's build
  (`.github/workflows/android.yml`) when the app changed (→ `publicapp`), and a
  person's own user repository builds and signs theirs
  (`templates/user/.github/workflows/apk.yml`; → `ciworkflows`).
