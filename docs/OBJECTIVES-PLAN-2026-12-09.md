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
   nothing leaked, exponent −4; (b) ease of use; (c) performance; (d) simplicity; (e) others
   can adopt it.
4. A done todo leaves its objective from the moment it is done. The history keeps when.
5. A store that declares no objectives is listed as it is today.

## Decided here

**The declaration is a file beside the store, `objectives.toml`, and it names the todos.** It
has the shape of `releases.toml`: the genesis of the store it is about, the objectives in
order, each with a name, an exponent and the ids of its todos, and a `default`. The CLI reads
both files through one function, `instance::project::beside`, generic over a `Declaration`.
An objective cannot be a `category`. In the roadmap, the category of a task is the code unit
it lives in (`listed::Package`, checked against `context.toml`'s units), and a task in any
unit can serve any objective, so one field cannot hold both axes. The deployment's
`[categories]` is a section order for the owner's list, not an objective. A new field on the
record would change a shipped kind's stored format. So the store's declaration names its
todos, as a release's spec names its items.

**A todo that no objective names is under the default objective.** The attachment is in the
declaration, not in the todo, so authoring cannot refuse a todo. A new todo is listed and
priced at once, and the maintainer moves it with a one-line edit. The parse refuses a
declaration whose default is not one of its objectives, and a todo named by two objectives.

**The exponent of objectives (b) to (e) is −1, the harmonic mean.** For one todo at 0.2 among
ten at 0.8 in one objective, with M the objective's reading, m the price of the 0.2 todo inside
the objective (the others done), and m′ the price of a 0.8 todo:

| p  | M      | m      | m′     |
|----|--------|--------|--------|
| −4 | 0.3608 | 0.3628 | 0.9697 |
| −2 | 0.5204 | 0.5606 | 0.9754 |
| −1 | 0.6286 | 0.7333 | 0.9778 |
| 0  | 0.7053 | 0.8639 | 0.9799 |

At −1 the low todo still pulls its objective well below the arithmetic mean (0.745), and the
same todo under (a) is priced far ahead of it (0.363 against 0.733), which is the order the
owner asked for. At 0 the four objectives would be as lenient as the root. In the tree of five
objectives, the root reads `m^(1/5)`: 0.8165 under (a) and 0.9399 under (b). A single exponent
leaves (b) to (e) equal in strictness; a ladder is a change of data in the declaration.

**The list prints the price as the row's percent, and the own fulfillment and the objective
beside it**: `72.10%  roadmap  plan  …  (own 40.00%; objective safety)`. The price is what
orders the row, so it stands where every row's ordering number stands. Low is urgent.

**The course of a todo is its function in force now, read as `Course::Open`.** A todo whose
reading now is not a number (`∅`, a loop, or a function that does not link) is in no
objective. It keeps its own reading and is listed last, as today. Only open todos enter the
tree. A blocker is raised to its waiter's price, as the waits raise it today.

**Objectives carry no weight.** The root is the plain geometric mean, as decided.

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
4. When the kernel's stage 2 lands, a todo with a deadline becomes a `Missable` course, and a
   plan (a day for each todo) can be valued, not only the empty plan.

## Limits

- The one list sorts every store on one axis. A price of the roadmap and a fulfillment of the
  owner's list stand side by side, although they are different readings; `--chain` lists one
  store.
- The price is `m^(1/N)` for `N` objectives with open todos, so it moves toward 1 as objectives
  are added. It orders the rows of one store; it is not an anchor of the scale.
- The cost is two values of the tree for each todo, at seven instants each: quadratic in the
  open todos of the store. The roadmap holds about a hundred; the kernel's stage 3 is the
  answer if a measurement asks.
