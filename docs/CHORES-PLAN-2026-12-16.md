# One fulfillment per todo, linked into the goals it affects

**The form of a link has changed since this plan.** A link is stored with the todo, as the part of
the goal's shortfall that the todo closes, and a goal's own term is its own reading alone. The
Prodrome's SPEC §7.6 defines it. The verb `todos trial` of section 6 compared the forms before it
and is gone.

Roadmap row habits, stage 1. This document is the plan only. It changes no code, and no migration
runs before the owner decides on the switch (section 8).

**The problem.** A repeating chore (a todo whose own term is a `Recur`) does not rise in the list
when it is late. Since the situations switch (`docs/SITUATIONS-PLAN-2026-12-12.md`, stage S4), the
app prices an action only by the moves it states (`app/plan/src/priced.rs`), and the plan reads a
done move as a floor for all 32 days of its horizon. A chore's own term, the curve that says how
late it is, is read by nothing; its todo page still draws it as "Fulfillment, 30 days". So one
fact, what doing the chore does, has two sources: the stated move and the unread own term. This
plan removes the second source by giving every todo one fulfillment over time and composing it
into each goal it affects through a link.

Words. A **goal** is a situation: a fact with a level that we believe, judged by a person or the
secretary, or written by the measuring job. A **todo** is an action. Every reference to the
Prodrome is to the pinned revision `856985e`. The exponent and the horizon of the plan value
(`prodrome_fpl::plan::{PLAN_EXPONENT, HORIZON}`) do not change.

## 0. How the roster would tackle it

- **Conal Elliott, what it means.** A todo has one fulfillment `f : Instant → [0, 1]`. For a
  one-off it is 0 until done and 1 after. For a chore it is its `Recur` course over its passes:
  1 at a pass, falling until the next. A goal's level at an instant is a function of its believed
  level and of the fulfillments of the todos linked to it. A todo's gain is the difference, at
  the root, between the todo done now and the todo as it is. Every number the app shows about a
  todo is derived from its one fulfillment.
- **Alexis King, the types.** A link holds one level, the goal's level with the todo fully done.
  The rest is read, never stored: the fulfillment from the todo's lifecycle or its `Recur`, and
  the anchor from the goal's register. A todo is a chore because its fulfillment is a `Recur`
  over itself, not by a flag. A chore's cycle is a number of days and nothing else: its
  "from" and "to" percentages were a second scale for the goal's level, which the link holds.
- **Justin Le, composition.** Links on one goal compose as the kernel's `Offset` on the
  shortfall: each link removes a share of what is missing. That is order-free and stays in
  `[0, 1]` by construction. Offsets, never weights.
- **Edward Kmett, one general piece.** The link reading is one combinator with laws (section 2),
  generic over the schema. It belongs in `prodrome_fpl::plan`, where it replaces the floor
  reading of a gain. This repository supplies which todos and goals exist and the page.
- **Evan Czaplicki, the architecture.** The todo page draws the todo's fulfillment and one line
  per goal it affects. Each line is a projection of the same fulfillment through one link.
- **The Rust maintainers.** The deletion is checked by the compiler: the cycle's two percentages,
  the `Periodic` authoring arm and the two-point readers go, and every reader of them fails to
  build until it is gone.

**Two simplicities.** For the person: a chore rises in the list as it gets late and falls when
"Did it" is tapped; a todo's page says what it is worth in the same terms as the list; a chore
is set by one number, its days; and the box no longer writes a goal's level when a todo is done
(section 3), so a level the person sees was judged by someone. One thing gets more to know: a
goal's level now moves between judgments, as the fulfillments of its linked todos move, and the
page must say so (section 7). For the code: one source per fact, no own term read or drawn for a
one-off, no special case for chores in the price, and one combinator in the Prodrome in place of
the floor rule and the completion's level writes.

## 1. The link

**The data.** A link `x → g` holds `D`, the goal's level with `x` fully done (today's `+g=D`). The
goal was last judged at the instant `t_j` to the level `B`, while `x` stood at fulfillment
`φ = f_x(t_j)`. The pair `(B, φ)` is the link's **anchor**; it is read from the goal's register,
not stored on the link.

**The function.** With one link, the goal's level as a function of the todo's fulfillment is the
straight line through the two known points, `(φ, B)` and `(1, D)`:

```
ℓ(f) = L0 + (D − L0) · f,      L0 = max(0, (B − D·φ) / (1 − φ))     for φ < 1
```

`L0` is the level with the todo not done at all. For a one-off judged while open, `φ = 0`, so
`L0 = B`: the link reads "B now, D when done", which is today's move. Written on the shortfall
`1 − ℓ`, the same line is the kernel's `Offset` by `δ·f`:

```
1 − ℓ(f) = (1 − L0) · (1 − δ·f),      δ = (k − 1) / (k − φ),   k = (1 − B) / (1 − D)
```

**The laws of one link**, stated over generated `B`, `D`, `φ` and `f`:

1. **It passes through its anchor**: `ℓ(φ) = B`. The present state is counted once: the judged
   level already holds the todo's present fulfillment, and the link adds only its change since.
2. **It holds the done level**: `ℓ(1) = D`.
3. **Doing never lowers**: for `D ≥ B`, `ℓ` is nondecreasing in `f`, and `δ ∈ [0, 1)`.
4. **It stays in `[0, 1]`**: `ℓ(f) ∈ [0, 1]` for `f ∈ [0, 1]`. The clamp in `L0` acts only where
   `B < D·φ`: a level judged below what the line allows at 0.
5. **A link at its done level has no anchor**: at `φ = 1` the two points are one, and `L0` is not
   determined. The anchor is therefore the goal's latest judgment at which `f_x < 1`, and a link
   with no such judgment has no effect (`δ = 0`). A one-off judged again after it is done is
   this case: its link ends (section 3).

**A stated limit.** A judgment's error reaches `L0` multiplied by `1 / (1 − φ)`: an error of 0.01
in `B` moves `L0` by 0.01 at `φ = 0`, by 0.02 at `φ = 0.5` and by 0.14 one day after the pass of
a 7-day chore (`φ = 0.93`). A chore's link is best anchored by a judgment made when it is late.
The page shows `L0` on the goal's line (section 7), so a poor anchor is visible.

## 2. Several todos on one goal

**The composition.** Each link `i` of goal `g` has its `D_i` and its anchor `φ_i`, all at the same
judgment `(t_j, B)`. Each `D_i` is the level with that todo done and the others as they stood,
which is what a person can judge ("if I do this, the goal goes to `D_i`"). Then each `δ_i` follows
from `(B, D_i, φ_i)` alone, by section 1's formula, and the goal's level at `t` is

```
level(g, t) = max(0, 1 − (1 − B) · Π_i (1 − δ_i · f_i(t)) / (1 − δ_i · φ_i))
```

**The laws**, each generated over goals with up to five links:

6. **The present is counted once**: at `t_j`, `level(g, t_j) = B` exactly, whatever the links.
7. **Adding a todo does not lower the goal**: a new link with `D ≥ B` has the factor 1 at its
   anchor, so it leaves the present level as it was, and raising any `f_i` (doing a todo) never
   lowers the level at any instant.
8. **Order-free**: the level is a function of the set of links (the product commutes).
9. **In `[0, 1]`**: each `δ_i < 1`, so every factor is positive and the level is at most 1; the
   outer `max` holds it at 0 or above where fulfillments fell far below their anchors.
10. **No link, no effect**: a todo with no link to `g` has `δ = 0`, a factor of 1, and its gain is
    0 unless it is linked elsewhere.
11. **The one-off instance**: with every fulfillment 0 or 1 and every link anchored at `φ = 0`,
    one link reads as today's move (`B`, then `D` once done); two links differ from today only in
    how they combine (below).

**Compared with today's "the most".** Today two done gains on one goal read the greater done
level. The shortfall composition lets each remove its share of what is missing. A goal judged at
0.5 with two open one-offs, `a` and `b`, the root being the goal alone (every level constant over
the horizon, so the value is the level):

| `a` brings | `b` brings | both done, the most | both done, shortfall | gain of `b` after `a`, the most | gain of `b` after `a`, shortfall | gain of `b` alone, either |
|---|---|---|---|---|---|---|
| 0.8 | 0.8 | 0.80 | 0.92 | 0.00 | 0.12 | 0.30 |
| 0.8 | 0.6 | 0.80 | 0.84 | 0.00 | 0.04 | 0.10 |

Under "the most", `b` is worth nothing once `a` is done, even where `b` fixes a different part
of the goal; under the shortfall, each keeps a share. The shortfall overcounts true substitutes
(two ways to do the same thing), which the writer states as one todo, or as a second link with a
smaller `D`. **Recommendation: the shortfall.** It is the one of the two that is a monoid with
the identity "no link", so it composes with every other law here.

**Costs and deadlines are unchanged.** A cost (`AtMost`) is not an offset on the shortfall and
does not commute with one, so it keeps today's reading: it joins the goal's ceiling (`Least`), and
the gains compose under it. A deadline's missed level stays a ceiling after the deadline, as
today.

## 3. A one-off's link ends; a chore's link stays

**A one-off.** Once done, its fulfillment is 1 for good, so the goal reads `D` through the link
(the level of section 2 with its factor `(1 − δ)/(1 − δ·φ)`), with no level written. When the goal
is judged again, `φ = 1` at the new judgment, the link has no anchor (law 5), and it ends: the new
judgment holds the todo's effect. So completing a todo no longer writes the goal's level
(`app/inbox/src/situations.rs`, `ended`): that write was a second source of what the link reads.

**A chore.** Its fulfillment is 1 at a pass and falls between passes, so the goal falls with it
and the chore's gain rises as it gets late. Its link stays, anchored by the goal's latest
judgment made while the chore was below 1. **Its course**: 1 at a pass, 0.5 on the day it is due
(`days` after the pass), 0 one cycle late (`2 × days`), held at 0 after. Each late day counts for
one more cycle. The cycle is its days alone. **Before the first pass** the same course runs from
`T0`, the instant the todo became a chore: the `at` of the first record of its history whose term
is a `Recur` over itself, its creation for a todo created as one. So a chore never done falls
like any other, where today's `pending` kept its old fixed price.

**The numbers, 7-day cycle.** The goal "the plants are watered" was judged at 0.6 on a due day
(`φ = 0.5`), and the chore's link says 0.95 done. Then `δ = 0.9333`, `L0 = 0.25`, and the goal reads
`0.25 + 0.7·f`. "Age" is days since the last pass. "Alone" is the goal as the root; "beside 0.8"
is a root "all of" (−4) over the goal and another goal held at 0.8. The gain is the value with the
chore done now minus the value as it is; the price (value as it is over value done) ranks the
same within a store, since every todo of a store shares the first term.

| age | `f` | goal | gain, alone | price, alone | gain, beside 0.8 | price, beside 0.8 |
|---|---|---|---|---|---|---|
| 0 (just done) | 1.000 | 0.950 | 0.000 | 1.000 | 0.000 | 1.000 |
| 3 | 0.786 | 0.800 | 0.132 | 0.825 | 0.079 | 0.893 |
| 7 (due) | 0.500 | 0.600 | 0.303 | 0.599 | 0.225 | 0.697 |
| 8 | 0.429 | 0.550 | 0.340 | 0.550 | 0.262 | 0.647 |
| 10 | 0.286 | 0.450 | 0.415 | 0.450 | 0.343 | 0.538 |
| 14 and on | 0.000 | 0.250 | 0.505 | 0.331 | 0.445 | 0.400 |

The gain rises every day from the pass to one cycle past due, and "Did it" at any age takes it
back to 0. The gain is exact: doing the chore now restarts its fulfillment, and the plan reads the
restarted course on every day of the horizon, with no floor. Today's floor reading, a done level
held for all 32 days, has no such form and would overstate a habit. A scratch program computed
these numbers with the kernel's weights, exponent and member clamp.

## 4. Likelihood stays apart

A move's likelihood (`Likelihood`, the situations plan's section 1) says how likely doing the todo
brings `D`. It is about the future and is read only where the price mixes the worlds of doing the
todo now. The link's anchor is about the present: the believed level already holds what is true,
so the likelihood never scales `B`, `φ` or the level the reading gives for the present and the
past. In a world where a move fails, the todo's fulfillment through that link stays as it is in
the plan without the todo, as today.

## 5. Where each piece lives, and what is deleted

**In the Prodrome** (generic over the schema; it names no concept of this repository):

- `prodrome_fpl::plan`: the link reading of sections 1 and 2, replacing the floor reading of a
  gain (`Most` of done levels, `fpl/src/plan.rs`). An action gives a fulfillment course per
  world; a situation gives its believed course and, per link, its anchor; the composition and
  laws 1 to 11 are `plan_laws` tests.
- A todo's fulfillment is a kernel term already: `After(todo, Flat(1), pending Flat(0))` for a
  one-off, `Recur(todo, …)` for a chore. No new constructor.
- `prodrome_reading::groups`: reads each todo's fulfillment and each goal's anchor per link from
  the fold (the latest judgment with the todo below 1).

**In this repository**: which records are goals and todos (`Role`), the chore's course
(`Cycle::ramp`), the doors, the trial verb, the page.

**Deleted**, by file, in the stages of section 8:

- The stated move as a second source for a chore, and the floor rule: in the Prodrome,
  `fpl/src/plan.rs`'s floor of gains; here, the completion's level writes in
  `app/inbox/src/situations.rs` (`ended` keeps the missed-level writes of a deadline).
- The unread curve: a one-off's own term is read and drawn by nothing. `app/pages/src/todo.rs`
  stops sampling it (`Thirty`, "Fulfillment, 30 days") and draws the fulfillment. The own terms
  stored on one-offs stay in their history; nothing writes a new one.
- Every special case for chores:
  - `app/record/src/todo/cycle.rs`: `from_percent` and `to_percent`; `Cycle::ramp` writes the
    course of section 3 from `days` alone.
  - `app/record/src/todo/price.rs`: `Price` collapses into `Cycle`; `Price::Periodic` and
    `PERIODIC_PRICE` go (the latter joins `FLAT_PRICE` among the inbox's retired acts, edited by
    the stage that touches the inbox); `Price::term`'s branch that read an earlier own `Recur`'s
    `pending` goes, since `pending` is the course from `T0`.
  - `app/record/src/todo/fields.rs`: `price: Option<Price>` becomes `cycle: Option<Cycle>`.
  - `app/cli/src/commands/todo.rs`: `--periodic-days`, and the `Ends` pair `--from`/`--to`.
  - `app/inbox/src/priced.rs`: the percentages and the `Periodic` arm.
  - `app/pages/src/form.rs`: `Kind::Periodic` ("On the calendar") and the two percentage fields,
    with their law in `app/pages/tests/laws/todo.rs`.
  - `app/pages/src/todo.rs`: `cycle_of`, the two-point reader of the own term.
  - `app/todo/src/authoring.rs`: `recurrence_words`'s percentages and its `Periodic` arm.
- What stays: `app/todo/src/view.rs`'s `recurs` (a chore is a todo whose fulfillment is a `Recur`
  over itself; it chooses "Did it" over "Done"), the kernel's `Recur` and `Periodic`, and the
  general term readers in `app/todo/src/reading.rs`.

**A calendar chore** (rent on the first) has no open todo today (0 `Periodic` own terms), and a
`Periodic` own term is read by nothing, so deleting its authoring drops nothing that works. Its
fulfillment is not a course over passes; it is a dated todo per period, the Prodrome's stage 3
"recurrence as occurrences" (prodrome `docs/design-plan-value.md` section 8). A later question.

**The other own terms.** Open todos by the head of their own term, on a live deployment: `Recur` 4
(3 with moves, 1 without), `Periodic` 0, `Flat` 120 (all without moves), `Offset` 109 (106 with
moves), `Mean` 4 (groups), none 44. The `Flat` and `Offset` terms are the older priced form and are
the unread curve of one-offs: their fulfillment is their lifecycle. The 120 and the 3 `Offset`
todos without moves affect no goal and have no gain until a link is written. Which of them should
have links is a later question for this row.

## 6. A read-only trial

Before the owner decides, a reviewer reads what the switch would do to one store. **The trial** is
a read-only verb, `suzatary todos trial --chain <name> [--at <instant>]`, built in stage 2. It
prices every open todo twice at the instant: under today's reading (`app/plan/src/priced.rs`) and
under the link reading, both against the plan as it is, and ranks each list by price. It prints
counts only, never a title or an id:

```
open <n>; priced today <n>, by links <n>; chores <n> (priced today <n>, by links <n>)
rank: same <n>, up <n>, down <n>; largest move up <n>, down <n>
chores: up <n>, down <n>, same <n>
goals read below their judged level now <n>
```

**Its smallest form.** The trial needs the link reading before the Prodrome has it, so it holds a
read-only copy of the composition: for each goal and each horizon day, the level of section 2 from
the fold's anchors and fulfillments, written as a `Flat` leaf; then the root term is evaluated by
the kernel at each day, and `prodrome_fpl::mean::weighted_power_mean` with `HORIZON` and
`PLAN_EXPONENT` gives the value. Files: `app/plan/src/trial.rs` (new), the `Trial` arm in
`app/cli/src/commands/todos.rs`. It writes nothing, and it is deleted when stage 4 makes the link
reading the app's own.

**How a reviewer runs it** on a scratch copy of the data tree:

```
export SUZATARY_INSTANCE=<scratch>/instance.toml
nix develop .#triage -c scripts/app-bin.sh todos trial --chain life
nix develop .#triage -c scripts/app-bin.sh todos trial --chain life --at <T+4d>
```

Reading it at two instants shows the chores moving up as they age.

## 7. The todo page

**What it shows.** The todo's fulfillment, and one line per goal it affects: the goal's title, the
level now, and the level the todo would bring if done now (`0.60 → 0.95`), with the goal's level
at 0 under it where the link derives one. Then its gain. A chore draws its fulfillment as a 30-day
graph headed "Done, 30 days" (1 at a pass, falling to the next); a one-off has no graph, since its
fulfillment is a step, and says "not done" or "done". The exponent and the horizon do not change.

**One line per state:**

| State | The page shows |
|---|---|
| A one-off, open, with links | "Done"; "not done"; one line per goal, `now → if done`; its gain. |
| A one-off, open, with no link | "Done"; "not done"; "affects no goal"; no gain. |
| A one-off, done | "done"; per goal, "holds `<goal>` at `D` until it is judged again". |
| A chore on time | "Did it"; the graph from today's fulfillment down to the due day; per goal, `now → if done`; its gain; "every 7 days". |
| A chore late | The same, the graph below 0.5, and "N days late". |
| A chore just done | The graph at 1; each goal at its done level; gain 0. |
| A chore never done | The graph falling from `T0`; "never done since it became a chore". |
| A goal | Its level and how it was judged; each linked todo with its fulfillment and what it would bring; "moves between judgments as its todos do" where a link is a chore's. |

**"Did it" and "Done"** keep their states (the tap seals the act in the tab, the page reads it at
once, a refusal stays local and named, `phonereplica`). What changes is what the page shows after
the tap: the fulfillment at 1, each goal at its done level, the gain at 0. A pass cannot be undone
(tendings are a grow-only set, SPEC §7.3).

**Pictures the page stage brings**, at phone width and wide, before and after: a one-off with
links, a one-off with no link, a one-off done, a chore on time, a chore late, a chore just done, and
a goal. The test world gains a chore with a link and a judged goal, if it has none.

## 8. The stages after this one

Each is a pull request, a series of commits, each building and tested on its own. **No migration
runs before the owner decides on the switch.** Stages 2 and 3 change no reading the owner sees.

1. **This plan.**
2. **The trial** (this repository, read-only): section 6. Proof: a fixture store whose two
   rankings are pinned, with the two one-offs of section 2 and the chore of section 3, and the
   trial's output on it.
3. **The link reading** (the Prodrome): `prodrome_fpl::plan` and `prodrome_reading::groups` as
   section 5 says, beside the floor reading, chosen by an argument. Proof: laws 1 to 11 as
   generated laws, and the tables of sections 2 and 3 pinned as worked examples.
   **The owner decides on the switch** from the trial's readings on a scratch copy.
4. **The switch** (here): the pin moves, `app/plan/src/priced.rs` reads links, the floor reading
   goes from the Prodrome, completion stops writing levels, and `Cycle::ramp` writes section 3's
   course. Its data step rewrites the own term of each of the 4 chores to the new course (4
   writes), run on a scratch copy first, with the trial's readings before and after. The trial
   verb goes.
5. **The deletion**: section 5's list, each by file.
6. **The page**: section 7.

The proof of the row: on a scratch copy, a chore's gain rises each day it is late, and drops to 0
after "Did it".
