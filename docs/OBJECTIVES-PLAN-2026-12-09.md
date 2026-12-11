# Objectives: list a store's todos by their price under its plan

Roadmap task `repohealth`. A todo store can declare its objectives. Its open todos are then
listed by their price under the plan value that the Prodrome's kernel computes
(`prodrome_fpl::plan`, the Prodrome's `docs/design-plan-value.md`). The first store to use it
is this repository's public roadmap.

## Decided by the owner

1. Each store has one composed objective. Nothing is merged across stores.
2. The root of the tree is the geometric mean of the store's objectives. Each objective is a
   mean of the open todos attached to it, and each todo's own function is a leaf. A todo names
   one objective.
3. The roadmap's objectives, strictest first: (a) the owner's data is safe, nothing lost and
   nothing leaked; (b) ease of use; (c) performance; (d) simplicity; (e) others can adopt it.
   Each takes the exponent −4, and the root weighs them 5 to 1 in this order (stage 4).
4. A done todo leaves its objective from the moment it is done. The history keeps when.
5. A store that declares no objectives is listed as it is today.

## Decided here

**An objective is a todo of the store, and its function is a mean of its members' functions.**
(Stage 4. Stages 1 to 3 kept a file, `objectives.toml`, beside the store. The owner rejected it:
a side file has no history, no author and no signature, does not replicate, and is a second
source of truth.) The term language already says everything an objective needs. A todo's term
`Conj([Ref a, Ref b, …], p)` is the power mean, with exponent `p`, of the functions of `a`, `b`,
…. That is the shape a subtodo already gives its parent (`authoring::Composed`), so attaching a
todo to an objective is the ordinary edge from parent to child: a `Ref` in the parent's term.
Nothing new is stored, and the library needs no change.

- **An objective** is an open todo whose term is a `Conj` of `Ref`s to todos of its own store
  and nothing else. Its exponent is the `Conj`'s `p`. It is added, renamed, repriced and closed
  by the ordinary verbs, and its history is the store's.
- **The root** is the open todo whose id is `plan` (`objectives::ROOT`), and it is an objective:
  the weighted geometric mean of the store's objectives. A store with no such todo declares no
  objectives and lists as before. An id names the root because every other mark (a new kind, a
  field, a new event) changes a shipped stored format, and `plan` is store-local data that a
  person can read and revise.
- **The tree** that the kernel values is the root's term with each `Ref` to an objective
  replaced by that objective's tree. An objective can hold objectives, so the tree has any
  depth. Every other `Ref` stays a leaf: a todo with work of its own. A `Ref` that comes back to
  an objective on the path stays a leaf, which reads `∅`, so a loop that two replicas write
  ends. A release is a mean of its items, so a release attached to an objective is read through
  to its items, and its items are not counted twice.
- **The label** of a priced todo is the objective whose term names it first, depth first from
  the root. A todo can serve two objectives; it is counted in both.
- **A todo that no objective names has no price.** It keeps its own reading, as a todo with no
  number does today. The root names no default: a default would be a second attachment rule
  beside the `Ref`, and a new todo is attached with one act (`--parent`).

**The verbs.** `todo add <id> --parent <objective>` attaches a new todo (it exists).
`todo update <objective> --members +a,-b` attaches and detaches existing todos, and
`todo update <objective> --mean <p>` makes the todo's function the mean of its members with
exponent `p`, with no term of its own. Both are `authoring::recompose`, which `release items`
also calls. To declare an objective, add a todo and then give it members and a mean.

**The migration.** `suzatary migrate-objectives <objectives.toml> --chain <chain>` reads the
file once and appends, for each objective, one record whose term is the mean of its todos,
sorted by id, at −4, and then the root, weighted by the file's order, strictest first: of `n`
objectives the first weighs `n` and the last 1. The file's exponents are replaced, and each
objective's rationale names the one the file gave. A todo that no objective names and that is
open and not itself a mean of references goes to the file's default objective. The migrated
store prices every todo to the last bit as a store holding the declared tree written by hand
(`app/plan/tests/objectives.rs`). The prices are not stage 3's: the exponents and the weights
change them on purpose. Without `--write` the verb prints each todo's price after the migration
and writes nothing, so the maintainer reads the new order before writing it. No reader of the
file remains after this stage, and `roadmap-push.sh` carries it no more.

An objective cannot be a `category`. In the roadmap, the category of a task is the code unit it
lives in (`listed::Package`), and a task in any unit can serve any objective, so one field
cannot hold both axes.

**Every objective takes the mean of its members at −4 (`PRIORITY_POWER`), as a parent takes
its subtodos'.** (Decided in review of stage 4. Stage 1 chose −1, the harmonic mean, for (b) to
(e), and a todo at 0.2 then lost its place to satisfied todos of other objectives because its
objective also held many satisfied ones.) For one todo at 0.2 among ten at 0.8 in one
objective, with M the objective's reading, m the price of the 0.2 todo inside the objective
(the others done), and m′ the price of a 0.8 todo:

| p  | M      | m      | m′     |
|----|--------|--------|--------|
| −4 | 0.3608 | 0.3628 | 0.9697 |
| −2 | 0.5204 | 0.5606 | 0.9754 |
| −1 | 0.6286 | 0.7333 | 0.9778 |
| 0  | 0.7053 | 0.8639 | 0.9799 |

At −4 the low todo sets its objective's reading, whatever else the objective holds.

**Strictness between objectives is the root's weights**, which follow the owner's order: (a) 5,
(b) 4, (c) 3, (d) 2, (e) 1. A `Conj` has no weights, and an offset cancels in the price's ratio,
so a weight `k` is `k` references to the objective in the root's `Conj`: a weighted geometric
mean with whole weights (`objectives::root`), with no new stored shape and no change to the
library. In the tree of five objectives, a todo whose price inside its objective is m reads
`m^(w/15)`: for m = 0.3628, 0.7132 under (a), 0.7631 under (b), 0.8165 under (c), 0.8736 under
(d) and 0.9346 under (e). Equal todos under different objectives rank in the owner's order. The
verbs change an objective's importance with `--members +<objective> --offset <d>`, which changes a
member already there (a positive offset raises its floor, so it matters less), and
`--members -<objective>` removes it.

**The list prints the price as the row's percent, and the own fulfillment and the objective
beside it**: `64.66%  roadmap  plan  …  (own 40.00%; objective safety)`. The price is what
orders the row, so it stands where every row's ordering number stands. Low is urgent.

**The course of a todo is its function in force now, read as `Course::Open`, or as
`Course::Missable` where its term states a deadline (stage 5).** A todo whose reading now is not a number (`∅`, a loop, or a function that does not link) is in no
objective. It keeps its own reading and is listed last, as today. Only open todos enter the
tree. A blocker is raised to its waiter's price, as the waits raise it today.

**Objectives carry weights in the root**, 5 to 1 in the owner's order of strictness, written as
repeated references (above). They replace stage 1's plain geometric mean.

## Stages

1. This change. Move the Prodrome pin to the merge of the `plan` module (52e5590; no release
   holds it yet). Add `suzatary_plan::objectives` (the declaration, the tree, the prices through
   the kernel), `Ranking` in the one list, and the `objectives.toml` reader. Prosopon still pins
   62d9f5e, so a `[patch]` in `app/Cargo.toml` gives it this revision's `prodrome-json` until
   Prosopon moves.
2. The maintainer writes the roadmap's `objectives.toml` and attaches its open todos. No code.
3. The web app's list and the briefing read the same price. A tab's rows carry a number and no
   closed term, so the tab cannot call `Objectives::prices`. The box calls it and serves the
   answer, `GET /api/<chain>/prices`, which the list page and the page of one todo hold beside
   their fold. The briefing reads `todos open --chain life`, which is `listed`, so it has read
   the price since stage 1. Done.
4. The objectives move into the store, as above. The file's reader, `Ranking`, the server's
   `Declarations` and the push's carrying are deleted. The maintainer runs the migration once on
   the roadmap.
5. A todo that states a deadline (the earliest `Decay` end date of its term) is read as a
   `Missable` course. After the deadline the kernel answers missed with the reading at the
   deadline: no plan can do the todo, so it has no price. The one list keeps it as a missed row
   below the numbered rows, and `/prices` leaves it out. `objectives::prices` takes the plan to
   value, so a plan (a day for each todo) can be valued, not only the empty plan. Done.

## Limits

- The one list sorts every store on one axis. A price of the roadmap and a fulfillment of the
  owner's list stand side by side, although they are different readings; `--chain` lists one
  store.
- The price is `m^(1/N)` for `N` objectives with open todos, so it moves toward 1 as objectives
  are added. It orders the rows of one store; it is not an anchor of the scale.
- The cost is two values of the tree for each todo, at seven instants each: quadratic in the
  open todos of the store. The roadmap holds about a hundred. The plain evaluation is the design.

## Stage 6: how a store's todos are composed

A todo whose term is a mean over references to its members is a group (`suzatary_record::group`).
The root is one. The rule, the calibration history and the grouped list are read from that term;
nothing is typed by hand.

- **The rule.** `todo show` (`rule`) and the todo's page print it in words. A group at the
  exponent −4 is "all of" its members; any other exponent is shown as a number beside a word
  ("members average" at 1, "the worst member decides" below −4). Each member whose weight is above
  1, or that carries an offset, has a line: "matters little: cannot pull the group below 0.8".
  "Any of", if ever needed, is the De Morgan dual 1 − all_of(1 − x); it is not built, nothing asks
  for it.
- **Calibration.** A weight, an offset or an exponent is an ordinary revision of the group's
  term. The group's history shows each change as was and now, with its actor and time, and a
  member's page lists the changes of the groups that hold it (`calibrated`). The list marks a
  todo whose calibration changed within the last day, the simpler of that and "since the reader
  last looked", which needs a place to keep what a reader saw.
- **Two orders.** The flat list by price stays the default, and it holds the todos alone: a
  group's reading and a todo's price are two scales, so `suzatary_plan::listed::todos` drops each
  group. `todos open --grouped` prints the tree: each group with its rule on a line beneath it,
  its members below in price order. The web list's "Flat" pill already nests by composition; a
  rule on its group lines needs the worker's
  `Line` to carry it, which is in `app/wasm`, so it is left to a later stage.
- **Offsets.** The reader prints an offset where a term has one. Nothing here writes one.

## Stage 7: the plan value moves to form C

The Prodrome at 8d18d0c values a plan in form C (its `docs/design-plan-value.md`, section 8,
"Stage 2"): a group is a `Mean` whose members carry weights, a done todo reads 1 and a todo that is
missed now reads its missed reading, and a todo's own term holds only its own state under an offset.

- **Groups.** `Group` reads a `Mean` and a `Conj`; for a `Conj` each repeated reference adds 1 to the
  weight, and for a `Mean` the weight is the member's. The plan tree is a `Mean` with those weights.
  `Composed` writes a parent of subtodos alone as a `Mean` when a subtodo weighs more than 1, as the
  root does, and reads back the `Conj` that stored the same weights by repetition; a `Conj` of
  distinct subtodos stays a `Conj`. A stored `Conj` is rewritten as a `Mean` only when a verb revises
  it.
- **Prices change in two cases, by the library's rule.** A todo missed now stays in its objective at
  its missed reading, so it holds the objective down, where it was left out before (the missed todo's
  test shows 64.66% becoming 95.71% for its objective's other todo). A done todo that a tree names
  reads 1.
- **The translation.** `suzatary migrate-plan-value --write` revises each open todo whose own term is
  a priority `Flat(p)` or a deadline `Decay(s, e, D, L)` to `Offset(p, Flat(0))` or
  `Offset(e, Decay((s − e)/(1 − e), 0, D, L))`, the term of a todo with subtodos being its own part
  of the `Conj`. Every other term is left: a cycle, a drawn curve, a deferral, a call or a
  hand-written term. A todo that an agent wrote and the owner has not confirmed is left, since a
  trusted revision would confirm it. A run again writes nothing for what it already moved. A deadline
  reads 0.981 in place of 0.980 before its lead-up, so `verify --pins` names the pinned prices that
  move, and the maintainer records them again.
- **The counts.** Without `--write` the same verb writes nothing and prints, for every chain of the
  instance or the one named, three counts and the number of revisions it would write: the plan trees
  in which a reference to a todo of the store stands under a mean; the plan trees in which a todo of
  the tree holds a reference under the gate of a `Gate`; and the todos at a leaf of a plan tree whose
  own term is none of the above.
- **Next.** `Price::term` and the decision writer write the new form, and `Stated::of` reads a todo's own
  term in either form; the verb's run on the stored todos is a stage of its own, and the stage after
  it deletes the old-form arm of `Stated::of`.
