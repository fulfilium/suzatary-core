# Situations: price a todo by the situations it moves

Stage 0 of the situations change. This document is the plan only. It changes no code.

Today a store's objective is a tree whose leaves are todos. An objective is a mean of its open
todos (`docs/OBJECTIVES-PLAN-2026-12-09.md`), and a group composes its member todos
(`docs/CATEGORIESGONE-PLAN-2026-12-11.md`). The owner corrected this model on 12-12: a todo does
not make up a fulfillment. It contributes to one or several. The current state of things is
what lowers a fulfillment.

**Decided by the owner, and not open here.** An objective is a composition of components. A leaf
is a **situation**: a fact about the current state, with a level in `[0, 1]`. A **todo is an
action**. It is no term of any fulfillment, and it can move several situations. Planning asks
which actions raise the store's value. This supersedes three things: todo terms as leaves, "each
objective is a mean of its open todos", and a group's fulfillment as the composition of its
member todos.

Every reference to the Prodrome below is to the pinned revision `23d3168`.

## 1. What it means

This section states the meaning. The later sections derive the stored events, the code and the
stages from it.

The problem is one of control:

- **The state** is the vector of situation levels. Each situation `s` has a **course** `L_s`: a
  function from an instant to a level, or to `∅`. Its stored levels give it (section 2).
- **The objective** is a function of the state. It is the store's root component: a term whose
  references name situations, read by the kernel's evaluator (SPEC §7). It is the existing plan
  tree, with situations at its leaves where todos stood.
- **An action** `a` has a set of **moves**. Each move names one situation and gives a level
  `done(a, s)`. An action with a deadline `D_a` also gives a level `missed(a, s)` for each move,
  with `missed(a, s) ≤ done(a, s)`.
- **A plan** `P` maps some actions to a day after now: the day on which the action is done.
  "`a` is done in `P` by `t`" means `P(a) = k`, `now + k ≤ t`, and `now + k ≤ D_a` where `a`
  has a deadline. An action done after its deadline is not done for any reading.

**The level of a situation under a plan.** At the instant `t`:

```
floor(s, t)   = Most { done(a, s)   : a moves s, a is done in P by t }
ceiling(s, t) = Least { missed(a, s) : a moves s, D_a < t, a is not done in P by D_a }
level_P(s, t) = Most( floor(s, t), Least(L_s(t), ceiling(s, t)) )
```

`Least` is the kernel's minimum (SPEC §7), and `Most` is the maximum. `∅` is the identity of
both, as it is for `Least` today. In words: doing an action raises each situation it moves to
at least its done level, from the day it is done. Missing a deadline holds each situation the
action moves at or below its missed level, from the deadline on, unless a done action raises it.
A situation that no action moves reads its course in every plan.

**The value of a plan** is unchanged: the weighted power mean, at exponent 0.5, of the readings
of the root now and at 1, 2, 4, 8, 16 and 32 days, the day `d` weighing `0.1^(d/32)`
(`prodrome_fpl::plan::Objective::value`, `HORIZON`, `PLAN_EXPONENT`). Each reference to a
situation reads `level_P(s, t)`, and each layer of the kernel reads as SPEC §7 defines it.

**The price of an action** `x` under the plan `P` is the ratio of two values:

```
price(x) = value(P with x left as it is in P) / value(P with x done now)
```

A low price means that doing `x` gains much: `x` is urgent. Section 4 says why the base is the
plan as it is and not "every other action done", which the kernel uses today.

**The laws.** Each is stated over generated trees, situations, actions and plans. A number in
brackets is the kernel's law that the new law extends.

1. **The todo tree is an instance.** Read a store of todos as follows. Each todo is a situation.
   A done todo's course is `Open(Flat(1))`, and a live todo's course is its own course. Each
   live todo is also an action that moves itself, with the done level 1. A todo with a deadline moves itself with the missed level 1, so its
   ceiling is the identity, and its course already holds the missed reading. Then every reading,
   value and price (against "every other done") equals what the kernel gives today, bit for bit.
   (Laws 146 to 154 and 157 keep their tests, with their numbers.)
2. **Doing never lowers a level.** Adding to `P` an action done at a day where it is not past
   its deadline never lowers `level_P(s, t)`, for any `s` and `t`. So it never lowers the value
   of a tree with no situation under the gate of a `Gate` [147].
3. **Late changes nothing.** Doing an action after its deadline changes no level [148].
4. **The order of the actions does not matter.** `level_P(s, t)` is a function of the set of
   pairs (action, day). `Most` and `Least` are commutative, associative and idempotent.
5. **No move, no price.** An action that moves no situation that the tree names has the price 1
   against either base.
6. **The bounds.** Where doing never lowers the value, a price against the plan lies in
   `[value(P), 1]`, because `value(P with x done) ≤ 1` [149, 150].
7. **A miss is a ceiling.** An action that is not done by its deadline holds each situation it
   moves at or below its missed level at every instant after the deadline, unless the done
   level of another action raises it.

## 2. (a) A situation in the store

A situation is an entity of the todo store. The decision `recordisapp` puts the record's
vocabulary in this repository, so a situation needs no new stored shape. It needs one new name
in `decoration::KINDS`.

| Fact | Event that holds it | Already shipped |
|---|---|---|
| It exists, with its id | `Created(id, at, actor, text, note)` | yes |
| Its title, and that it is a situation | `Authored` record of kind `situation`; `body` is the title | the kind name is new |
| Its level, with the time and the reason | the record's `spec` = `Flat(level)` and its `rationale`, written by `authoring::update_todo`, as a reprice writes them today | yes |
| The component it sits in | the component's `Mean` names it, with an offset on its edge (section 5) | yes |
| It no longer matters | `Cancelled`: it reads 1 from then (SPEC §7.2), and a report names it, as for every cancelled upstream | yes |

**What the fold gives.** The situation's spec register gives its course: `flatten` derives one
`Piecewise` of its levels over time, each piece at its `at`, and the link reads it (SPEC §6.4,
§7.2). A level set is a revision of one register, so the frontier decides which write it
supersedes. Two concurrent level sets are a conflict that the page shows whole, and the
conflict reads as its `Least`, the most urgent world. No clock picks a winner (`ordercausal`).
The record's `rationale` at each revision is the reason, and the todo history shows each change
as before and after, with its actor and time.

**A judged level** is set by a person or drafted by the secretary, against the anchors of the
scale (section 6). **A measured level** is read from stored readings. The store already holds
one kind of reading: the lifecycle events of its own todos. A situation whose term reads them is
measured, with no new event. For example, a situation "every task of the migration is done"
has the term `Mean([After(item, …, Flat(1), pending: Flat(0)), …])`: each item reads 0 until it
is completed and 1 after. A release's own term takes the same form (stage S-rel), but a release
is an action, not a situation (below). No move may name a measured situation (section 3). A reading from outside the store (a count of unanswered mail) would be a
level that a measuring actor writes, like any other level. No measure of that kind is needed for
this change, so none is built (open question 3).

**The types.** The app reads the role of an entity once, at the edge, in one total function:

```rust
/// What an entity of a todo store is, read from its record's kind and its term in force.
enum Role {
    /// A fact with a level: the record's kind is `situation`, whatever its term.
    Situation,
    /// It holds situations and components: any other kind, whose term is a group
    /// (`groups::Groups`, which reads `Group::of_term`).
    Component,
    /// Everything else: a todo.
    Action,
}
```

`Role::of` asks the kind first and the term second, so each entity has exactly one role.
**A release is an action.** After stage S-rel, its term is `Mean([After(item, …), …])`.
`Group::of_term` (`todo/src/group.rs`) reads a `Mean` as a group only where each member is a
`Ref`, or an `Offset` of a `Ref`. An `After` is neither, so a release is no component. Its
record kind is `todo`, so it is no situation. It is an action with no effects. It "moves no
situation", and it stands in that section of the list (section 7), like any todo without moves.
Its term stays its own reading, which the version reads. No plan reads it.

`Level` is a number in `[0, 1]`, refused outside it by its smart constructor, as `mk_flat`
refuses one. The verb that sets a level writes `Flat(level)`. A situation's term can be any
closed term that the reader reads (the measured form above). Only a person writes a form other
than `Flat`, with `todo update --term`.

## 3. (b) A todo's effects in the store

The effects of a todo are one register of that todo: one new event kind of the todo schema.
They hold numbers on edges from the action to situations, so no existing field can hold them.
The decision `prodromechain` says that the fields of a shipped kind are frozen and that the
schema grows by new kinds. The kind names no concept of this repository, so it belongs in the
Prodrome's `prodrome-todo`, beside `SpecRevised`:

```rust
/// `EffectsRevised(todo, at, actor, effects, note)`: what doing the todo does, from `at`.
pub struct EffectsRevised {
    pub todo: TodoId,
    pub at: Datetime,
    pub actor: Actor,
    pub effects: Effects,
    pub note: String,
}

/// The situations a todo moves, and its deadline where it has one.
pub enum Effects {
    /// No deadline: for each situation, its level once the todo is done.
    Open(BTreeMap<TodoId, Level>),
    /// A deadline: for each situation, its level once the todo is done by the deadline, and
    /// its level once the deadline has passed with the todo not done.
    Due { deadline: Datetime, moves: BTreeMap<TodoId, Outcome> },
}

/// `mk_outcome` refuses `missed > done`.
pub struct Outcome { done: Level, missed: Level }
```

The type holds each rule of the brief. A map gives each situation at most one move from one
todo. A missed level exists only where a deadline does. The deadline moves out of the todo's
spec into this register, so the date and the levels that depend on it are one fact with one
owner (`oneowner`).

- **A move names a judged situation.** A move may name only a situation whose term in force is
  a `Flat`. The `--moves` door and the `Moves` act refuse a situation with any other term, such
  as a measured `Mean([After(…)])`. A measured situation changes by its readings, and a
  `Flat` written over it would erase the measure. A term revised to a non-`Flat` after a move
  was written leaves a stale move. `verify` names it, and done writes no level over it (below).
- **Add, change, remove.** Each is a new `EffectsRevised` with the whole map, written over the
  register's heads, as `members::recompose` writes a group's term over its members. An empty
  map says that the todo moves nothing. `Due` with an empty map is a dated todo that moves
  nothing. A register that was never written reads as an empty `Open`.
- **The fold** gives the register's frontier, as for every register (`prodrome_core::fold`). One
  candidate is the effects in force. Two or more are a conflict, which the page shows whole. It
  prices as its most urgent world: the least of the action's prices under each candidate.
- **Done.** The completion act writes, in the same act, one level for each situation that the
  todo moves and whose level the done level raises. Each level rests on that situation's heads
  and gives the reason `done: todo:<chain>/<id>`. This is `authoring`'s completion builder, so
  the CLI, the tab's worker and a tapped card write the same events. Callers differ only in the
  actor. The level is written, not derived in the fold, because a level derived from another
  entity's completion would be ordered against the owner's level sets by `at`. That breaks
  `ordercausal`. A written level supersedes by ancestry, and an owner's correction is the next
  write. Four cases write no level:
  - a situation whose term in force is not a `Flat`: the door refuses such a move, so only a
    stale move reaches here, and `verify` names it;
  - a situation whose register holds a conflict: the page shows the done effect beside the
    conflict, and the next write settles it;
  - a todo with a deadline, completed after the deadline (law 3);
  - a situation that a measure writes: the next reading supersedes any level (open question 3).
- **Dropped.** `Cancelled` writes no level. The action leaves the plan with its effects.
- **Missed.** Nothing is written when a deadline passes, because nobody acts. While the todo is
  open, the plan reads its missed levels as ceilings (law 7). The todo has no price after its
  deadline (law 3), and the list keeps it as a missed row, as today (`listed::Urgency::Missed`).
  A person completes it late or cancels it, and either act removes the ceiling.
- **Reopened** writes nothing. The todo is in the plan again.

## 4. (c) The price

The value function is the kernel's `Objective::value`. Only the reading of a reference changes,
as section 1 states. **Several effects of one todo** combine through the tree: the done plan
raises each situation that the todo moves, and the components' means compose the raised
levels. There is no second rule. **Several todos on one situation** combine by `Most` and
`Least` (law 4). **A deadline** enters twice. It gates when the action can be done (law 3), and
after it the missed levels cap the situations of a plan that does not do the action (law 7).
**A todo with no effect** has no derived price. The list and the page say "moves no situation"
where the number stands (section 7).

**The base: the plan as it is.** The kernel prices against "every other todo done". In the todo
tree each leaf was its own situation, so that base measured each todo's own importance. With
moves, two actions can be substitutes: each raises the same situation. Against "every other
done", each substitute finds its situation already raised by the other, and both get the price
1. Neither would surface. Against the plan as it is, each gets the gain of doing it next, and
once one is done the other's price rises to 1. The planning question is "which action raises
the value", so the app prices against the plan. The kernel's base stays for the todo tree
(law 1). A plan that holds no done day for anything is the empty plan, so a price is
`value(∅) / value({x: 0})`.

**A worked example.** It uses the kernel's numbers: a weighted power mean, each member clamped
to at least 0.001, and the seven days at exponent 0.5. The root is "all of" (−4) over two
components:

- `system` (offset 0, "all of"): `backlog` "the backlog of unanswered mail is small", level 0.5,
  and `gate` "the nightly gate is green", level 0.8.
- `paperwork` (offset 0.5, so it matters less): `filing` "the yearly filing is in", level 0.6.

| todo | moves | price against the plan | rank | price against every other done |
|---|---|---|---|---|
| `a` | `backlog` → 0.9 | 0.80561 | 1 | 0.80608 |
| `b` | `backlog` → 0.6, `gate` → 1.0 | 0.88553 | 2 | 0.93319 |
| `f` | due in 4 days: `filing` → 1.0, missed 0.1 | 0.94011 | 3 | 0.83193 |
| `n` | nothing | moves no situation | | |

The empty plan reads 0.64352 on days 0 to 4 and 0.56130 on days 8 to 32, where the missed
`filing` holds `paperwork` at `0.5 + 0.5 × 0.1 = 0.55`. Its value is 0.62526.

- The price of `f` falls as its deadline nears, because more of the seven days fall after it.
  With the deadline in 30, 10, 4 and 1 days it is 0.96473, 0.95583, 0.94011 and 0.89564.
- After `b` is done, `a` is 0.87527 and `f` 0.90334.
- Add `a2`, a copy of `a`. Against every other done, `a` and `a2` both get the price 1.00000.
  Against the plan, each gets 0.80561. This case decides the base.
- The strictness of "all of" works as before: under −4 the worst member decides, so a move of
  the worst situation gains most. That is why `a` ranks before `f`. The plan value does not
  know how long a todo takes, so a todo due soon ranks by what its miss costs, not by its date
  (the design note's §10.8, "Durations").

A scratch program computed these numbers with the formulas of section 1. The library stage that
adds the base (stage P1, section 8) pins them as a test, as `plan_laws` pins the design note's
worked example today.

## 5. (d) What a group is now

A **component** is a group: a todo whose spec in force is a `Mean` over references, read by
`groups::Groups` (`reading/src/groups/set.rs`). Its members are situations and sub-components,
each with an offset on its edge in `[0, 1]`, as today. A component can be any depth. The root
is the one component that no component names (`groups::Root::One`). Nothing about a group's
stored shape changes. What changes is what a member may be.

- **Todos attach by their effects.** A todo is under each component whose tree reaches a
  situation that it moves. "Under" is derived from content (`EffectsRevised`), never stored.
- **Today's member edges to todos are deleted** by new writes, never by rewriting history (the
  data step, section 8). Until then, a reference in a component to a todo reads `∅`, because the
  objective holds situations only. The kernel already reads `∅` for a reference to a key that the
  objective does not hold, so this adds no rule. `todo update --members` refuses an action as a
  new member, and `verify` names a component that still names one.
- **`--members +s,-t` and `--offset d`** stay, for situations and sub-components. **`--mean p`**
  stays: it makes a todo a component with the exponent `p`. Neither verb changes its code.
  Only the door that `members::recompose` calls refuses an action.
- **`todo add --parent <component>`** for a todo goes in stage S4, with its message: "a todo
  attaches by its effects: `--moves`". The same mechanism declares a situation inside its
  component in one act: `situation add <id> --component <c>` calls the builder with a parent.
- **A component's reading** is the value of the tree below it (`groups::Plan::reading`). A
  component's price is the price of the actions that move a situation below it, together
  (`price_of` over that set). The page does not show it (section 7).
- **The rule in words** (`group::Group`'s words, "all of", "matters little: cannot pull the
  group below 0.8") reads as before, with situations as members.

## 6. (e) Who writes levels and effects

The secretary drafts and the owner corrects. Only the owner's tap performs a card
(`secretaryproposes`, `triagecards`).

**The operator's verbs** (`app/cli/src/commands/`, organised by verb):

| Verb | Writes | Stage |
|---|---|---|
| `situation add <id> --body <title> --component <c> --level <l> --why <reason>` | `Created`, the `situation` record, the component's member edge, in one act | S2 |
| `situation set <id> <l> --why <reason>` | a level: the record's `spec` and `rationale` | S2 |
| `todo update <id> --moves +s=0.9,+t=0.9/0.2,-u` and `--due <day>` / `--due none` | one `EffectsRevised` with the whole new map; `a/b` is done/missed and needs a deadline | S3 |
| `todo done <id>` | also the levels of section 3, "Done" | S4 |
| `todo add --priority`, `--deadline`, `--parent <component>` | removed: a todo has no price term, its date is `--due`, and it attaches by `--moves` | S4 |
| `todos open` | each row: its price, or "moves no situation", and its moves (`backlog 0.5 → 0.9`) | S4 |
| `todos open --grouped` | components, their situations with level, actor and time, and the todos that move each | S5 |

**The secretary's tools** (`app/secretary/src/secretary/surface.rs`, snapshot
`secretary-surface.json`):

- **Reads.** `context` lists the components and their situations, each with its level and its
  last reason. Categoriesgone stage 5 makes `context` list the groups in the place of the
  category vocabulary. This extends that list inside the same budget, so no new read verb is
  added. `list_open_todos` prints each todo's moves and price.
- **Cards** (`propose_changes`, acts in `app/inbox/src/secretary/changes.rs`, pinned by
  `acts.golden`):
  - `Reprice` stays, and becomes how a level is set. On a situation it writes `Flat(level)` with
    the card's reason. On a todo it is refused from stage S4, because a todo has no price term.
    Old cards still read.
  - `Situation { situation, title, component, level, why }` is new. It declares a situation, in
    one act with its edge.
  - `Moves { todo, effects, why }` is new. It writes one `EffectsRevised`. Its door is the one
    that `--moves` uses, so it refuses a situation whose term in force is not a `Flat`. An `Add` card can carry
    the `Moves` of the todo that it adds, because a card holds several acts. So a new todo is
    not left without a price.
  - `why` and `sources` stay required (`proposalreasons`). A level that a mail evidences cites
    the mail.
- **The daily sweep** (`opensweep`) gains one kind of proposal: a level whose evidence is in the
  mail since the level's last write, as a `Reprice` card on the situation.

**The triage agent** (`app/secretary/src/agent/surface.rs`, snapshot `mcp-surface.json`) can
attach `Moves` to a todo that it adds, over situations that exist. It declares no situation
and sets no level. Those are judgments about the whole state, and the secretary makes them
(open question 4).

**What changes in existing tools.** `todo_add` and `propose_changes` lose `priority` and
`deadline`. The date moves into `Moves`. The stored acts keep the fields, as categoriesgone keeps
`category`. A new card writes them empty, and performing a card does not read them. The prompts
(`OPERATOR.md`, `SECRETARY.md`, `scripts/hourly-triage.sh`) restate the anchors of the scale as
levels. A situation's level is the anchor of the state it describes. For example, the missed
level of a government filing is 0.35 to 0.45, and a habit's situation sits at 0.70 to 0.85. A
price is no anchor, because it orders the rows of one store (the objectives plan's "Limits").

## 7. (g) The Todos page

The page draws the store's tree from the root. Each **section** is a member of the root, in the
order of the root's edges, as categoriesgone's stage 1 draws it. Inside a section:

- **its situations**, in the order of its edges, each one row: the title, the level as a pie
  and a number (`fulfilmentgradient`), and on opening, its last reason, actor and time, with a
  sheet that sets the level;
- **under each situation, the todos that move it**, by price, each row showing its price and
  the move (`0.5 → 0.9`, and `missed 0.1` where it has a deadline);
- **a sub-component** is a sub-heading with its reading, as a subgroup is today.

**A todo appears under each situation that it moves**, so it can appear in several sections.
The tree already places a node once for each route to it (`tree::Paths`). The section's reader
must see every todo that moves its value, and "first" would depend on the order of edges. The
last section, **"Moves no situation"**, holds the open todos with no effect, by date. It is the
place where the secretary's drafts are owed. A situation that no component reaches is listed
there too, with its level, as "not in the objective".

**What the owner sees on the phone, stage by stage** (section 8 gives the stages):

- **P1 to P3, S1.** Nothing.
- **S2.** A situation that the operator declares shows as a row with its level and no price,
  marked "situation", in the section of its component. Prices do not move, because the old
  reading counts no situation.
- **S3.** A todo's page shows its moves. Nothing else changes.
- **S-rel.** A release reads the same number. On the roadmap a release is no longer a group,
  so it is no longer a heading. It is a row in "Not attached", and from S5 on it is a row in
  "Moves no situation". Where an objective reached tasks through a release, the old reading
  now prices the release as one leaf, so those tasks' prices move until S4 replaces that
  reading. The maintainer reads `todos open` on the scratch copy before and after. The owner's
  store holds no release, so nothing changes there.
- **S7.** The secretary's cards can declare situations, set levels and give todos their moves.
  The owner taps them. Nothing on the list changes yet: situations are rows with levels, and
  prices are still the old ones.
- **S4.** Prices move. Each section holds its situations with their levels. All todos stand in
  one last section, "Todos", by their new price, with their moves on each row and "moves no
  situation" in place of a number where they have none. A todo's edit sheet loses its priority
  field, and its date is the date of its moves.
- **The data step's second half.** Nothing: it removes edges that already read `∅`.
- **S5.** Each todo moves under the situations it moves, in every section it reaches. The last
  section is "Moves no situation".
- **S6.** The owner sets a level from the phone, and edits a todo's moves from its edit sheet:
  a situation picker, a done level, and a missed level once a date is set.

## 8. (f) The library, the migration and the stages

### What the library has, and what it needs

- **`prodrome_fpl::plan`** (`fpl/src/plan.rs`, `course.rs`): `Objective` reads a `Ref` leaf as a
  todo (`Todos`, `Todo::Done | Live(Course)`). It prices against "every other done"
  (`price_of`). It needs the reading of section 1 and the base as data.
- **`prodrome_reading::groups`** (`reading/src/groups.rs`): `Plan::read` builds the tree from the
  root, the courses from a fold, and the prices of the open leaves. `Groups`, `groups_of` and
  `Root` serve unchanged. It needs to read actions from the effects registers.
- **`prodrome_todo`**: no effects kind. It needs `EffectsRevised` (section 3).
- **The term language** needs nothing: `Flat`, `Piecewise`, `Mean`, `Offset`, `After` and `Least`
  hold every situation, level and component. No new constructor is added. `Most` is the
  maximum in the plan reading, not a term constructor.

### The stages

Each stage merges alone and leaves the app working. A stage that replaces a path removes the old
one. Each is a series of commits, one logical change per commit. Each fits a session whose
reading set is 25k tokens: the files named, and the public interface of what they call.

**P1 (Prodrome): the plan over situations and actions.** In `plan`: `Situations` (key →
`Course`), `Actions` (key → `Action`, which is `Open(moves)` or `Due { deadline, moves }`: the
kernel's form of section 3's `Effects`, with an `Instant` and a `Level`, which P3 reads the
stored form into), the reading of section 1, and `Against`
(`EveryOtherDone | ThePlan`) as an argument of `price_of`. `Todos` and `Todo` go. A function
`leaves(todos)` gives the instance of law 1, and `groups::Plan::read` calls it, so the reading
crate's behaviour does not change. Files: `fpl/src/plan.rs`, `fpl/src/course.rs`,
`reading/src/groups.rs`, `core/tests/all/plan_laws.rs`, `SPEC.md` (§7.6, §9), `docs/design-plan-value.md`
(a section 12 that states section 1 of this plan), `CHANGELOG.md`. Proof: laws 146 to 154 and
157 pass with their numbers through the instance. Laws 2 to 7 are added. The worked example of
section 4 is pinned as `plan_laws::the_worked_example_of_situations`.

**P2 (Prodrome): the effects register.** `EffectsRevised`, `Effects`, `Outcome`, `Level`, their
literal print, and the register's fold. `view::Entry` gives the effects in force, or the
candidates of a conflict. Files: `todo/src/event.rs`, `todo/src/todo/registers.rs`,
`reading/src/view.rs`, `SPEC.md` (§4, §6), new conformance vectors (the existing ones stay
frozen), `core/tests/all/registers.rs`, `fold_laws.rs`. Proof: the fold laws over runs of acts
with the new kind, run at 20,000 cases (`lawsat20000`), and a print–parse round trip of every
`Effects`.

**P3 (Prodrome): the reading prices actions by their effects.** `groups::Plan::read` takes
`Moves` and the base. `Moves::Own` is the todo tree: each open leaf moves itself.
`Moves::Stated(situations)` takes the set of keys that are situations, because the record's kind
is the application's. A leaf in the set is a situation, with its linked function as its course.
Any other leaf reads `∅`. The actions are the open todos outside the set, with their effects in
force. A conflict prices as the least price over its candidates. Files: `reading/src/groups.rs`,
`core/tests/all/plan_groups.rs`. Proof: the existing `plan_groups` tests under `Own`, and one law:
under `Stated`, the price of each open action equals `price_of` over the store's tree with the
effects in force.

**S1: the pin.** Every `rev` in `app/Cargo.toml`, `app/Cargo.lock` and `flake.nix` moves to P3.
`suzatary_plan::objectives` builds its kernel input with the instance `leaves` in the place of
`Todos`, and prices against `Against::EveryOtherDone`. Proof: `suzatary verify --pins` on every
pinned chain, `app/plan/tests/objectives.rs` unchanged, and the gate's tree half. No price moves.

**S2: the situation.** `situation` in `decoration::KINDS`. `Role::of`. The verbs `situation add`
and `situation set` through `authored`. The readers draw a situation as a row with its level,
the mark "situation" and no price: `listed` (`todos open`), the box's tree (`view::tree`), the
tab's grower (`wasm::grow`), the list page. `suzatary_plan::objectives` leaves every situation
out of its kernel input, so a component that names one reads `∅` for it and no price moves. So
the data step can attach situations before the switch. Files: `app/record/src/decoration/mod.rs`,
`app/plan/src/objectives.rs`,
`app/cli/src/commands/situation.rs` (new), `app/api/src/authored.rs`, `app/plan/src/listed.rs`,
`app/todo/src/view.rs`, `app/wasm/src/grow.rs`, `app/pages/src/todos.rs`. Proof: authoring
tests, `app/cli/tests/todos.rs` with a declared situation, `app/plan/tests/objectives.rs` with a
situation under a component (every price as before), and the law of
`app/pages/tests/laws/todos.rs` that a situation is never a priced row.

**S3: effects.** `todo update --moves` and `--due`. `todo show` and the todo page print the
moves. Nothing prices by them yet. The builder's door refuses a move whose situation's term in
force is not a `Flat` (section 3), and `verify` names a stale one. Files: `app/cli/src/commands/todo.rs`,
`app/todo/src/authoring.rs` (one builder of an `EffectsRevised`), `app/api/src/authored.rs`,
`app/pages/src/todo.rs`, `app/cli/src/commands/verify.rs`. Proof: a CLI test that writes,
changes and removes a move and reads the register back, a test that `--moves` onto a situation
with an `After` term is refused, and `verify` on a store that holds the kind and a stale move.

**S-rel: a release reads its items' completions.** `release items` writes the release's term
as `Mean([After(item, …, Flat(1), pending: Flat(0)), …])`, a measured form that reads the
items' lifecycle and not their terms. Without this stage, a todo added after S4 has no term, so
it would read `∅` in the release, which a mean passes over. `train.sh`'s version reading does
not change: it reads the release's term. The maintainer runs `release items` again for each
open release. Files: `app/cli/src/commands/release.rs`, `app/release/src/release.rs`, their
tests. Proof: the release tests, the version that `train.sh release` reads, unchanged on the
roadmap's scratch copy, and a test that a release in the new form reads as `Role::Action`:
`Group::of_term` gives no group for it (section 2).

**S7: the agents.** It must wait until categoriesgone stage 5 has merged, which edits the same
files. It holds the acts `Situation` and `Moves`, `Reprice` on a situation, `context` and
`list_open_todos`, the triage agent's `Moves`, and the prompts. It comes before S4, so that the
secretary can draft the owner's store before prices move. Proof: the snapshots `mcp-surface.json`
and `secretary-surface.json`, `app/secretary/tests/calls.rs` with `calls.txt`,
`app/inbox/tests/act_literal.rs` with `acts.golden` (the old acts still read),
`app/secretary/tests/triage_cards.rs`.

**The data step, first half** (after S3, S-rel and S7; section "The data step" below).

**S4: the switch.** The app prices with `Moves::Stated` (the keys whose `Role` is `Situation`)
and `Against::ThePlan`. Each step names
the old path it removes:
1. `suzatary_plan::objectives` is deleted. `listed` and `/api/<chain>/prices` read
   `groups::Plan` directly. This also ends the second root reading that categoriesgone's "Next
   stages" names. `Urgency::Own` goes, because no todo is ordered by its own term. Rows with no
   effect print "moves no situation".
2. The completion builder writes the done levels (section 3), over a `Flat` term only, and
   none in the four cases that section 3 lists. The `Moves` act's door (S7) refuses a
   non-`Flat` situation, as `--moves` does. The tab's worker compiles the same builder, so
   `signatures::CLIENT_MIN` moves.
3. `--priority`, `--deadline` and `--parent <component>` go from `todo add` and `todo update`.
   The edit sheet's priority field goes. Its date field writes `--due`. `Stated::of`,
   `plan::translate`'s callers and `migrate-plan-value` go, because they translate a todo's
   price term. `migrate-objectives` goes, because nothing reads `objectives.toml`.
4. The page's last section is renamed "Todos" and ordered by price (section 7).

Files: `app/plan/src/{objectives,listed,plan_value}.rs`, `app/api/src/routes.rs` (`prices`),
`app/todo/src/authoring.rs`, `app/todo/src/members.rs` (the door), `app/cli/src/commands/{todo,todos}.rs`,
`app/cli/src/commands/migrate_{objectives,plan_value}.rs` (deleted), `app/pages/src/{todo,todos,form}.rs`,
`app/wasm/src/spelled.rs`. This is the largest stage. Its commits split at the four steps, and
each builds and passes on its own. Proof: `app/plan/tests/objectives.rs` becomes
`app/plan/tests/situations.rs`, a store of section 4's example priced through the CLI, to the
fifth digit. Also: the pins `app/cli/tests/pins/*.pin`, `app/cli/tests/todos.rs`, the proptest in
`app/wasm/src/spelled.rs` (the tab and the box write the same events for a completion that
writes levels, at 20,000 cases), and `suzatary verify --pins`. `verify --pins` names every
pinned price that moves, and the maintainer records them again.

**The data step, second half** (after the deploy of S4).

**S5: the page by situations.** `tree::Segment::Situation`, the box's `view::tree` and
`/api/<chain>/tree`, the wire's `TreeNode::Situation`, the tab's grower, and the list page
(section 7). Files: `app/base/src/tree.rs`, `app/todo/src/view.rs`, `app/todo/src/wire/todo.rs`,
`app/api/src/routes.rs`, `app/wasm/src/grow.rs`, `app/pages/src/todos.rs`, `scripts/wire.sh`'s
output. Proof: the monoid laws in `app/base/src/tree.rs`, `app/todo/tests/tree.rs` (a household
with a root, two components, a shared situation, a todo that moves two situations and a todo
with none), `app/pages/tests/laws/todos.rs`, `app/pages/tests/rehearsal/todos.json`, and
`web/e2e/list.test.ts`, which compares the page's tree with the route's.

**S6: the phone's writers.** The tab's acts for a level and for moves, over the builders of S2
and S3. The situation's sheet. The todo's edit sheet for moves. Files: `app/wasm/src/spelled.rs`,
`app/pages/src/{todo,todos,todoparts,form}.rs`, the worker's TypeScript that sends the acts.
Proof: a scene in `web/e2e/writes.test.ts` that sets a level and gives a todo a move, then finds
both after a reload, and the `spelled.rs` proptest extended to both acts.

The order: P1, P2, P3, S1, S2, S3, S-rel, S7, the data step's first half, S4, the data step's
second half, S5, S6. S2, S3 and S-rel are independent of each other after S1.

### The data step

Both stores have one root. The step adds data and never rewrites history. A component's old
members stay in its history, and a todo's old price term stays in its records, which nothing
prices from S4 on. The operator runs each half on a scratch copy of the data tree first, then on
the store. The owner reads `todos open --chain life` before and after on the scratch copy.

**First half** (with S3, S-rel and S7 deployed; nothing the owner sees moves):

1. For each component, declare its situations with their levels, inside it: `situation add
   --component`, or the secretary's `Situation` cards on the owner's store. The old reading
   counts no situation (S2), so no price moves.
2. For each open todo, write its moves: `todo update --moves`, or `Moves` cards. A todo whose
   term states a deadline gets that deadline in `--due`. `todos open --json` lists every dated
   todo, and the step ends when each has a `Due`. A todo that moves nothing gets no write.
3. On the roadmap, run `release items` again for each open release (S-rel).

**Second half** (after the deploy of S4): for each component, one write that detaches its
todos, `todo update <c> --members -t1,-t2`. From S4 on, an edge to a todo reads `∅` (section 5),
so this changes no price. It removes what `verify` names. Nothing waits on it.

What the step needs: the S2 and S3 verbs, the secretary's acts, and the existing `--members`.
It adds no migration verb, because which situations a store has is a judgment, not a function of
its data.

### What is deleted, by the end

Todo terms as leaves, and member edges from a component to a todo (data, by new writes).
`suzatary_plan::objectives`, with its own root reading and its `Conj` reading. `Urgency::Own`.
`plan::Todos` and `plan::Todo` in the Prodrome, replaced by the instance `leaves`. A todo's
priority (`--priority`, the edit sheet's field, `Price` in the agents' schemas). The deadline in
a todo's term (`--deadline`, `Stated::of`, the translation and `migrate-plan-value`).
`migrate-objectives`. `--parent <component>` for a todo.

**What is not deleted.** `groups::Groups`, `--members`, `--offset`, `--mean`, `Group`'s words, the
waits (a blocker is raised to the price of what waits on it, as today), the "missed" row, and the
kernel's term language.

### Where the generic pieces live

The plan reading over situations and actions (P1), the effects register (P2) and the reading by
effects (P3) name no concept of this repository, so they belong in the Prodrome. `Role`, the
`situation` kind, the verbs, the cards and the page are this repository's.

## 9. Open questions

1. **A recurring todo.** A todo whose term is a `Recur` or a `Periodic` has no place in this
   model. Its term described its own state (time since the last pass), and moves describe a
   situation. *Recommendation:* the recurring term moves to a measured situation (`Recur` over
   the action's `Tended` events: "the plants are watered"), and the action moves it with the done
   level 1. The plan reads the done level as a floor for 32 days, which overstates a habit. The
   library's stage 3, "recurrence as occurrences" (design note §8), removes that error. Do the
   simple move in the data step, and leave occurrences to that stage.
2. **A todo with subtodos.** Today a parent's term composes its own part and its subtodos'.
   An action has no term, so that composition goes. *Recommendation:* each subtodo becomes a
   todo with its own moves. The order between them is a `waitingOn` blocker, which exists. The
   checklist (`Record.subtodos`) stays for steps that need no moves of their own. The data step
   lists the parents, and the owner decides each one.
3. **Readings from outside the store** (a count of unanswered mail). *Recommendation:* build
   none in this change. When the first one is needed, it is a box job that writes levels as its
   own actor. The page shows "measured" for that actor. Which situation it writes is part of the
   job's declaration in the instance file, as a connection's account is. Completion then writes
   no level on that situation (section 3).
4. **May the triage agent declare situations?** *Recommendation:* no. It attaches `Moves` to the
   todos that it adds, over situations that exist. A new situation is a judgment about the
   owner's state, so the secretary proposes it, with the evidence.
5. **May a situation sit in several components?** The group mechanism allows it, and the value
   then counts the situation in each. *Recommendation:* allow it, and add no rule. A situation
   that serves two components is two facts only when the owner says so.
6. **May a move lower a situation?** (a todo that spends one thing to fix another). The floor
   rule ignores a done level below the current level, and laws 2 and 6 depend on that.
   *Recommendation:* not in this change. Where it is needed, it is a later kind of move, and the
   laws that it breaks are stated with it, as the design note states the case of `Gate`.
