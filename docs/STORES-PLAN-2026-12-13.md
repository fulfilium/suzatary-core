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

  `source` is a closed enum, one constructor per reading of the contribution component (below),
  each with the inputs it reads: the GitHub REST API (merge times, review comments, check runs),
  the reviewer's log (launch, send-back and deploy lines) and the deploy log. Each input is a
  path or a repository that the declaration names. The GitHub token is a declared secret, read
  only, resolved by name (`secretask`).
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
| | `launchtomerge` | median hours from a session's launch to its merge | worse | reviewer's log, GitHub |
| | `mergetolive` | median hours from merge to live (application only) | worse | GitHub, deploy log |
| | `noidlewithwork` | share of checks at which 3 or more sessions worked while a ready row existed | better | reviewer's log, the store |
| | `noneedlesswait` | hours a row waited on another row or on a person when the wait was not needed: after its blocker closed, or with green checks and no review | worse | the store, reviewer's log, GitHub |
| `quality` | `nosendback` | share of pull requests merged without a send-back | better | GitHub review comments, reviewer's log |
| | `nolaterfix` | share of pull requests that needed no fix or revert within 7 days | better | GitHub |
| | `redsfromchange` | share of red gate runs that stayed red until a new push, so the change caused them and not a flake | better | GitHub check runs |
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
same anchors, so the next run reads the same rule. Each source reader is pinned by one CLI test
over a fixture log and a recorded API answer. Nothing is replaced: a level set by hand stays, and
the job is a second writer of the same register.

**C1, C2, C3 (core): a private store shared with one person.** C1 adds `Kept::Shared` and
`audience = "shared"` (`app/plan/src/wait.rs`, `app/cli/src/instance/followed.rs`, door 1), with
the S3 law extended to the new constructor. C2 adds `trust` to `[[follows]]`, read through the
deployment's `Trust::admits`, and its proof is one law: a followed store with a trust root folds
exactly the writes that the root's roster signed. C3 adds the push of a chain with a `remote` to
its own repository (`app/tooling/src/data_push.rs`).

**D (dialectic): a claim store as a member.** Section 11 gives the meaning. Dialectic moves its
Prodrome dependency to the revision of P (a release once one holds it), and exports
`dialectic::member(nodes, now) -> fpl::Member`: each claim's course as a `Piecewise` of `Flat(b ·
d)` pieces, `Absent` where it has no point. The repository is dialectic. Files: `Cargo.toml` and
`core/Cargo.toml` (the Prodrome revision), `core/src/course.rs` (new), `core/src/lib.rs`, a law
test file under `core/tests/`, `docs/design.typ` (a section "Read by another store", which
replaces the assessment as the answer for a reader that prices by a claim), `README.md`. Proof:
law D4, over generated stores: at every instant the course equals the belief times the delivery
that `json` prints, and the goal read through the member equals the goal that `show` prints. Law
D2, over generated runs of records: appending a record at `t_e` changes no piece before `t_e`.
D2 is a law over runs of acts, so it runs once at 20,000 cases before the pull request is ready,
and its failing seeds stay in the regressions file. Law D3 is held by the signature: `member`
takes the objects and the instant, and no policy or name.

**S4 (core): a followed claim store, read.** After D and S2. The pin of dialectic, by revision,
in `app/Cargo.toml`, `app/Cargo.lock` and `flake.nix`. `[[follows]]` becomes a sum read once at
startup from the store's schema name: a todo store keeps its `untrusted`, a claim store has none,
and a store at any other schema is refused by name. `priced` puts each claim store's member into
the set with `Stores::with`. Files: `app/Cargo.toml`, `flake.nix`, `app/cli/src/instance/followed.rs`,
`app/plan/src/priced.rs`, `context.toml` (the unit's new dependency), `app/cli/tests/todos.rs`.
Proof: a CLI test over a fixture claim store that dialectic's library writes in the test, which
lists the two rows of section 11.4 and their prices, and the 01-11 row again after the outcome is
appended (law D2 at the edge). Law D5 needs no new test: the `app/plan` tests run unchanged.
Nothing is replaced, because no reading of a claim exists before this stage.

**S5 (core): the row of a situation read from a claim.** After S4. The row shows where its level
is read from and the copy's date, it has no level control, a level set on it is refused with
the words of section 11.5, and a situation that reads `∅` names its reason. A level set is
refused at its one door, so `situation set` and `suzatary measure` (a `[[measures]]` entry that
names such a situation) refuse alike. Files: `app/pages/src/todos.rs`, `app/api/src/authored.rs`
(the refusal), `app/cli/src/commands/measure.rs`, `app/cli/tests/todos.rs`,
the shots gallery's test world (a claim store among its follows). Proof: the CLI test of the
refusal, and the page drawn at phone width in each state of section 11.5.

**P2 (Prodrome) and V2 (Prosopon): the dispatch moves up.** After V and D, when the viewer reads
a claim store. P2 adds to `view` a map from a schema name to a member builder, beside
`stores_with`, with one law: a set built through the map equals the set built by `Stores::with`
from each builder's member. V2 registers `dialectic::member` in the viewer. The next pull request
in this repository registers it the same way and deletes the sum of S4.

**The order.** P, then S1. After S1, S2 and S3 can run in parallel. E1's code half can run in
parallel with P, because it touches only the push. M runs in parallel with P: it writes levels,
which the current reading already reads. M and S3 both edit door 1, so the second of them to land
merges the first. F waits for S3 and E1, and the contribution situations of the new stores need M
only for their daily readings, not to exist. V waits for P. C1 follows S3, because both edit door
1, and can run in parallel with S2. C2 and C3 follow C1 and can run in parallel with each other.
D waits for P and can run in parallel with S1 to S3. S4 waits for D and S2, and S5 for S4. P2 and
V2 wait for V and D.

**Where the generic pieces live.** `Plan::read_with` names no concept of this repository, so it
is the Prodrome's (`reading/src/groups.rs`). `calibrate` and `Anchors` name none either. They stay
in `app/plan/src/measured.rs` for M, free of this repository's types, so that M does not wait for a
Prodrome release, and they move to the library's `fpl::plan`, beside `Level`, with the next
Prodrome pull request that needs them. `Kept`, the audience, door 1, the CLI, the measuring job's
sources and the push are this repository's: they hold this deployment's policy. The course of a
claim is dialectic's, because its rule is. The dispatch from a schema's name to a member builder
is the Prodrome's from P2 on.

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

## 11. (i) A level read from a claim of another schema

This section is a test case for stages V and S: an objective whose components come from several
stores, where one member is not a todo store. The case is a situation whose level is a claim's
reading in a store of dialectic (github.com/fulfilium/dialectic, its README and
`docs/design.typ`). A dialectic store is a Prodrome store at dialectic's declared schema. Its
claims are not todos: a claim has a belief, the probability that it is true where it was tested,
computed in log-odds from its prior and the predictions, outcomes, readings and papers that bear
on it; and a delivery, the fulfillment that the claim gives its goal if it holds.

Today a project that wants a situation's level to follow a claim copies the number by hand, or
with a script that holds its own copy of the rule that gives the number. The copy drifts from the
claim, and nothing shows it. This section removes the copy. No store holds another store's
number, and no host holds a second copy of the rule (`oneowner`, law L3).

### 11.1 What the level means

**The denotation.** Let `h` be a store at dialectic's schema and `k` one of its claims. At the
instant `t`, read `h` from its own objects whose `at` is at or before `t`, trusting every writer.
Let `b_h(k, t)` be the claim's belief in that reading and `d_h(k, t)` its delivery in force. Then:

```
⟦(h, k)⟧_U(t) = b_h(k, t) · d_h(k, t)    h is a member of U at dialectic's schema, k is a claim
                                           of h, and dialectic gives k a point at t
              = ∅                          otherwise
```

A situation `s` of a store `S` reads the claim when its term is `RefIn(h, k)`, with `h` the whole
genesis. Its course is `L_s(t) = ⟦(h, k)⟧_U(t)`, and the rest of section 1 applies unchanged:
the situation is a leaf of `S`'s tree, and it is read at each instant of the plan.

**Why the expected delivery, and not the belief or the delivery alone.**

1. It is the number that `h`'s own goal reads for the claim. Dialectic binds each `Ref(k)` of its
   goal to the claim's expected delivery, belief times delivery. So a component of `S` that names
   `RefIn(h, k)` reads exactly what `h`'s goal reads at that leaf. Law L4 then holds across the two
   schemas: a total that inlines `h`'s goal reads the same as a total that refers to it. There is
   one rule, and it is `h`'s.
2. A level is a fulfillment, and the expected delivery is the expected fulfillment: the claim
   gives `d` if it is true and nothing if it is false. The belief alone is the case `d = 1`, so it
   needs no reading of its own. A writer who means "the claim is true" states `--delivers 1`.
3. The delivery alone is what the claim gives if it holds. It is not a state of the world, and a
   level read from it would price an untested claim as a fact.

**Not "the last outcome before `t`".** The reading at `t` reads every object of `h` at or before
`t`. The course therefore steps at the instant of each record that moves the belief or the
delivery: an outcome, a count, a reading, a recall, a paper, a tuned, indirect or uninformative
mark, a lineage, a pool, a withdrawal, and a claim's revised prior or delivery. Between two such
instants the course is constant.

**After now the course is flat, and that is correct.** The plan reads its root at now and at 1 to
32 days. No object of `h` is dated after now (a future-dated object is a wrong clock, which
`verify` reports), so the course is constant over those instants. That is also the right
expectation: the belief expected after a registered test, weighted by the test's two registered
probabilities, equals the belief before it. The plan needs no forecast of an outcome.

**Which readings of a claim are levels.**

| reading | in `[0, 1]` | a level | why |
|---|---|---|---|
| expected delivery, `b · d` | yes | **yes** | the reading above |
| belief `b` | yes | as `b · d` with `d = 1` | no second reading for one case of the first |
| generality (the next cell) | yes | no, not now | it answers another question: "will it hold in the next cell". A project that wants it states that as a claim of its own |
| delivery `d` | yes | no | a fulfillment under a condition, not a state |
| a parent with unmarked correlation | no: an interval `[lo, hi]` | no, reads `∅` | dialectic gives it no point, and refuses it in its own goal for the same reason |
| confidence | no: five ordered words | no | an amount of evidence, not a degree of a fact |
| usefulness | yes | no | a reading of `h`'s goal, so a level made from it would depend on another objective |
| a test's price, a proposal's index | the price yes, the index no | no | prices of actions, not states |
| a Brier score | yes | no | a fact about a forecaster, not about the claim |

**The course as a term.** The course of `(h, k)` is a closed term: a `Piecewise` with one piece at
each instant `t_i` at which the reading changes, each piece `Flat(b · d)` read at `t_i`, or
`Absent` where dialectic gives no point. Flat and Piecewise are read exactly, with no sampling
(CLAUDE.md, "Sampling"). The term is computed from `h`'s objects at each read. It is never stored.

**Trust.** The reading trusts every writer of `h`. A follower's `untrusted` names are its policy,
and a level that changed with them would differ between deployments (law D3 below). Trust that
belongs to the store itself, such as stage C2's signed roster, acts on which objects are in the
member, so it changes the object set and not the rule.

### 11.2 What #214 gives, and the one addition

**What exists.** Prodrome #214 gives `Plan::read_with(set, objective, now, moves, against)`. The
argument `against` is an `fpl::Stores`, and `Stores::with(prodrome, Member { specs, env })` takes
any member whose specs are closed terms. A `RefIn(h, k)` reads `k`'s spec in the member `h`, at
each instant of the plan. A store that the set does not hold reads `∅`, and `lacks` names an
entity that the member does not hold. So the kernel reads a course term of section 11.1 with no
change.

**What is missing.** Nothing builds that member from a dialectic store. `fold::stores` reads such
a store as a declared schema (SPEC §6, "The price of a declared entity"). Dialectic's claims have
no `Term()` register, because the belief is computed and never stored. So every claim reads
`Absent`, and by SPEC §6 it adds no lack. Today a `RefIn` to a claim therefore reads `∅` and says
nothing. This is lawful and silent, and the plan's rule is that nothing is silent (section 3).

**The addition.** Dialectic exports one function, `dialectic::member(nodes, now) -> fpl::Member`:
for each claim of the store, the course term of section 11.1, and an empty environment. A host
puts the member into `against` with `Stores::with`. Nothing else is added.

The reading lives in dialectic and nowhere else:

- **Not in the Prodrome's kernel.** The kernel would gain the semantics of one schema: Bayes in
  log-odds, the coarse scale of ratios, the marks, lineages and pools, and Fréchet points. Each new
  schema would then ask for its own.
- **Not in the schema's declared text.** The declaration language states events and registers.
  The belief is a computation over many entities (a claim, its predictions, the groups of runs,
  the marks). The language cannot state it, and a language that could would hold a second copy of
  the reader in another form.
- **Not as a stored number.** Dialectic's design names an *assessment*: an event that holds a
  computed number and the version that computed it. An assessment, a level that a script sets, and
  a number written by hand are each a copy that can go stale. With a reading, staleness cannot
  occur, so no rule is needed to detect it.

**Which store owns which fact.**

| fact | owner |
|---|---|
| the claim, its prior, its delivery, and each piece of evidence | `h`, written by dialectic's commands |
| the rule from that evidence to a belief and to the course | dialectic's library, at the revision that the host pins |
| the situation, its title, its place in a component and its edge's offset | `S` |
| the reference `RefIn(<genesis of h>, k)` | `S`, as the situation's term |
| the level at an instant | nobody: it is read |
| the price of a test of the claim | `h`, read by `dialectic tests` and `dialectic plan` |

**The same on every deployment.** The course is a function of `h`'s object set and of the
reader's revision, and of nothing that a deployment declares. This repository pins dialectic by
revision in `app/Cargo.toml` and `flake.nix`, as it pins the Prodrome (`prodromedependency`).
Dialectic, the Prodrome and this repository build against one revision of `prodrome-fpl`.
Otherwise `Member` is two types, and the call does not compile, so the build checks this.

**How the box knows the schema.** A followed store carries its schema's text, and the schema's
name is that text's SHA-256, which a dialectic law test pins. At startup the box reads the name
of each followed store once, into a closed sum, `Schema::Todo | Schema::Dialectic`. It refuses a
store at any other schema by name, and it refuses `untrusted` on a follow at dialectic's schema,
because that reading takes no policy. The sum decides which function builds the member: the
existing fold for a todo store, and `dialectic::member` for a claim store.

**The generic piece.** The choice of a builder by a schema's name names no concept of this
repository. While one host reads one other schema, the sum above is enough. When Prosopon's
viewer (stage V) reads a dialectic store too, the dispatch moves to the Prodrome's `view`, beside
`stores_with`, as a map from a schema name to a member builder, and the sum here is deleted in the
same change (stage P2 below).

### 11.3 The laws

These are stated here. The stages below test them.

- **D1. An absent store reads as absent.** If `h` is not a member of `U`, `(h, k)` reads `∅`, the
  situation counts as no member of its mean (law 5 of section 1), and the list's header names `h`
  (section 3). If `h` is held and `k` is no claim of it, the member does not hold `k`, and `lacks`
  names `(h, k)`. A claim with no point at `t` reads `∅` at `t`, and the situation's row says so
  (11.5). No case reads `∅` without a line that names it.
- **D2. A new object changes the level only from its instant.** Let `e` be an object of `h` with
  `at = t_e`. For every claim `k` and every `t < t_e`, the course of `(h, k)` with `e` equals the
  course without `e`. So every level, value and price that `S` reads at an instant before `t_e` is
  unchanged by appending `e`. This holds because dialectic reads at `t` only the objects at or
  before `t`. The instant is the object's `at`, not the time of its append: a back-dated object
  changes the past from its `at` on, because time is data (`ordercausal`).
- **D3. The same on every deployment.** Two universes that hold the same object set of `h` give
  `(h, k)` the same course, whatever else they hold, whatever their names for `h`, their
  `untrusted` names and the instant of the read. This is law L1 for a member of another schema.
- **D4. The reading agrees with its owner.** At each instant `t`, the course of `(h, k)` equals
  the claim's belief times its delivery as `dialectic json --at t` prints them, and the goal of
  `h` read through the Prodrome's evaluator over that member equals dialectic's "goal at the
  expected deliveries". This is the law that replaces the copy: the two numbers are one
  computation, and a test shows it.
- **D5. Conservative.** A universe with no member at dialectic's schema gives every reading and
  every price that section 1 gives, bit for bit.
- **D6. Read, not moved.** The situation is measured (situations plan, section 2): its level is
  read and never set, a level set on it is refused, and no move names it. An action of `S` cannot
  raise a claim. The action that tests the claim writes in `h`, through dialectic's commands, and
  `h` prices it (L3, L5).

### 11.4 Worked example

The names are invented. The store `S` holds a method's work. Its root, `method`, is "all of"
(p = −4) over two situations, each at the offset 0:

- `causefirst`: "the method's order puts the cause first". Its term is `RefIn(<genesis of h>,
  cause_first)`.
- `writeup`: "the method's section is written". A judged level, `Flat(0.5)`.

The action `draft` moves `writeup` with the bound `AtLeast(1)` and the likelihood 1. It has no
deadline. A dialectic store `h` holds the claim `cause_first`, written on 2027-01-04 with the
prior 0.3, `--delivers 1` and the rival "the order is an artefact of the data's layout". On
2027-01-05 a prediction `P` is registered on it, with `P(held | claim) = 0.8` and
`P(held | rival) = 0.3`. Its ratio, 2.67, is rounded on dialectic's coarse scale to 2. The times
are in UTC.

No level in `S` has a deadline, so each level is constant over the plan's instants, and the
value of a plan is the root's reading. The price of `draft` is `value(P) / E(draft)`:

| read at | objects of `h` read | `causefirst` | value | `E(draft)` | price of `draft` |
|---|---|---|---|---|---|
| 2027-01-11T12:00 | the claim and `P` | 0.300 | 0.3461 | 0.3560 | 97.20% |
| 2027-01-13T12:00 | the same, and `P` held at 2027-01-12T09:00 | 0.462 | 0.4789 | 0.5428 | 88.22% |

After the outcome, the odds 0.3 / 0.7 times 2 give the belief 0.462, and the delivery is 1. Three
facts follow from the table:

1. The outcome raises `causefirst` from its instant on, and no person writes anything in `S`.
2. `draft` becomes more urgent although it does not move `causefirst`. Under p = −4 the weakest
   member pulls the root down, so while the claim is weak, the write-up matters little; once the
   claim is stronger, the write-up is the weaker member.
3. Law D2: a read at 2027-01-11T12:00, made after the outcome was appended, still reads 0.300 and
   97.20%. If the outcome had been written with `--at 2027-01-10T09:00`, the 01-11 row would read
   0.462 from 01-10 on.

A move of `draft` that names `causefirst` is refused (law D6). If the claim were a parent with
unmarked correlation, `causefirst` would read `∅`, the root would read `writeup` alone, and the row
would say why.

### 11.5 What the person sees

The person writes one situation and then only reads it.

- **Writing it.** `todo update causefirst --term 'RefIn(<genesis>, cause_first)'`, or with the
  text form `todo:+<genesis>/cause_first` once stage S3 parses it. The situation's row then shows
  its level and the line `read from claim cause_first of +5c1e9a…, as of <the copy's date>`.
- **Setting its level.** The row has no level control. A level set on it, by `situation set` or
  by the measuring job, is refused with
  the words "causefirst is read from claim cause_first of +5c1e9a…; its level changes when the claim's evidence
  changes there".
- **No point, or no store.** The row reads "no reading now", followed by the reason: "+5c1e9a… is
  not held", "cause_first is not a claim of +5c1e9a…", or "cause_first has no point: its parts'
  correlation is not marked".
- **A new outcome.** After the next fetch of the follow, the row shows the new level and its date.
  The person does nothing.

**The two simplicities.** The behaviour becomes simpler: the person stops copying a number and
reads no rule twice, and the level they see is the level that dialectic prints. The code becomes
simpler: the copying script and its copy of the rule are deleted. One function is added in
dialectic and one constructor of a closed sum here.

### 11.6 Limits

- **The level is as fresh as the copy.** A followed store is read as of its last fetch
  (section 3), so a new outcome reaches `S` at the next fetch, and the row dates the copy.
- **The tab holds no followed store.** In the tab, `causefirst` reads `∅` with its lack named,
  until followed stores reach the tab and `app/wasm` links dialectic's reader. That is the general
  limit of every followed store, and this section does not lift it.
- **Every writer of `h` is trusted.** A store whose untrusted writers must not move its levels
  needs a trust that the store holds (stage C2), not a policy of the follower.
- **A cost per read.** The member reads dialectic once for each instant at which the course
  changes, which is one reading per evidence record of the store. That is cheap at hundreds of
  records. A dialectic reading that is incremental over time would remove the factor, and it is
  dialectic's to add.
