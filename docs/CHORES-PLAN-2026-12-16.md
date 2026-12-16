# A repeating chore's lateness counts: its cycle becomes a measured situation

Roadmap row habits, stage 1. This document is the plan only. It changes no code.

A repeating chore is a todo whose own term is a `Recur` or a `Periodic`. Since the situations
switch (`docs/SITUATIONS-PLAN-2026-12-12.md`, stage S4), the app prices an action only by the
moves it states (`app/plan/src/priced.rs`). A chore's own term is a member of no group, so the
objective never reads it. A late chore therefore does not rise in the list. Its todo page still
draws "Fulfillment, 30 days" from that own term, a curve that the model does not read.

This plan follows the situations plan's section 9, question 1: the cycle moves into a
**measured situation** that reads the chore's passes, and the chore moves that situation. The
Prodrome's stage 3, "recurrence as occurrences" (prodrome `docs/design-plan-value.md` section 8),
is design text only. So this plan is the simple form, in this repository, over the kernel as it
is pinned (`856985e`).

## 0. How the roster would tackle it

- **Conal Elliott, what it means.** A chore is not a fulfillment. It is an action that keeps one
  fact true: "the plants are watered". That fact has a level at each instant, and the level is a
  function of one thing in the store, the instants of the chore's passes. Doing the chore is a
  pass. So the meaning is: one situation per chore, whose course is the chore's cycle restarted
  at its last pass, and one move of the chore onto it. The price then follows from the plan
  reading that exists, with no new rule.
- **Alexis King, the types.** Today a chore's cycle lives in the chore's own term, a term that
  nothing prices. That is an invalid state that the store can hold and the app shows. After this
  change the cycle has one holder, the situation's term, and a chore has no own term. Which
  todos are chores is not a flag on the todo: it is derived from the store (a situation whose
  term is a `Recur` over the todo). A situation's level is one of three kinds, a sum read once
  at the edge: `Judged` (a `Flat` that a person or the secretary writes), `Job` (a `Flat` that
  the measuring job writes) and `Passes(todo)` (a `Recur` over that todo). Each door asks the
  kind: a level set and an ordinary move refuse `Job` and `Passes`, and only the chore's own
  move is admitted onto `Passes(itself)`.
- **Justin Le, composition.** The chore's situation is an ordinary situation under an ordinary
  component, and the chore's move is an ordinary `AtLeast` move. Nothing in the plan reading
  learns about chores. The one new value is the done level, a function of the cycle alone.
- **Edward Kmett, one general piece.** The general piece is the kernel's `Recur` read as a
  situation's course: a course measured by the store's own events. It already exists in the
  Prodrome. The piece that would make the price exact, a move whose bound is "the course
  restarted at the day it is done" in place of a level, is generic over the schema and belongs
  in the Prodrome's stage 3. This plan does not build it, and says what the simple form costs
  (section 2).
- **Evan Czaplicki, the architecture.** The todo page draws a graph only for what has a level
  over time. A chore's page draws its situation, titled with the situation's text. An ordinary
  todo shows its moves and its gain, and no graph.
- **The Rust maintainers.** `Price` with one arm left collapses into `Cycle`. `Periodic` goes
  from every authoring path. The compiler lists every reader of each deleted arm.

**Two simplicities.** Behavior gets simpler for the person: a chore rises in the list as it gets
late, "Did it" lowers it at once, and the graph on its page is the curve that the list reads.
There is one kind of repeating chore ("after a pass"), not two. The code gets simpler: one holder
of the cycle, no own term on a todo, and no reader of an own term. One thing gets more
complicated for the person: a chore now has a situation beside it in its group. The page shows
the two as one row and one page (section 4).

## 1. The situation

**One per chore.** Each chore has exactly one situation, its **kept situation**. Its id is the
chore's id followed by `kept`, cut to 64 characters, with the next free id where it is taken
(the existing id allocator in `app/todo/src/authoring.rs`). Its title is `Kept up: ` followed by
the chore's title, as Typst markup. The owner can retitle it like any situation.

**Its level at an instant** is read from the store, and no actor writes it by hand. Its term is

```
Recur(todo = <chore>, anchor = A, term = Course(A), pending = Course(T0))
```

- `Course(x)` is a three-point `Curve` that `Cycle::ramp` writes: `from` at `x`, `to` at
  `x + days` (the day the chore is due), and `to / 2` at `x + 2 × days`, held after that. A
  chore one whole cycle late reads half its due level. The stored cycle today holds at `to` after
  `days`, so its lateness never counts after the due day; the third point is what makes each
  late day count. With a 7-day cycle from 100% to 70%, the level is 70% on the due day, 60% two
  days late, and 35% from one week late on.
- `A` is the instant the cycle was authored. `Recur` re-anchors `Course(A)` to the last pass
  (SPEC §7.3), so `A` itself does not change the reading after a pass.
- `T0` is the instant the todo **became a chore**: the `at` of the first record of its history
  whose term or cycle names a `Recur`. For a todo created as a chore that is its creation. So a
  chore that was never marked done falls from `T0` like any chore since its last pass. This
  corrects the old `pending`, which kept the price the todo had before it became a chore and
  never rose.

**Where it is declared.** In the same act that gives a todo its cycle (`todo add` or `todo
update` with `--recur-days`, the add and edit sheets, and a tapped card that carries a cycle),
through one builder in `app/todo/src/authoring.rs`. The act writes the situation's `Created`
and its `situation` record, its member edge in a component, and the chore's move, over the
heads of each (`changeheads`). A change of cycle rewrites the situation's term and the chore's
move in one act, so the two never disagree. `situation set` refuses a kept situation ("its
level is measured by the passes of `todo:<chain>/<chore>`: change the chore's cycle").

**Which component holds it.** Read in this order, the first that answers:

1. **The chore's group**: a component whose member list names the chore. The page shows it as
   the lit group chip on the chore's page. The situation takes the chore's place there: one
   revision of that component removes the chore's edge and adds the situation's, with the same
   offset. A chore named by several groups puts its situation in each of them (situations plan,
   question 5).
2. **Where the chore's moves already point**: the component that holds the most of the
   situations that the chore moves, the earlier in the root's edge order on a tie. The edge's
   offset is 0.
3. **The default**: the store's root (`groups::Root::One`), with the offset 0.7 on the edge.
   0.7 is the scale's anchor for habits (CLAUDE.md, "70–85: errands, forms, habits"): a
   neglected chore cannot pull the root below 0.7 through this edge. A store with no single root
   prices nothing, and the builder writes no edge there: the page lists the situation as "not in
   the objective", as for any such situation.

**How a reading shows "measured".** Today the list's chip `measured` keys on the actor
`measure` (`app/pages/src/todos.rs`, `measured_chip`). The chip comes from the sum above:
`Judged` shows no chip, `Job` shows "measured" with the reading's reason, and `Passes(todo)`
shows "measured" with the title "from the passes of" and the chore's title. The sum is read in
`app/record/src/level.rs` beside `Level::written_as`, and every reader goes through it:
the chip, the move door, and the level door.

## 2. The chore's move, and what the price does

**The move.** A chore moves exactly one situation, its kept situation, with
`AtLeast(done)` at the likelihood 1 and no deadline (`Effects::Open`). The chore's earlier moves,
if any, are dropped (section 3): a pass writes no level (only a completion does, situations plan
section 3, "Done"), so a move onto another situation would keep its gain after every pass, and
the chore would never fall after "Did it". `--moves` on a chore is refused ("a chore moves its
kept situation; change its cycle"), so the effects of a chore have one owner, its cycle.

**The done level.** The plan reads `done` as a floor from the day the chore is done through all
32 days of its horizon. After a real pass the level falls again. So `done` is not 1. It is the
**fresh-pass equivalent**: the constant level whose plan value equals the value of the fresh
course,

```
done(cycle) = weighted_power_mean over d in HORIZON of (0.1^(d/32), Course(0)(d)), exponent 0.5
```

with `prodrome_fpl::plan::{HORIZON, PLAN_EXPONENT}` and `prodrome_fpl::mean::weighted_power_mean`.
One function computes it, `suzatary_plan::chore::done_level(&Cycle)`, and the builder writes its
result into the move. For the 7-day cycle from 100% to 70% it is 0.82927.

**The bound the simple form can state.** Where the kept situation is the whole objective, the
price of the simple form equals the exact price (doing the chore restarts the course) at every
instant at which the situation's level is at or below `done`. The course never rises between
passes, so the simple form's floor is above the course on the whole horizon, and the value of a
constant `done` is `done` by its definition. Before that instant (just after a pass) the simple
form overstates the gain: the exact course is above `done` for the first days and the floor
lifts the later days. In that case the error has one sign: the simple price is at most the exact
price, so a chore is never ranked as less urgent than it is. Under a component with other
members the power means do not commute with the constant, so no instant is exact; the error is
the measured one below, and it has the same sign at every age of the table.

**The numbers, 7-day cycle from 100% to 70%, then 35% one cycle late.** "Age" is days since the
last pass; the chore is due at age 7. Prices against the empty plan; low is urgent. "Alone" is
the kept situation as the whole objective. "Beside 0.8" is a root "all of" (−4) over the kept
situation and one other situation held at 0.8. Computed by a scratch program with the formulas
of the situations plan's section 1 and the kernel's constants.

| age | level | alone, exact | alone, done 0.829 | alone, done 1 | beside 0.8, exact | beside 0.8, done 0.829 | beside 0.8, done 1 |
|---|---|---|---|---|---|---|---|
| 0 (just done) | 1.00 | 1.000 | 0.913 | 0.829 | 1.000 | 0.932 | 0.900 |
| 3 | 0.87 | 0.859 | 0.850 | 0.712 | 0.927 | 0.890 | 0.834 |
| 7 (due) | 0.70 | 0.668 | 0.668 | 0.554 | 0.782 | 0.755 | 0.704 |
| 8 | 0.65 | 0.623 | 0.623 | 0.516 | 0.741 | 0.716 | 0.667 |
| 10 | 0.55 | 0.531 | 0.531 | 0.440 | 0.648 | 0.626 | 0.583 |
| 14 and on | 0.35 | 0.422 | 0.422 | 0.350 | 0.525 | 0.507 | 0.472 |

- **The 32-day floor at 1 overstates plainly**: by 0.07 to 0.17 alone, and never by 0. A chore
  just done would still read 0.829, as urgent as a chore three days from due.
- **The fresh-pass equivalent** is exact alone from the day the level falls to 0.829 (age 4
  here), overstates by at most 0.087 (just after a pass), and by at most 0.068 beside 0.8.
- **Each late day counts**: the price falls (the gain rises) on every day from the pass to one
  cycle past the due day, then holds. "Did it" at age 10 takes the price from 0.531 to 0.913
  alone.
- **Never done.** A chore that became one 30 days ago and has no pass reads 35%, the price 0.422
  alone: the most urgent case of its cycle. Before this change it kept its old fixed price.

The exact form is the Prodrome's stage 3: a move whose bound is "the course restarted on the
day the action is done", read by the plan from the situation's `Recur` with one more tending.
It names no concept of this repository, so it belongs in `prodrome_fpl::plan` beside `Bound`.
When it lands, `done_level` and the third bullet above go.

## 3. The migration

Counted on a live deployment: 4 open todos whose own term is a `Recur` (3 with moves, 1 without),
and 0 whose own term is a `Periodic`. For each of the 4, the migration writes, in one act per
chore, over the heads of each todo it touches:

| What | Count | Event |
|---|---|---|
| Kept situation declared, its term the `Recur` of section 1 with `T0` read from the history | 4 | `Created`, `Authored` (kind `situation`) |
| Member edge of the situation in its component (section 1's order) | 4 | one `Authored` revision of each component touched, removing the chore's own edge where it had one |
| The chore's move onto its kept situation, replacing the whole map | 4 (3 replace a map, 1 is the first) | `EffectsRevised` |
| The chore's own term deleted | 4 | `Authored`, its `spec` `""` (absent) |

Deleted, by new writes and never by rewriting history: 4 own terms, and every earlier move of
the 3 chores that had moves. The command prints each dropped move by situation id and level
before it writes, so the reader sees what goes.

**The command**, a verb of the binary for this one migration (`nointerpreter`), deleted in the
deletion stage: `suzatary migrate-chores --chain <name>`. It prints counts and ids, and a second
run writes nothing (a todo with no own `Recur` is no chore to migrate). The reviewer runs it on
a scratch copy of the data tree, with the instance file pointed at the copy:

```
export SUZATARY_INSTANCE=<scratch>/instance.toml
nix develop .#triage -c scripts/app-bin.sh todos replay --chain life --from <T> --at <T+4d> --every 2d
nix develop .#triage -c scripts/app-bin.sh migrate-chores --chain life
nix develop .#triage -c scripts/app-bin.sh migrate-chores --chain life
nix develop .#triage -c scripts/app-bin.sh verify --pins
nix develop .#triage -c scripts/app-bin.sh todos replay --chain life --from <T> --at <T+4d> --every 2d
```

`<T>` is now, as an ISO instant. The first replay is the reading before, the second run of the
migration writes nothing, `verify --pins` names each pinned price that moves, and the last replay
is the reading after. The readings that prove it:

- **The root's value** at `T`, `T+2d` and `T+4d`, before and after. It changes only by the 4 kept
  situations and the dropped moves; the replay prints the value of the root and of each group.
- **Each chore's gain on the three days**: after the migration, each of the 4 chores has a price
  at `T` (the one without moves had none), and that price is not higher at `T+2d` and at `T+4d`;
  it is lower for each chore whose kept situation is between its pass and one cycle past due.
- **"Did it" drops it**: `todo tend <chore>` on one chore, then `todos open --chain life --at
  <T>`: its price rises to the age-0 row of its cycle (0.913 alone for the 7-day cycle above).

**What only the old place needed, and goes in the deletion stage** (each by file):

- `app/record/src/todo/price.rs`: `Price` (its `Recur` arm becomes `Cycle`, its `Periodic` arm
  goes), `Price::term` and its branch that read an earlier own `Recur`'s `pending`, and
  `PERIODIC_PRICE`. `RECUR_PRICE` stays as the stored act of a card that gives a todo a cycle;
  `PERIODIC_PRICE` joins `FLAT_PRICE` among the retired acts that the inbox keeps
  (`app/record/src/record.rs`, `app/inbox/src/secretary/act_vocabulary.rs`; the inbox's owner
  stage does that edit, since other sessions work there now).
- `app/record/src/todo/fields.rs`: `price: Option<Price>` becomes `cycle: Option<Cycle>`, and
  the own term it built goes.
- `app/inbox/src/priced.rs`: the `Periodic` arm.
- `app/cli/src/commands/todo.rs`: `--periodic-days` in `PriceFlags`.
- `app/todo/src/view.rs`: `recurs`, the own-term test behind the wire's `recurring`. The price
  stage replaces it with "a kept situation reads this todo's passes".
- `app/todo/src/authoring.rs`: the `Periodic` arm of `recurrence_words`. The `Recur` arm stays,
  to describe a kept situation's term, and reads three points.
- `app/pages/src/form.rs`: `Kind::Periodic` and "On the calendar", and its law in
  `app/pages/tests/laws/todo.rs`. The form keeps the cycle fields: the page still authors a
  chore by its cycle, now written into its kept situation.
- `app/pages/src/todo.rs`: `cycle_of`, which reads the cycle from the todo's own term; the page
  reads it from the kept situation (section 4).
- `migrate-chores` itself, once it has run on every store.

The kernel's `Recur` and `Periodic` stay: they are the Prodrome's, and a situation's term may be
either. The readers of terms in general (`app/todo/src/reading.rs`) keep both arms.

**A calendar chore.** No open todo is one, and a `Periodic` own term is read by nothing today,
so the capability is already lost; deleting its authoring path drops nothing that works. A
calendar chore (rent on the first) is a todo due each period: the Prodrome's stage 3 yields one
occurrence per period with its own deadline, which a dated todo (`Effects::Due` with a missed
level) already prices. That is a later question, not this plan.

**The other rows.** Open todos by the head of their own term: `Flat` 120 (all without moves),
`Offset` 109 (106 with moves), `Mean` 4, none 44. A `Mean` is a group. The `Flat` and `Offset`
terms are the older priced form, written before the situations switch: the plan reads none of
them, so 120 todos move nothing and have no price, and 106 have a price from their moves and an
own term that nothing reads. They are not chores and this plan does not touch them. Which of
them should state moves, and whether a stale own term should be deleted from every todo, is a
later question for the habits row.

## 4. The todo page

**A graph only for what has a level over time.** A situation's page draws its course over 30
days, and the heading names it: the situation's title, not "Fulfillment". A chore's page draws
its kept situation's course, headed with that situation's title. An ordinary todo draws no
graph: it shows what it moves (`level → done` for each situation, with the situation's title)
and its gain, or "moves no situation". `Thirty` (`app/pages/src/todo.rs`) then samples a
situation's term only; an action's own term is never sampled.

**One line per state of the page:**

| State | The page shows |
|---|---|
| A chore on time | "Did it" first; the heading `Kept up: <title>`; the graph from today's level down to the due day; "measured from its passes"; its gain; its cycle in words ("every 7 days after a pass, from 100% to 70%"). |
| A chore late | The same, the graph starting below the due level, and the line "N days late" under the heading. |
| A chore just done | The graph starts at `from` again; the history's newest line is the pass; the gain is its lowest. |
| A chore never done | The graph starts where `T0` puts it; the line "never done since it became a chore". |
| A situation | Its title as the heading, its level, the graph, "measured" where it is, and below it the todos that move it with their moves. |
| An ordinary todo | No graph; its moves, each with the situation's title and `level → done`; its gain or "moves no situation". |

**What the person sees when tapping "Did it"** (the tap exists today; the page stage keeps its
states and changes what the page shows after it):

| State | What the person sees |
|---|---|
| Before | "Did it" on the chore's page and row. |
| Just tapped (under 100 ms) | The graph restarts at `from` and the gain rises, from the tab's own fold of the sealed `Tended`. |
| On its way | The same: the act is kept in the tab. |
| Kept on the device, box out of reach | The same; the outbox names the unsent act (row W2). |
| Refused | The act stays local and named (`phonereplica`), the toast says the box's words, and the graph returns to the course without the pass. |
| Done | Nothing more moves. |
| Undone | A pass cannot be undone: tendings are a grow-only set (SPEC §7.3). A pass in error is followed by nothing; the next pass restarts the course again. |

**Pictures the page stage brings, at phone width and wide**: a chore on time, a chore late, a
chore just done, a situation, and an ordinary todo; before and after for each. The test world
gains a chore with a kept situation in its group, if it has none.

**The five questions**, for the page stage to answer from its pictures: does "Did it" answer (the
graph restarts at once); does the page stay still (the graph's box keeps its height in every
state); can a tap go wrong ("Did it" is the one act on a chore's row, as today); can a mistake be
undone (no, stated above, and the page says nothing it cannot do); is each control clear (the
heading says what the graph is of).

## 5. The stages after this one

Each is a pull request, a series of commits, each building and tested on its own.

**Stage 2: the price and the situation, with the migration.** `Cycle::ramp` with its third point,
`suzatary_plan::chore::done_level`, the level sum of section 1 in `app/record/src/level.rs`, the
builder that writes a chore's cycle as its kept situation, edge and move
(`app/todo/src/authoring.rs`, `app/api/src/authored.rs`), the door changes (`Unfit::of` in
`app/record/src/moves.rs` admits a chore's own move onto its `Passes`; `set_level` refuses
`Passes` and `Job`; `--moves` on a chore is refused), `recurring` derived from the kept situation
(`app/todo/src/view.rs`), and `migrate-chores` (`app/cli/src/commands/`). The tab's worker
compiles the same builder, so `signatures::CLIENT_MIN` moves. Proof: a test of `done_level` and
of the bound of section 2 (alone, the simple price equals the exact one once the level is at or
below `done`); an authoring test that a cycle writes the four events of section 3 and a change
of cycle rewrites term and move together; the migration on a fixture store with the four kinds
of chore (with moves, without, named by a group, never done), run twice; and the scratch proof
of section 3 on a copy of the data tree, its readings in the pull request.

**Stage 3: the deletion.** Every item of section 3's list, after `migrate-chores` has run on each
store. Proof: the workspace builds with each arm gone, and `verify --pins` holds.

**Stage 4: the page.** Section 4: the graph of situations only, its heading, the chore's page
from its kept situation, the ordinary todo's moves and gain, and the form's cycle without "On
the calendar". Files: `app/pages/src/todo.rs`, `app/pages/src/form.rs`, `app/todo/src/view.rs`
and its wire, `web/e2e/shots.test.ts`. Proof: the pictures of section 4, and the e2e scene that
taps "Did it" on a late chore and finds the graph restarted and the gain risen after a reload.

**The proof of the whole row**: on a scratch copy, a chore's gain rises each day it is late, and
drops after "Did it".

## 6. Departures from the brief

- **The late course.** The brief asks that a late chore rise each day. The stored cycle holds at
  `to` after its due day, so a chore late by a week reads the same as one late by a day. This
  plan adds the third point (half the due level one cycle late) so that lateness counts, and
  holds there so that a forgotten chore never reaches the anchors of harm to life or money.
- **The earlier moves of a chore are dropped.** Without this, a chore would keep its gain after
  "Did it", because a pass writes no level. The command prints each dropped move.
- **`Periodic` goes from authoring** with no replacement in this plan: 0 open todos use it, and
  its meaning (a cycle on the calendar, whatever is done) is not a situation that a pass moves.
