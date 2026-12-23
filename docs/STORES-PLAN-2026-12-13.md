# Stores: one objective per store, and objectives composed across stores

This document is the plan only. It changes no code, test or store.

Today one public store, the roadmap, holds the work of three projects under five objectives that
describe the application. The Prodrome library and the Prosopon framework have no objective of
their own, so their work has a price only through what it does for the application. This plan
gives each project its own store and objective, and lets an objective take components from
several stores.

**Decided by the owner, and not open here.** Each repository has one composed objective, which its
own plan maximises, and a collaborator on that store maximises that objective alone. An objective
is a function that can take components from several stores, and it need not be the root of any
store: a person's total objective can be made of components of several stores and differ from
each store's own. The laws:

- **L1.** The readings of a store never depend on who refers to it.
- **L2.** A public store never refers to a private one. A private total refers only outward.
- **L3.** Doing writes. Referring does not.
- **L4.** Composing is associative: a total over totals is a total.
- **L5.** The moves of an action name situations of its own store only. An action reaches
  another objective only through references.

The pricing model is `docs/SITUATIONS-PLAN-2026-12-12.md`: situations are the leaves, todos are
actions with moves, and a price is the ratio of the plan's value to the expected value of doing
the action. Every reference to the Prodrome below is to the pinned revision `3b56813`.

## 1. What it means

**Stores and nodes.** A store `S` is a set of objects. Its genesis `g(S)` names it, wherever a
copy of it lives (`storegenesis`). A **universe** `U` is a finite set of stores, two copies of one
genesis joined into one member (SPEC §7.2, law 114). A **node** is a pair `(g, k)`: a genesis and
a key of that store. A key is unique within one store, never across stores.

**Situations and components.** For each node `n = (g, k)`:

- If `k` is a situation of `g`, its course `L_n : Instant → Level ∪ {∅}` is a function of the
  fold of `g` alone (the situations plan, section 2).
- If `k` is a component, its term `c_n` is a mean over references. An unqualified `Ref(k')` names
  `(g, k')`. A qualified `RefIn(h, k')` names `(h, k')`.

**The reading of a node** in `U` at the instant `t`:

```
⟦n⟧_U(t) = L_n(t)                                   n is a situation of a member of U
         = Mean_p( ⟦m⟧_U(t) with its edge's offset : m a member of c_n )
                                                    n is a component of a member of U
         = ∅                                        g(n) is not a member of U, or holds no k
```

`∅` is the identity of a mean: a mean passes over a member that reads `∅`, so a member that reads
`∅` is the same as no member (SPEC §7). An absent store therefore reads as if the references to it
were not written. A loop across stores reads `∅`, as a loop within one store does (SPEC §7.2).

**An objective** `O` is any node that is a component, of any store of `U`. It is not always a
store's root. The root of a store, `root(S)`, is the one component of `S` that no component of
`S` names.

**Actions.** `actions(S)` are the open todos of `S` that are not situations or components. The
moves of `a ∈ actions(S)` map keys of `S` to moves (situations plan, section 3), so each move
names the node `(g(S), k)`. `actions(U)` is the union over the members.

**The price of an action under an objective.** With `value_U(O, P)` the value of the plan `P`
read through `O` (situations plan, section 1, with each situation's level read as `⟦n⟧_U`), and
`E_{U,O}(a)` the expected value of doing `a` now:

```
price_U(a, O) = value_U(O, ∅) / E_{U,O}(a)
```

The default objective of an action is the root of its own store: `price(a) = price_U(a,
root(store(a)))`. The same action has one price under each objective.

**The laws on the denotation.** Each law is checked by one generated law test (section 9).

1. **One store is an instance (the conservative law).** For a universe `{S}` and `O = root(S)`,
   every reading and price is the one that `groups::Plan::read` gives today, bit for bit.
2. **L1, a referrer changes nothing.** Let `U' = U ∪ {R}`, where nothing in `U` refers to `R`.
   Then for each node `n` of a member of `U`, `⟦n⟧_{U'} = ⟦n⟧_U`. Also `root(S)` is the same for
   each member `S`, and `price_{U'}(a, O) = price_U(a, O)` for each action `a` of `U` and each
   objective `O` of `U`. The reason: the walk from `n` reads only nodes that `n` refers to,
   directly or through other nodes, and a store's root is decided by the edges inside that store.
3. **L3, referring writes nothing.** A reading is a function of `U` and `t`. The reading takes no
   handle that can append, and a followed store has no append (`app/cli/src/instance/followed.rs`).
   This law is held by the types, not by a test. Doing an action writes only in its own store:
   its lifecycle event, and the levels of the situations it moves (situations plan, section 3,
   "Done"), which L5 places in the same store.
4. **L4, inlining.** Write `O'` as `O` with one qualified member `RefIn(h, k)` replaced by the
   term of `(h, k)`, its own unqualified references qualified by `h`. Then `value_U(O', P) =
   value_U(O, P)` for each plan, and `price_U(a, O') = price_U(a, O)` for each action. The reason:
   `link` is bind for the free monad over terms (SPEC §7.2), and bind is associative. So a total
   that refers to another total equals the total of their parts.
5. **The absent store is the identity.** If `h` is not a member of `U`, `O` reads as `O` with
   each member that names `h` removed. The reading names `h` in its lacks (SPEC §7.2, `lacks`).
6. **L5, an action outside the objective does not change it.** If `O` reaches no situation that
   `a` moves, `price_U(a, O) = 1`. This is law 5 of the situations plan, applied across stores.
   The list shows "outside this objective" in place of a number.

## 2. (a) The price relative to an objective

**The CLI.** `suzatary todos open --objective <ref>`, where `<ref>` is `todo:<chain>/<id>` or
`todo:+<genesis>/<id>`. The edge parses the text once, into a node: a chain's name is this
deployment's name for one held genesis, and a genesis prefix must name exactly one held store
(`GenesisPrefix::among`). With no `--objective`, each row is priced under the root of its own
store, as today.

With `--objective O`, the list holds the actions of every store that the instance reads (its
chains and its followed stores) in one order, by `price_U(a, O)`. Each row also shows its price
under its own store's root, because the two prices answer different questions:
`41.20%  prodrome  foldindex  …  (own root 63.05%)`. A row whose store `O` does not reach reads
"outside this objective" and stands last, as rows that move no situation stand last today.
`--json` gives each row both prices.

**A person's total objective** is a component in a private store of that person. Its members are
references to components or situations of other stores, such as a project's root or one of its
components, each with that person's offset, under that person's rule (the mean's exponent).
Other components can stand beside them.

*Decided here: the total has a store of its own, a private chain that holds components and no
actions.* Reason: if the total were in the owner's `life` store and named that store's root, it
would become that store's root (`Groups::root`), and the briefing's list would change. A total
store that holds only references also states L2's second half ("a private total refers only
outward") as a fact about its contents. On this deployment, the total is one more `[[chains]]`
entry and is data only, so it needs no code.

## 3. (b) References across stores

**What a reference is.** A reference to an entity of another store is the store's identity and
the entity's key, `(genesis, key)`. In a term it is the kernel's `RefIn(store, entity)` (SPEC
§7.2), which exists. In text it is `todo:+<genesis>/<key>` (`suzatary_base::reference::GlobalTodo`),
which also exists.

**What is stored.** A stored `RefIn` always names its store by its whole genesis, 64 lowercase
hex. A door that takes `todo:<chain>/<id>` writes the genesis that the chain holds. *Decided here:
the application never stores a name that a host declares for a genesis.* Reason: such a name has
meaning only on this deployment (`storegenesis`), and a whole genesis has the same meaning on
every deployment and in a public store.

**How it reads.** `⟦RefIn(h, k)⟧` at `t` is the reading of `(h, k)` in the member `h` of `U`, from
that member's own fold at the same `t`, compiled against that member's environment (SPEC §7.2,
law 13). For a followed store, the member is the copy as of the last fetch that confirmed it
(`followed::Copied`). Objects that the upstream gained after that fetch are missing from every
reading, and the list dates the copy as it does today.

**An absent store** (never fetched, or `Tree::Unsettled`) reads `∅`, the identity of the mean
(law 5 of section 1). The list's header names each lacked store with the first instant at which
the objective reads it: "reads without `+3f2a9c…` (not held): its members count as absent".
Nothing is silent.

## 4. (c) Sharing

**What exists.** `[[follows]]` declares another repository's store by its git remote, branch and
directory. The box keeps a copy in the cache tier, reads it under its own `untrusted` names, and
never writes to it. The public stores of this deployment (charter `public = true`) are pushed by
`train data-push` through `scripts/roadmap-push.sh`, behind door 2, and the static pages are drawn
from the pushed commit. `instance public` lists the clones to push. Reading needs no write access:
a follower clones over https.

**The stages of sharing:**

1. **A public store, followed by a second person.** This needs nothing new. The person declares the
   store in `[[follows]]`, writes a total in their own private store that names its root by
   genesis, and runs `todos open --objective`. Sections 2 and 3 give the rest.
2. **A public store of a project that lives on a branch of that project's repository.**
   `roadmap-push.sh` joins `origin/master` and carries the store at the clone's root. It must
   join the clone's upstream branch and carry the store's directory within the branch, because
   the Prodrome keeps its store on `roadmap-data` under `roadmap/` (section 6). Stage E1.
3. **A private store shared with one person.** Today a private chain lives in the private data
   repository with every other private store, so one store cannot be shared alone. Three pieces
   are missing, in this order:
   - **The audience.** `Kept::Followed` reads as `Audience::Anyone`. A shared private store is
     read by its owner and one other person, so it is `Kept::Shared`, with the audience of a
     private store. A follower declares it with `audience = "shared"` in `[[follows]]`. Door 1
     then treats it as private on both deployments (section 5). Stage C1.
   - **The trust.** A private store is signed under its deployment's root key (`signatures`). A
     follower reads it under its own `untrusted` names, so it would believe an unsigned write in
     the copy. `[[follows]] trust = "<root public key>"` makes the follower fold only the writes
     that the sharer's roster admits. Stage C2.
   - **The place.** A shared chain is pushed to a private repository of its own, which the other
     person may read. The data push carries each chain that declares a `remote`, behind door 2
     only where the charter is public. Stage C3.

   Revocation is the removal of the person's read access. What the person already fetched stays
   with them. That is a stated limit.

## 5. (d) Privacy: L2 as a check

L2 is checked where a write enters a public store, and nowhere else: **door 1**
(`app/cli/src/commands/door.rs`, `Door::names_no_chain`). Door 1 already refuses, in the text of
a write, a `todo:<chain>/<id>` (a deployment's name) and a `todo:+<genesis>/<id>` whose genesis
begins a private chain. The check extends to the qualified references of the write's terms: each
`RefIn(h, k)` is read as the reference `todo:+h/k` and judged by the same rule. A `RefIn` whose
store is not a whole genesis is refused, with the genesis to write in its place. One rule then
covers text and terms.

- **Private** means `Kept::Private` or `Kept::Shared` (section 4). A genesis that no store of
  this deployment holds is admitted: this deployment cannot know it, and the reference reads `∅`
  until a store that holds it is read (law 5).
- **The second place** is door 2 (`scripts/public-scan.sh`), which reads each pushed object as
  door 1 reads it (`suzatary prodrome texts`), so it inherits the rule with no change.
- **L1 needs no check**: it is a property of the reading (law 2 of section 1).
- **The kernel holds no audience.** Who may read a store is this deployment's policy, so the
  check stays in this repository (`sealedwordsstay`, `upstreamplacement`).

## 6. (e) The two new stores

**Where they are.** The Prodrome already keeps a public store, on the `roadmap-data` branch of its
own repository, under `roadmap/` (its `docs/roadmap.md`). Its issues become items, and its merged
pull requests complete them. Prosopon's `docs/viewer-plan.md` counts 284 objects in it and no
root group, so no objective prices its items. *Decided here: keep that store and its genesis, and
give it the tree below.* Reason: a new genesis would split one history and orphan the issue
workflows. Prosopon gets a new store in the same place: the `roadmap-data` branch of its
repository, under `roadmap/`. Reason: one layout for both, so one push path serves both. On this
deployment, each store is a chain with a public charter, pushed hourly like the roadmap (stage 2
of section 4). Its writers are the owner, the main session (`publictaskwords`) and the measuring job, and the
Prodrome's `github-mirror` and `pricing-bot` remain the actors of its own workflows. The texts
name "the library" and "the framework", and never the application.

**How a measured level is written.** A measured situation has a reading `r` and two anchors: `r₁`,
the reading at the level 0.1, and `r₉`, the reading at 0.9. Its level is the calibration

```
level(r) = clamp₀¹(0.1 + 0.8 · (r − r₁) / (r₉ − r₁))        r₁ ≠ r₉
```

which also holds when a lower reading is better. The situation's reason carries its anchors on one
line in the form that the store already writes, `anchors <r₁> = 0.1, <r₉> = 0.9`, so the level and
the rule that gave it are one fact in the store. *Decided here: the plan adopts the store's form.*
Reason: the roadmap's reasons already hold it, so the parser reads one form and no store is
rewritten. Two writers set a measured level:

- **The measuring job** (stage M), for each situation that its declaration names. This is the
  first need of a job that writes levels, so this plan builds one (section 10).
- **The main session**, with `situation set`, for a reading that no source of the job gives (the
  library's and the framework's code readings below). Its reason states the reading, the command
  and the revision, and keeps the anchors line.

A situation whose reading is not yet measured is written at 0.5, a judged level, with the reason
"not yet measured" and its anchors line.

**The measuring job.** One job, the same for every store:

- **What it is.** A box unit, `suzatary-measure`, run once a day by a timer at low priority
  (`Nice=19`, `IOSchedulingClass=idle`), one run of `suzatary measure`. It writes levels as its own
  actor, `measure`, which stands on the roster of each store it is declared for.
- **Its declaration** is in the instance file, read and checked at startup like every other
  entry:

  ```toml
  [[measures]]
  store = "prodrome"            # a chain of this instance
  situation = "prsperday"       # a key of that store
  source = "github.merged_per_day"
  repository = "fulfilium/prodrome"
  window_days = 14
  ```

  `source` is a closed enum, one constructor per reading, each with the fields it reads and no
  other: `github.merged_per_day`, `github.first_commit_to_merge`, `deploy.merge_to_live` (with
  `deploy_log`), `github.no_send_back` (with `marker`, the text that ends a reviewer's comment),
  `github.gates_within_20m`, `github.green_nights` and `github.reds_from_change` (each with
  `workflow`, the file name of the gate's workflow), and `store.moves_come_true`. GitHub is read
  through its public REST API with no token, which allows 60 requests an hour, so one run asks
  for each listing of a repository once and every measure of that repository reads that answer.
- **What it may set.** Only the situations its declaration names, each in the store named beside
  it. At each run it refuses, by name, a key that is not a situation of that store, and files the
  refusal on the upkeep chain (`failuresaretodos`). An action's moves are never its business, so
  L5 is untouched: the job writes levels, and a level is a register of its own store.
- **What it writes.** One level per declared situation per run, through `authored`, as a level set
  writes it today: `Flat(level(r))` with the reason `measured: <reading> over <n> days from
  <source>; anchors <r₁> = 0.1, <r₉> = 0.9`. It reads the anchors from the reason in force, and
  refuses a situation whose reason holds no anchors line, filed as above. A reading that a source
  cannot give (a log absent, a refused API call) writes nothing for that situation and is filed:
  a missing reading is never written as a number.
- **A public store.** Its writes enter through door 1 like any other write. Door 1 takes `measure`
  as a writer of a public store, and its reasons hold numbers, a source name and the anchors,
  never a line of a private log, so the leak guard reads only counts. This widens
  `publictaskwords` by one writer, whose words are a fixed form (section 10).
- **The page** marks a level whose writer is `measure` as "measured", beside its reading and its
  time, where a level a person set shows its actor.

**The project's own contribution component.** Each project store (the application's roadmap, the
library's and the framework's) has one more member of its root: `contribution`, "the work itself
goes well", "all of" (`--mean -4`), at the offset 0.3 in the root. Reason for the offset: the
process is a means to the other objectives, so it cannot pull the root as far as they can. It has
two sub-components of measured situations, each read for that project's repository over a
rolling 14 days. The keys are the roadmap's and are the same in the library's and the framework's
trees; only the application has `mergetolive`. Each store writes its own anchors in each reason.

| sub-component | situation | reading over 14 days | higher is | source |
|---|---|---|---|---|
| `speed` | `prsperday` | merged pull requests a day | better | GitHub |
| | `launchtomerge` | median hours from a pull request's first commit to its merge | worse | GitHub |
| | `mergetolive` | median hours from merge to live (application only) | worse | GitHub, deploy log |
| | `gatequick` | share of the green pull request gates that ended within 20 minutes (application only) | better | GitHub workflow runs |
| | `nightlygreen` | number of days with a green nightly gate (application only) | better | GitHub workflow runs |
| | `noidlewithwork` | share of checks at which 3 or more sessions worked while a ready row existed | better | reviewer's log, the store |
| | `noneedlesswait` | hours a row waited on another row or on a person when the wait was not needed: after its blocker closed, or with green checks and no review | worse | the store, reviewer's log, GitHub |
| `quality` | `nosendback` | share of pull requests merged without a send-back | better | GitHub comments and commits |
| | `nolaterfix` | share of pull requests that needed no fix or revert within 7 days | better | GitHub |
| | `redsfromchange` | share of red gate runs that stayed red until a new push, so the change caused them and not a flake; a green run with a second attempt counts as a red that a rerun cured | better | GitHub workflow runs |
| | `fewpostdeploy` | defects found only after deploy (application) or release (library, framework) per live release: a red live gate, a go-back, a report from a user | worse | deploy log, reviewer's log, GitHub issues |
| | `closedwithproof` | share of rows closed with their stated proof | better | the store, GitHub |

**The roadmap's readings**, as the store holds them on 2026-12-13:

| situation | reading | r₁ (0.1) | r₉ (0.9) | level |
|---|---|---|---|---|
| `prsperday` | 24.6 a day (318 merged from 12-01 to 12-13) | 5 | 30 | 0.73 |
| `launchtomerge` | median 1.4 h from first commit to merge over the last 40; a proxy, because the time before the first commit is not counted | 24 h | 2 h | 0.92 |
| `mergetolive` | median 1.4 h over 295 merges | 24 h | 1 h | 0.89 |
| `noidlewithwork` | 7 of 10 checks had fewer than 3 sessions | the store's | the store's | 0.37 |
| `noneedlesswait` | judged | | | 0.4 |
| `nosendback` | 189 of 318 | 0.3 | 0.9 | 0.49 |
| `nolaterfix` | not yet measured | | | 0.5 |
| `redsfromchange` | 113 of 160 reds | 0.5 | 1.0 | 0.44 |
| `fewpostdeploy` | 16 red live gates per 90 live releases | 0.3 | 0 | 0.5 |
| `closedwithproof` | not yet measured | | | 0.5 |

The library's and the framework's trees below add this component with the same keys, every
reading "not yet measured" at 0.5 until stage M or the main session reads it.

**The Prodrome's tree.** The root is `library`, "all of" (p = −4), over the components below and
`contribution`. Each component is "all of" its situations. The readings are at `3b56813`.

| component | situation | reading | r₁ (0.1) | r₉ (0.9) | level now |
|---|---|---|---|---|---|
| `sound`: the laws hold | `lawsgreen`: every law test passes on main | share of the tests in `core/tests/all` that pass on main's CI | 0.95 | 1.0 | read at E1 |
| | `lawsnamed`: every law of SPEC §9 names its test | 159 of 170 laws name a `*.rs::` test: 0.935 | 0.5 | 1.0 | 0.80 |
| `agrees`: the specification and the code agree | `vectors`: the core passes every conformance vector | share of the 24 vector files that pass | 0.9 | 1.0 | read at E1 |
| `small`: the kernel is small | `kernellines`: lines of `data`, `term` and `fpl` | 19,268 | 40,000 | 15,000 | 0.76 |
| | `kernelreading`: tokens to use the kernel (README and public interface) | not yet measured | 60,000 | 25,000 | 0.5 |
| `fast`: fold and sync are fast | `foldspeed`: fold of a generated 6,001-object todo store, ms | 8.8 (`docs/design-inflationary-reading.md`) | 100 | 10 | 0.91 |
| | `syncspeed`: sync to the fixpoint of two replicas of 6,000 objects, 100 apart each, ms | not yet measured | 2,000 | 100 | 0.5 |
| `adoptable`: a stranger can build on it | `readmebuilds`: the README's example compiles in CI | 0 or 1, not yet measured | 0 | 1 | 0.5 |
| | `released`: days since the last version on crates.io | read at E1 | 365 | 30 | read at E1 |
| `stable`: the stored format is stable | `formatbreaks`: conformance vectors changed, not added, since the last release | read at E1 | 1 | 0 | read at E1 |

**Prosopon's tree.** The root is `framework`, "all of" (p = −4), over the components below and
`contribution`. The readings are at `1e636dd`.

| component | situation | reading | r₁ (0.1) | r₉ (0.9) | level now |
|---|---|---|---|---|---|
| `quick`: a page draws within a frame on a phone | `frametime`: p95 frame time of the viewer's list at 390 CSS px, Chromium with a 4× CPU throttle, ms | not yet measured | 33 | 8 | 0.5 |
| `covers`: the parts cover what a page needs | `handmade`: parts that its users build by hand from view-tree elements where a component would serve | not yet measured | 20 | 0 | 0.5 |
| `lawful`: each machine has its laws | `machinelaws`: share of the 10 machines of `crates/components` that hold state (action sheet, checkbox, choice, disclosure, field, folds, gesture, settle, sheet, toggle) with a named law test | counted at E1 | 0.3 | 1.0 | counted at E1 |
| `runs`: the examples run | `examples`: of the viewer, the slides and the looper, how many pass their test on main | read at E1 | 1 | 3 | read at E1 |
| `light`: the shipped module is small | `modulesize`: brotli KB of the viewer's WebAssembly module | not yet measured | 800 | 200 | 0.5 |
| `startable`: a stranger can start a page from the README | `quickstart`: the README's first command serves a page on a clean runner | 0 or 1, not yet measured | 0 | 1 | 0.5 |

## 7. (f) The move

A row of the public roadmap moves when its work lands in the Prodrome's or in Prosopon's
repository. For each such row, in one act by the main session:

1. Add the row to the new store, with neutral words and its moves on that store's situations.
2. Cancel the old row with the note `moved to todo:+<genesis>/<id>`. A cancelled row reads as moot
   and the note reports it, as CLAUDE.md requires of every cancelled upstream.

The roadmap's objective keeps a price for the library's and the framework's work that the
application needs, through references and not rows: its `performance` component gains
`RefIn(prodrome, fast)` and `RefIn(prosopon, quick)`, and its `safety` component gains
`RefIn(prodrome, sound)` and `RefIn(prodrome, stable)`, each with the offset 0.5. Reason: the
application depends on these parts, and an offset of 0.5 keeps them below the application's own
situations. A pull request in this repository names in `Completes:` only ids of the roadmap and of
the upkeep chain, as today. A moved row is completed by its own repository's workflow.

**The rows by id.** The rule: a row moves when its work changes only the library's or the
framework's repository. A row that also changes this repository stays, and the part in the other
repository becomes a new row there. The maintainer gave the open rows that might qualify, and
each was checked against the files that the library's and the framework's own documents name, at
the pins `3b56813` and `1e636dd`:

| row | where its work lies | outcome |
|---|---|---|
| `localstores`: a part of a computation owns a small store of its own | the library's store and replica code | **moves** to the library's store |
| `flooper`: an audio looper on the framework and the in-memory store | the framework's `crates/flooper`, which exists at `1e636dd` | **moves** to the framework's store, and is completed there if its README's acceptance holds |
| `componentlibrary`: the interface parts as one designed library, no copy left in the application | the framework's `crates/components`, and the removal of the application's copies in `app/pages` | **splits**: stays on the roadmap for the removal, and the designed library is a new row of the framework's store |
| `tilesarrangements`: a node of the tiles tries an ordered list of arrangements | the framework's `crates/tiles` (`arrange.rs`); the application's `app/pages/src/desk.rs` takes it by the ordinary pin move | **moves** to the framework's store |
| `frontiertips`: a replica proves what it holds by its tips; the conversations' skeleton served one at a time | the library's part landed (its `docs/design-frontier-tips.md`, SPEC laws 155 and 156); the skeleton is the application's (`app/server/src/serve/chain.rs`, `stores.rs`) | **stays**, as the skeleton alone; no new row, because the library's part is done |
| `peerchat`: a minimal peer-to-peer chat, the reference second application | a repository of its own, not yet made | **moves** to the library's store, where it moves `adoptable`; when its repository exists, its own store follows the layout of section 6 |
| `planfromlib`: core pins the library and deletes its own group code | this repository | **stays** |

`frameworksplit` is closed, so it does not move.

## 8. (g) The listing of every store

The one list (`suzatary_plan::listed`) already reads every store that the instance holds, and its
stated limit is that it sorts prices from different stores on one axis
(`docs/OBJECTIVES-PLAN-2026-12-09.md`, "Limits"). Under a total objective that limit goes: every
price in `todos open --objective todo:total/plan` is a price under one function. The listing of
all stores is that list, and needs no code beyond stage S2. Prosopon's viewer, which already joins
several stores in one address (`#/?a&b`), gains `objective=+<genesis>/<id>` in its address and
prices through the stage P reading (stage V).

## 9. (h) The stages

Each stage is one pull request and a series of commits, one logical change per commit. A law test
is one generated law (AGENTS.md section 8), never one test per case.

**P (Prodrome): the plan over a set of stores, under any objective.** The kernel has the qualified
reference (`RefIn`, SPEC §7.2), the reading of one store's rows through others
(`view::entries_with`, law 114), and situation keys that carry a store (`plan::Key`). It lacks
three things:

- A group edge to another store. `Group::of_term` refuses a qualified member (`todo/src/group.rs`),
  so an `Edge`'s member becomes a node.
- A plan read over a set. `groups::Plan::read` reads one store's entries, with keys `(None, k)`.
- An objective as an argument. Today the price is always under the store's root.

`Plan::read_with(set, objective, now, moves, against)` takes the stores of `view::stores_with`,
normalises each key to `(genesis, key)`, gathers the actions of every member with each member's
`Moves`, and prices under the node `objective`. **Nothing keeps the old path.** In the same stage
`Plan::read` is deleted, and each caller (the library's own command line and its tests) calls
`read_with` with one store and its root. `plan::Key`'s store, an `Option` whose `None` meant both
"this store" and "the legacy chain", becomes a sum, `Store::Genesis(Hash) | Store::Legacy`, and
every key names its store. Files: `todo/src/group.rs`, `reading/src/groups.rs`, `reading/src/groups/set.rs`,
`reading/src/groups/moves.rs`, `fpl/src/plan.rs`, `core/tests/all/plan_groups.rs`, `SPEC.md`
(§7.6, §9), `CHANGELOG.md`. Proof: one generated law each for laws 1, 2, 4, 5 and 6 of section 1,
over generated sets of two or three stores that refer to each other. Law 3 is held by the types.
These are laws over values, not over runs of acts, so they run at the default count.

**S1 (core): the pin.** Every `rev` in `app/Cargo.toml`, `app/Cargo.lock` and `flake.nix` moves to
P. `suzatary_plan::priced::prices` calls `Plan::read_with` over the one store and its root, the
only reading that P leaves, so no caller of the deleted `Plan::read` remains. Proof:
`suzatary verify --pins`, the existing `app/plan` tests unchanged, and the gate's tree half. No
price moves.

**S2 (core): `todos open --objective`.** The edge parses the reference into a node (section 2).
`priced` takes the set of every held store and the objective, and `listed` gives each row both
prices. The one-store `prices` of S1 is replaced by this one, called with the set; the default
list is the call with each row's own root, not a second function. Files:
`app/plan/src/{priced,listed}.rs`, `app/cli/src/commands/todos.rs`,
`app/cli/tests/todos.rs`. Proof: one law in `app/plan/tests`: under the root of a store, each row
of that store reads the price that the default list gives it, and each row of a store that the
objective does not reach reads "outside this objective". A CLI test lists two stores under a total.

**S3 (core): qualified references, written and checked.** `todo update --members` takes
`todo:<chain>/<id>` and `todo:+<genesis>/<id>`, and stores `RefIn(<whole genesis>, <id>)`. Door 1
judges each qualified reference of a term as it judges a mention (section 5). Files:
`app/todo/src/members.rs`, `app/cli/src/commands/door.rs`, `app/cli/tests/door.rs`. Proof: one
law, because this is a privacy boundary (AGENTS.md section 8): over generated stores of each
`Kept` and generated writes, door 1 refuses a write to a public store exactly when a qualified
reference or a mention names a private store's genesis, or names a store by a chain's name.

**E1 (core, then data): the two stores.** First the code: `roadmap-push.sh` joins the clone's
upstream branch and carries the store's directory within it, and `instance public` prints each
public chain's clone and directory. The join of `origin/master` and the store at the clone's root
are removed, not kept beside: the roadmap is the case of the branch `master` and the directory
`.`, and the one reader of `instance public` (`data_push.rs`) changes in the same commit as its
output. Files: `scripts/roadmap-push.sh`,
`app/cli/src/commands/instance.rs`, `app/tooling/src/data_push.rs`, their guards
(`app/script-guards`). Proof: the push guard with a store on a branch other than `master`, under
a directory. Then the data, in the two projects' repositories, by the main session: mount the
Prodrome's store as a chain, begin Prosopon's, and write the trees and readings of section 6.

**F (data): the move.** After S3 and E1. The acts of section 7, on the roadmap and the two
stores, run first on a scratch copy of the data tree. The maintainer reads `todos open --chain
roadmap` before and after.

**V (Prosopon): the viewer under an objective.** After P. The viewer's address takes
`objective=`, and the list prices through `Plan::read_with`. Files: `crates/prosopon-viewer`,
`crates/prosopon-store` (the address), `web/src/viewer`, `web/e2e`. Proof: the viewer's scene
test with two stores and a total.

**M (core): the measuring job.** Section 6 gives its declaration, its sources, what it may set
and what it writes. The pieces: `[[measures]]` in the instance file, checked at startup (a store
that is a chain, a known source, `window_days` ≥ 1); `Anchors` and `calibrate` as one pure
function, with the parse and print of the anchors line; one reader per `source` constructor,
each a pure function from the inputs it was handed to a reading; the verb `suzatary measure`,
which writes the levels through `authored` as the actor `measure`; the unit and its timer in
`nix/`; `measure` on each declared store's roster and among door 1's writers of a public store;
and the page's "measured" mark on a level whose writer is `measure`. Files:
`app/cli/src/instance.rs` (the declaration), `app/plan/src/measured.rs` (new: `Anchors`,
`calibrate`, the readings), `app/cli/src/commands/measure.rs` (new), `app/cli/src/commands/door.rs`,
`nix/` (the unit), `app/pages/src/todos.rs` (the mark). Proof: one generated law, over generated
readings and anchors with `r₁ ≠ r₉`: the level that a run writes equals `calibrate(r, anchors)`
for the anchors parsed from the situation's reason, and the reason it writes parses back to the
same anchors, so the next run reads the same rule. The sources are pinned by one CLI test over
recorded API answers and a fixture deploy log, and the walk that finds a pull request's commits
by a generated law. Nothing is replaced: a level set by hand stays, and
the job is a second writer of the same register.

**C1, C2, C3 (core): a private store shared with one person.** C1 adds `Kept::Shared` and
`audience = "shared"` (`app/plan/src/wait.rs`, `app/cli/src/instance/followed.rs`, door 1), with
the S3 law extended to the new constructor. C2 adds `trust` to `[[follows]]`, read through the
deployment's `Trust::admits`, and its proof is one law: a followed store with a trust root folds
exactly the writes that the root's roster signed. C3 adds the push of a chain with a `remote` to
its own repository (`app/tooling/src/data_push.rs`).

**The order.** P, then S1. After S1, S2 and S3 can run in parallel. E1's code half can run in
parallel with P, because it touches only the push. M runs in parallel with P: it writes levels,
which the current reading already reads. M and S3 both edit door 1, so the second of them to land
merges the first. F waits for S3 and E1, and the contribution situations of the new stores need M
only for their daily readings, not to exist. V waits for P. C1 follows S3, because both edit door
1, and can run in parallel with S2. C2 and C3 follow C1 and can run in parallel with each other.

**Where the generic pieces live.** `Plan::read_with` names no concept of this repository, so it
is the Prodrome's (`reading/src/groups.rs`). `calibrate` and `Anchors` name none either. They stay
in `app/plan/src/measured.rs` for M, free of this repository's types, so that M does not wait for a
Prodrome release, and they move to the library's `fpl::plan`, beside `Level`, with the next
Prodrome pull request that needs them. `Kept`, the audience, door 1, the CLI, the measuring job's
sources and the push are this repository's: they hold this deployment's policy.

## 10. What this changes in the decisions

- `storegenesis` said that a dependency between stores is a sentence "until a reference named by
  genesis exists". Section 3 makes that reference: a `RefIn` by the whole genesis.
- `publictaskwords` said the same of a dependency between tasks of two stores. From S3 on, a
  dependency between components is a reference. A dependency between tasks is still a sentence,
  because L5 gives an action no edge to another store.
- `roadmappinscode` names a project's store as a repository with the suffix `roadmap`. The
  Prodrome's store is already on a branch of its own repository (section 6), so the library and
  the framework keep that layout. The application's roadmap does not move.
- `roadmappinscode` also says: "Several roadmaps are combined in a deployment's view, never in one
  store". This plan keeps that rule. A total store holds references and never another store's
  rows.
- The situations plan's open question 3 (readings from outside the store) is answered by stage M:
  one box job, declared in the instance file, writes levels as its own actor, and the page marks
  them "measured". Its first need is the contribution component of section 6.
- `publictaskwords` names the owner and the main session as a public store's only writers. Stage M
  adds the actor `measure`, whose words are a fixed form of numbers, a source name and anchors,
  and which door 1 reads like any writer.
- `movetonew`: each stage that replaces a reading deletes the old one in the same stage (P, S1, S2,
  E1). No old shape is read after its stage, because every store can be migrated.
