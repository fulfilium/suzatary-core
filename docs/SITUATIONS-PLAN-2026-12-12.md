# Situations: price a todo by the situations it moves

**The form of a move has changed since this plan.** A todo's link to a goal is now the part of the
goal's shortfall that the todo closes, `Closes(share)`, and with a deadline the level if it is
missed. The Prodrome's SPEC §7.6 defines it. Nothing in the app states a cost or a likelihood, and
finishing a todo writes no level (sections 1, 3, 4 and 6 below describe the form before it).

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
- **An action** `a` has a set of **moves**. Each move names one situation `s` and gives a
  **bound** and a **likelihood** `p(a, s)` in `(0, 1]`. The bound is `AtLeast(done(a, s))`, a
  gain: doing `a` holds `s` at or above the level. Or it is `AtMost(done(a, s))`, a cost: doing
  `a` holds `s` at or below the level. "`a` raises `s`" and "`a` lowers `s`" name the two. An
  action with a deadline `D_a` also gives a level `missed(a, s)` for each move. For a gain,
  `missed(a, s) ≤ done(a, s)`. For a cost, the two levels have no order (section 3).
- **A plan** `P` maps some actions to a day after now: the day on which the action is done.
  "`a` is done in `P` by `t`" means `P(a) = k`, `now + k ≤ t`, and `now + k ≤ D_a` where `a`
  has a deadline. An action done after its deadline is not done for any reading.
- **A world** `ω` says, for each move of each action, whether the move holds. A move that
  holds gives its bound. A move that fails reads as if its action were not done: the situation
  keeps the course that the plan without that action gives it, its missed level included.

**The level of a situation under a plan, in a world.** At the instant `t`:

```
floor(s, t)   = Most  { done(a, s)   : a raises s, a is done in P by t, the move holds in ω }
ceiling(s, t) = Least ( { done(a, s)   : a lowers s, a is done in P by t, the move holds in ω }
                      ∪ { missed(a, s) : a moves s, D_a < t,
                                         a is not done in P by D_a or the move fails in ω } )
level_P(s, t) = Most( floor(s, t), Least(L_s(t), ceiling(s, t)) )
```

`Least` is the kernel's minimum (SPEC §7), and `Most` is the maximum. `∅` is the identity of
both, as it is for `Least` today. In words: doing an action raises each situation it raises to
at least its done level, from the day it is done. Doing an action holds each situation it
lowers at or below its done level, from the day it is done. Missing a deadline holds each
situation the action moves at or below its missed level, from the deadline on. A floor wins
over every cap: a cost and a miss both join the ceiling, and a done gain lifts the level above
the ceiling. A situation that no action moves reads its course in every plan and world.

The shape of `level_P` does not change. A cost is one more member of the ceiling's `Least`, as
a miss is today, and the floor takes gains only. Moves do not add: two moves
of one situation compose by `Most` and `Least`, never by a sum. A gain and a cost of one
situation in one plan read as the gain, because a floor wins, as it wins over a miss today.
That is a stated limit of the lattice: a plan that both pays from a situation and refills it
reads the refill.

**The worlds and their weights.** The moves of one action fail together, because a move
usually fails when its action fails. So each action has one draw `u_a`, uniform on `[0, 1)`,
and its move to `s` holds when `u_a < p(a, s)`. A move with a lower likelihood holds only in
worlds where each move of the same action with a higher likelihood holds. Let
`q_1 > … > q_k` be the distinct likelihoods of `a`'s moves, with `q_0 = 1` and `q_{k+1} = 0`.
The action has `k + 1` worlds, nested: world `j` holds the moves whose likelihood is at least
`q_j`, with the weight `q_j − q_{j+1}`. World 0 holds no move, so it is the plan without `a`.
A world of weight 0 is not read. An action whose moves share one likelihood `p` has two worlds:
the plan with it done, weight `p`, and the plan without it, weight `1 − p`. Actions draw
independently, so the weight of a world of several actions is the product of theirs. The full
mix of a plan, `value̅(P)`, is the sum over its worlds of the weight times the value in that
world.

**The value of a plan in a world** is unchanged: the weighted power mean, at exponent 0.5, of the
readings of the root now and at 1, 2, 4, 8, 16 and 32 days, the day `d` weighing `0.1^(d/32)`
(`prodrome_fpl::plan::Objective::value`, `HORIZON`, `PLAN_EXPONENT`). Each reference to a
situation reads `level_P(s, t)` in that world, and each layer of the kernel reads as SPEC §7
defines it. `value_ω(P)` names it, and `value(P)` is the value in the world `⊤` where every
move holds.

**The price of an action** `x` under the plan `P` is the ratio of the value of the plan to the
expected value of doing `x` now:

```
E(x)     = Σ_j  (q_j − q_{j+1}) · value_{ω_j}(P with x done now)
price(x) = value(P with x left as it is in P) / E(x)
```

`ω_j` holds every move of the actions of `P` and the moves of `x` in its world `j`. The mix is
per action: it mixes the worlds of `x` alone. Against a plan whose moves all have the likelihood
1 it equals the full mix, `value̅(P) / value̅(P with x done now)`. Section 4 states its error
against other plans. A low price means that doing `x` gains much: `x` is urgent. A price above
1 means that doing `x` now costs value. Section 4 says why the base is the plan as it is and
not "every other action done", which the kernel uses today.

**The laws.** Each is stated over generated trees, situations, actions, plans, bounds and
likelihoods. A number in brackets is the kernel's law that the new law extends. Laws 2 and 6
are restricted to gains: P1 stated them when every move raised, and they are false for an
action with a cost. Laws 8 to 10 are new.

1. **The todo tree is an instance.** Read a store of todos as follows. Each todo is a situation.
   A done todo's course is `Open(Flat(1))`, and a live todo's course is its own course. Each
   live todo is also an action that moves itself, with the bound `AtLeast(1)` and the
   likelihood 1. A todo with a deadline moves itself with the missed level 1, so its
   ceiling is the identity, and its course already holds the missed reading. Then every reading,
   value and price (against "every other done") equals what the kernel gives today, bit for bit.
   With every likelihood 1, each action has one world of weight 1, the world of weight 0 is not
   read, and `1 · v = v` exactly in floating point, so the mix adds no rounding. (Laws 146 to
   154 and 157 keep their tests, with their numbers.)
2. **Doing a gain never lowers a level.** Adding to `P` an action whose moves all raise, done at
   a day where it is not past its deadline, never lowers `level_P(s, t)`, for any `s`, `t` and
   world. So it never lowers the value of a tree with no situation under the gate of a `Gate`,
   in any world, nor `E(x)` below `value(P)` [147].
3. **Late changes nothing.** Doing an action after its deadline changes no level, in any world,
   for any bound and likelihood [148].
4. **The order of the actions does not matter.** `level_P(s, t)` is a function of the set of
   pairs (action, day) and of the world. `Most` and `Least` are commutative, associative and
   idempotent. The weight of a world is a product over the actions, and an action's worlds
   depend on the set of its moves, not on their order. So `E(x)` and the price are functions of
   the same set.
5. **No move, no price.** An action that moves no situation that the tree names has the price 1
   against either base, for every likelihood: each of its worlds reads the same plan.
6. **The bounds.** Where every move of `x` raises and no situation sits under the gate of a
   `Gate`, a price against the plan lies in `[value(P), 1]` for every likelihood, because
   `value(P) ≤ E(x) ≤ 1` (law 2) [149, 150]. For any action, the price lies in
   `[value(P), 1 / E(x)]` where `E(x) > 0`, because `E(x) ≤ 1` and `value(P) ≤ 1`. It is above
   1 exactly when `E(x) < value(P)`: doing `x` now costs value.
7. **A miss is a ceiling.** An action that is not done by its deadline holds each situation it
   moves at or below its missed level at every instant after the deadline, unless the done
   level of another action raises it. The same holds in every world for a move that fails.
8. **A cost is a cap.** An action done by day `k` holds each situation it lowers, in a world
   where the move holds, at or below its done level at every instant from `now + k` on, unless
   the done level of another action raises it.
9. **Doing moves only what it moves.** Adding `x` to `P` leaves `level_P(s, t)` unchanged, in
   every world, for each situation `s` that `x` does not move.
10. **The likelihood weighs the worlds.** For an action whose moves all raise, over a tree with
    no situation under the gate of a `Gate`, raising the likelihood of one of its moves never
    raises its price: `E(x)` is the mean over `u_x` of the value with the moves that hold at
    `u_x`, and a higher likelihood only adds floors to that set. An action whose moves share one
    likelihood `p` has `E(x) = p · value(P with x done now) + (1 − p) · value(P)`.

## 2. (a) A situation in the store

A situation is an entity of the todo store. The decision `recordisapp` puts the record's
vocabulary in this repository, so a situation needs no new stored shape. It needs one new name
in `decoration::KINDS`.

| Fact | Event that holds it | Already shipped |
|---|---|---|
| It exists, with its id | `Created(id, at, actor, text, note)` | yes |
| Its title, and that it is a situation | `Authored` record of kind `situation`; `body` is the title | the kind name is new |
| Its level, with the time and the reason | the record's `spec` = `Flat(level)` and its `rationale`, written by `situations::set_level` | yes |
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
    /// No deadline: for each situation, its move once the todo is done.
    Open(BTreeMap<TodoId, Move>),
    /// A deadline: for each situation, its move once the todo is done by the deadline, and
    /// its level once the deadline has passed with the todo not done.
    Due { deadline: Datetime, moves: BTreeMap<TodoId, Outcome> },
}

/// What doing the todo does to one situation, and how likely that is.
pub struct Move { pub bound: Bound, pub likelihood: Likelihood }

/// Where doing the todo holds the situation.
pub enum Bound {
    /// At or above the level: a gain.
    AtLeast(Level),
    /// At or below the level: a cost.
    AtMost(Level),
}

/// A number in `(0, 1]`. `Likelihood::new` refuses 0, a negative number, a number above 1
/// and NaN. `Likelihood::CERTAIN` is 1.
pub struct Likelihood(f64);

/// `mk_outcome` refuses a `missed` above the level of an `AtLeast` bound.
pub struct Outcome { done: Move, missed: Level }
```

The type holds each rule of the brief. A map gives each situation at most one move from one
todo. A missed level exists only where a deadline does. The deadline moves out of the todo's
spec into this register, so the date and the levels that depend on it are one fact with one
owner (`oneowner`). A todo's effort, its cost in time, is no field of `EffectsRevised` or of
any other event in this plan: the store holds what doing a todo changes, never how long it
takes.

- **The sign is explicit.** A move could say that it lowers by a done level below the
  situation's level, with `Level` alone as its type. That type has fewer values, but a value
  has no meaning alone: whether it raises or lowers depends on the situation's course on the
  day the todo is done, so the owner's next level set would turn a stored gain into a cost
  without touching the move. Two such moves of one situation would also need an order to say
  which level wins, and law 4 forbids an order. `Bound` is the smallest type in which each value
  has one meaning on its own: one level and one bit, the bit named by its meaning (a floor or
  a cap). It replaces the `Level` of a move, so a move gains one constructor and no field that
  can be absent.
- **The likelihood is a field of each move, and is always printed.** The doors default it to
  1 (section 8, S3). The stored print writes it on every move, 1 included, because a field that
  a print may omit gives one value two prints, and the box names an object by reprinting it.
  The missed level has no likelihood: when the deadline passes with the todo not done, nobody
  acts, and the miss is the plan without the action (section 1).
- **A miss under a cost.** For a gain, `missed ≤ done` still holds and `mk_outcome` refuses the
  rest: a miss above the done level would make doing lower the level after the deadline, and
  break law 2. For a cost, the two levels have no order. A miss can cost the situation more
  than doing does: a penalty for a late payment, `missed` below `done`. It can cost less: a
  todo that spends a budget, which a miss leaves unspent, `missed` above `done`, and `missed`
  1 when the miss does not touch the situation at all. A cost's move that fails reads as if the
  todo were not done, so its missed level applies after the deadline in that world (section
  1). That is a stated limit: a cost that may not happen, with a penalty that doing surely
  avoids, has no exact form. The likelihood 1 overstates the cost, and a lower one counts the
  penalty in the world where the cost does not happen.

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
  todo moves with the likelihood 1 and whose level in force the move changes: the done level of
  a gain where it is above the level in force, and the done level of a cost where it is below
  it. A move that would not change the level writes nothing. Each level rests on that
  situation's heads and gives the reason `done: todo:<chain>/<id>`. This is `authoring`'s completion builder, so
  the CLI, the tab's worker and a tapped card write the same events. Callers differ only in the
  actor. The level is written, not derived in the fold, because a level derived from another
  entity's completion would be ordered against the owner's level sets by `at`. That breaks
  `ordercausal`. A written level supersedes by ancestry, and an owner's correction is the next
  write. Five cases write no level:
  - a move whose likelihood is below 1: completing the todo does not say whether the move held,
    and a level is a fact. The situation keeps its level until a person writes one, or until the
    daily sweep proposes one from the mail as a `Reprice` card (section 6);
  - a situation whose term in force is not a `Flat`: the door refuses such a move, so only a
    stale move reaches here, and `verify` names it;
  - a situation whose register holds a conflict: the page shows the done effect beside the
    conflict, and the next level settles it;
  - a todo with a deadline, completed after the deadline, which writes the missed level instead (below, "Dropped");
  - a situation that a measure writes: the next reading supersedes any level (open question 3).
- **Dropped.** `Cancelled` writes no level before the deadline. Past it, cancelling or completing writes, for each such move, the lower of the level in force and the missed level, so ending a missed todo never raises a level.
- **Missed.** Nothing is written when a deadline passes, because nobody acts. While the todo is
  open, the plan reads its missed levels as ceilings (law 7), for a gain and for a cost alike.
  The todo has no price after its
  deadline (law 3), and the list keeps it as a missed row, as today (`listed::Urgency::Missed`).
  A person completes it late or cancels it, and either act removes the ceiling.
- **Reopened** writes nothing. The todo is in the plan again.

## 4. (c) The price

The value function is the kernel's `Objective::value`. Only the reading of a reference changes,
as section 1 states. **Several effects of one todo** combine through the tree: the done plan
raises each situation that the todo moves, and the components' means compose the raised
levels. There is no second rule. **Several todos on one situation** combine by `Most` and
`Least` (law 4): gains by `Most`, costs and misses by `Least`, and a floor wins over a cap
(section 1). **A deadline** enters twice. It gates when the action can be done (law 3), and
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
`value(∅) / E(x)`, where `E(x)` mixes the worlds of `x` done now (section 1). With every
likelihood 1 that is `value(∅) / value({x: 0})`, as before.

**The expected value, one action at a time.** The price mixes the worlds of `x` alone, and reads
every move of the plan's other actions as holding. One mix per action is enough:

- **Where it is exact.** Against a plan whose moves all have the likelihood 1 the plan has one
  world, so the mix of `x`'s worlds is the full mix. That covers both bases the app uses: the
  empty plan, which the list prices against, and "every other done" in the instance of law 1,
  where every likelihood is 1. So every price the app shows in this change is the full mix.
- **Where it is not.** Against a plan that holds an action with a likelihood below 1, the full
  mix also weighs that action's worlds, and the price of `x` differs. In the example below, put
  `y`, a copy of `a` with the likelihood 0.5, in the plan on day 0, and price `a`. The mix of
  `a` alone reads `y` as holding, so `backlog` is already at 0.9 and the price is 1.00000. The
  full mix weighs the world where `y` fails at 0.5: its base is
  `0.5 × 0.77614 + 0.5 × 0.62526 = 0.70070`, and the price is `0.70070 / 0.77614 = 0.90281`.
  The mix of one action hides a substitute's risk of failing.
- **A bound.** Where every action raises and no situation sits under the gate of a `Gate`, both
  prices lie in `[value(∅), 1]` (laws 2 and 6), so they differ by at most `1 − value(∅)`: in the
  example, 0.37474 against the 0.09719 it shows.

A plan with done days is a later stage of the library, and that stage chooses between the full
mix (a product of worlds over the plan's actions) and this one.

**A price above 1.** A todo whose costs outweigh its gains has a price above 1 (law 6). The list
sorts it ascending like any price, so it stands after every todo that gains value, and the
number says how much value doing it now costs.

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
worked example today. Every move above raises with the likelihood 1, so no number changes with
costs and likelihoods (law 1).

**A worked example of a cost.** Add `c` to the store above, with no deadline: "hire a filing
service". It raises `filing` to 1.0 with the likelihood 1, and it lowers `gate` to 0.5 with
the likelihood 0.3: the service may need the runner that keeps the gate green.

- `c`'s likelihoods are 1 and 0.3, so it has three worlds, and world 0 weighs `1 − 1 = 0` and
  is not read. World 1, weight 0.7, holds the gain alone: `filing` is at 1.0 on every day,
  above `f`'s missed ceiling, because a floor wins. Its value is 0.66510. World 2, weight 0.3,
  holds both moves: `gate` is at 0.5, so `system` falls. Its value is 0.58566.
- `E(c) = 0.7 × 0.66510 + 0.3 × 0.58566 = 0.64127`, and the price is
  `0.62526 / 0.64127 = 0.97504` (from the unrounded values). `c` ranks fourth, after `f`.
- With the cost certain, the likelihood 1, `c` has one world, world 2, and its price is
  `0.62526 / 0.58566 = 1.06762`: above 1, so doing `c` now would cost value. The likelihood
  turns the sign of the trade.
- A todo `k` that only lowers `gate` to 0.5 with the likelihood 0.3 has
  `E(k) = 0.7 × 0.62526 + 0.3 × 0.56245 = 0.60642` and the price 1.03108, inside the bound
  `[0.62526, 1 / 0.60642]` of law 6.

The same scratch program computed these. Stage P3 pins them as
`plan_laws::the_worked_example_of_a_cost`.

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
| `todos open` | each row: its deadline and, for each goal it serves, the level now and with the todo done (`shop 50 → 80%`); `--json` holds the price | S4 |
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
  (`price_of`). It needs the reading of section 1 and the base as data. P1 gave it both, with
  gains only and every move certain; P3 adds costs and the likelihood.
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

**P2 (Prodrome): the effects register.** `EffectsRevised`, `Effects`, `Move`, `Bound`,
`Outcome`, `Level`, `Likelihood`, their literal print, and the register's fold, in the form of
section 3. The stored kind is frozen once P2 ships, so the bound and the likelihood are in it
from the first print. `Likelihood` stands beside `Level` with one smart constructor, and the
kernel's `plan` and the stored kind use the same two types. The print writes every move's
bound and likelihood, 1 included. `view::Entry` gives the effects in force, or the candidates
of a conflict. P2 changes no reading and restates no law of P1. Files: `todo/src/event.rs`,
`todo/src/todo/registers.rs`, `reading/src/view.rs`, `SPEC.md` (§4, §6), new conformance vectors
(the existing ones stay frozen), `core/tests/all/registers.rs`, `fold_laws.rs`. Proof, one
generated law each: the fold laws over runs of acts with the new kind, run at 20,000 cases
(`lawsat20000`); a print–parse round trip of every `Effects`, over generated bounds and
likelihoods; `Likelihood::new` admits exactly the numbers of `(0, 1]`, over generated numbers
that include 0, 1, the negatives, the numbers above 1 and NaN; and `mk_outcome` refuses exactly
a `missed` above the level of an `AtLeast` bound, and admits every `missed` under an `AtMost`
one.

**P3 (Prodrome): the reading prices actions by their effects.** First the kernel, then the
reading, in separate commits. In `plan`, an action's move gains `Bound` and `Likelihood`, the
ceiling takes the costs (section 1), and `price_of` divides by `E(x)`, reading each world of
`x` whose weight is not 0. Then `groups::Plan::read` takes `Moves` and the base. `Moves::Own`
is the todo tree: each open leaf moves itself with `AtLeast(1)` at the likelihood 1.
`Moves::Stated(situations)` takes the set of keys that are situations, because the record's kind
is the application's. A leaf in the set is a situation, with its linked function as its course.
Any other leaf reads `∅`. The actions are the open todos outside the set, with their effects in
force. A conflict prices as the least price over its candidates. Files: `fpl/src/plan.rs`,
`reading/src/groups.rs`, `core/tests/all/plan_laws.rs`, `core/tests/all/plan_groups.rs`,
`SPEC.md` (§7.6), `docs/design-plan-value.md` (its section 12, amended as section 1 is here).
Proof:
- P1's laws 1, 3, 4, 5 and 7 keep their tests, with generators that now draw costs and
  likelihoods below 1. Law 1's instance writes the likelihood 1, and its numbers stay bit for
  bit.
- P1's laws 2 and 6 are restated in their restricted forms: their generators draw actions
  whose moves all raise, at any likelihood. Law 6 gains its second half as its own law,
  `a_price_lies_between_the_plan_and_the_inverse_of_the_mix`, over actions with costs.
- One generated law for each new law of section 1: `a_cost_is_a_cap` (law 8),
  `doing_moves_only_what_it_moves` (law 9), and `a_likelihood_never_raises_the_price_of_a_gain`
  (law 10, with its two-world identity as a second assertion of the same case).
- The worked example of a cost (section 4), pinned as `plan_laws::the_worked_example_of_a_cost`.
- The existing `plan_groups` tests under `Own`, and one law: under `Stated`, the price of each
  open action equals `price_of` over the store's tree with the effects in force.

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
moves. Nothing prices by them yet. Beside section 6's `+s=0.9` (a gain) and `a/b` (done and
missed), the door reads `+s<=0.4` as a cost and `@p` after a move as its likelihood:
`+s=0.9@0.8,+t<=0.4/1`. A move without `@p` has the likelihood 1, and the door parses it once,
through `Likelihood::new`. The builder's door refuses a move whose situation's term in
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
2. The completion builder writes the done levels of gains and costs (section 3), over a `Flat`
   term only, and none in the five cases that section 3 lists. The `Moves` act's door (S7) refuses a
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

**S5: the page by situations.** Replaced by [`design/todosfirst.md`](design/todosfirst.md), which
removed the route and the modules of the tree. `tree::Segment::Situation`, the box's `view::tree` and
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
6. **May a move lower a situation?** (a todo that spends one thing to fix another). *Decided by
   the owner on 12-12: yes, in this change.* A move's bound is `AtLeast` or `AtMost`; a cost
   joins the ceiling, and a floor wins over it (section 1). Laws 2 and 6 hold in their
   restricted forms, for actions whose moves all raise, and law 6 gains a bound for any action
   (section 1). The stored form is section 3's, and stage P3 builds the reading. The same
   decision gives each move a likelihood, and keeps a todo's effort out of the store.
