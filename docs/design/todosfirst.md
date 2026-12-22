# The Todos page answers "what do I do next?"

Task `todosfirst`. This document is a design and changes no code. The pictures are in
[`todosfirst/`](todosfirst/), 390 × 844 unless the name says wide. They are drawings, not
screenshots. Two stores are drawn: the `planned` stock of the test world (nine actions, three
situations), and an invented store of 60 todos with four deadlines, one of them missed, blocked
todos, and a todo that serves two goals. The drawing script orders the actions with a small copy of
the price formula (the power mean, the root now over the root after). The shipped page takes the
order from the core.

## What is wrong today

| Today | Chosen |
|---|---|
| <img src="todosfirst/before.svg" width="260" alt="Today: one group, three situations, four actions that all read +0‰"> | <img src="todosfirst/a-first.svg" width="260" alt="Chosen: five actions in order, then how things stand"> |

Both draw the same 60 todos. The left one is drawn from the page's code and the report of the live
page. The licence that is due on Friday is the most urgent action, and it is not on the left screen:
its group is the second one. The four actions that are there all read `+0‰`, in a column that takes
a third of the width.

## The page

The page has two parts, because it holds two kinds of thing.

- **Actions** are what a person can do. They come first, in one order, over all groups.
- **How things stand** is the goals' tree: each group on one line with its level. A group opens to
  its situations, and a situation opens to its actions.

An action shows a checkbox, its whole title, its due date if it has one, and what it does to each
goal it serves, as that goal's level now and after. No number stands at its head. The pie is drawn
only beside a group or a situation, so it has one meaning: how well this stands.

| A. Actions first (chosen) | B. One card for each goal | C. One action at a time |
|---|---|---|
| <img src="todosfirst/a-first.svg" width="260" alt="A: five actions in order, then how things stand"> | <img src="todosfirst/b-goals.svg" width="260" alt="B: a card for each group with its next action"> | <img src="todosfirst/c-one.svg" width="260" alt="C: the first action large, the next four as titles"> |

**I choose A.** I hold the phone and have ten minutes.

- **A** gives me the licence that is due on Friday, and four more things if I cannot do that one
  here. Each says what it is for. I can finish any of them with one tap.
- **B** is still a page about goals. The licence serves two goals, so it stands on two cards and
  takes half the screen. The dentist, third in the order, is the third card only because its group
  has nothing more urgent, and the second action of the first group is hidden. I would have to
  compare cards to find what is next, which is today's fault in a smaller form.
- **C** is the calmest. But the first action often cannot be done where I stand, and then I have
  four titles with no date and no reason. It hides that the dentist has a date.

The owner's lean was A. I kept its shape and changed three things after drawing it: the overall
level moved from the head of the page to "How things stand", because it answers that question and
not the first one; actions that wait on something left the list; and a missed deadline has a line of
its own.

The same page over the `planned` stock, at desktop width, and with a group open:

| Over `planned` | A group open |
|---|---|
| <img src="todosfirst/a-planned.svg" width="260" alt="A over the planned stock"> | <img src="todosfirst/a-group.svg" width="260" alt="The house open, and the kitchen open in it"> |

<img src="todosfirst/a-wide.svg" width="900" alt="A at desktop width: actions on the left, how things stand on the right">

On a wide window the two parts stand side by side, and "More actions" starts later. A row opens in
place there too, as on the phone. The separate pane beside the list goes.

## The questions of the brief

**Meaning.** For a store's reading `r` at an instant:

```text
order(r)   = the rows of `todos open` for this store   (suzatary_plan: prices, then waits::readings)
page(r)    = (next, past, waiting, stand)
next       = order(r), without the rows that wait and the rows past their deadline
past       = order(r), only the rows past their deadline
waiting    = order(r), only the rows that wait and are not past it
stand      = the tree of the groups, each node with its level now
```

The projection exists. `app/pages/src/needs.rs` already asks `waits::readings` for the same number
that `suzatary todos open` sorts by. The page filters that list and never sorts it. That is the one
property to test: the actions the page lists are a subsequence of `todos open`.

**A missed deadline** is a state a person must understand, because there is something to decide. The
line "Past the deadline · 1" is on the first screen, and red appears nowhere else in the list. The
row reads "Was due 20 Dec" and what settling it does: `The shelves are stocked 66 → 60%`. That fall
is true. `situations::ended` writes the missed level whether the person presses Done or Cancel.

**A blocked row** is not something to do next, so it leaves the list for the closed line
"Waiting · 3". Inside, it says what it waits on. The row that unblocks it takes its price already
(`waits::readings`), and now says so: "Lets you: File the tax return". Without that line, a person
sees `68 → 70%` in second place and does not know why.

**A tie** is not shown. Two rows that tie are equally good to do next, so either order is right.
`todos open` breaks the tie the same way each time, so the rows do not swap.

**The groupings go**, all three, with their setting and its stored register `todos.by`. Groups is
the second part of the page, Urgency is the first, and Flat is "More actions" opened. The section
chips, the kind chips and the toggles Needs a look, Waiting and Dated go too. The magnifier opens
one search field. It searches every todo, open ones first in the page's order, then settled ones.
The mark `(unconfirmed)` stays on the row, where the constitution wants it.

**The first screen by size of store.**

| 3 todos | None open | 60 todos, or 300 |
|---|---|---|
| <img src="todosfirst/a-three.svg" width="260" alt="Three actions and one group"> | <img src="todosfirst/a-none.svg" width="260" alt="Nothing to do now, and a button to add a todo"> | <img src="todosfirst/a-first.svg" width="260" alt="Five actions, then the closed lines"> |

With 300 the picture is the one with 60, and "More actions" reads 291. A line whose count is zero is
not drawn. A store with no todo at all has no groups either, so only the card with the button stands.
The line "Today's briefing" goes, because Briefing is a tab. A new store's "Finish setting up" line stays above the actions until the setup is done.

**Where the level pair comes from.** For each goal that a todo serves, read that goal's own tree at
one instant, with nothing done and then with this todo done. The core has the function:
`Objective::reading(plan, at)`, called on the tree of the goal and not on the root's.

- *A store with effects.* The goal is the situation the todo moves, and its tree is a leaf, so the
  pair is the situation's level and the level the effect promises.
- *A store with groups only.* The goal is the group that holds the todo (`link::goals_of`), and the
  pair is that group's mean before and after. It is never the root: at the root the difference is
  the 1e-11 that nobody can read.
- *Two goals.* One line each, the larger rise first. With more than two, two lines and "and 3 more";
  the opened row shows all.
- *Through a group.* The nearest one. The levels above it are in "How things stand".
- *A pair that rounds to equal numbers* prints one level and no arrow: "Helps: The kitchen works, 55%".
- *A deadline.* The missed level follows: `The stall may trade 60 → 90%, 10% if missed`. Many such
  todos only keep a level, and this is the only way to say why they matter:
  `The books balance 60%, 10% if missed`.
- *An effect that is only likely* adds "if it works". Completing it writes no level today, so the
  page must not promise one.
- *A todo that serves nothing* says "Serves no goal yet" and stands at the end of the order.

The first number of a pair must be the number drawn beside that goal below. Today a group's percent
is its value over the next 32 days (`Plan::reading`), and a pair is about now. So "How things stand"
reads each group now. What the coming weeks threaten is said by the order and by "if missed".

**The terminal.** `todos open` prints the same pair, from the same function, where it prints `+0‰`:

```text
File the annual return    due 27 Dec    The household papers are filed 45 → 100%, 20% if missed
```

**The sentence about an offset** ("matters little: cannot pull the group below 0.3") leaves the page,
and so does the group's rule. It is said where the number is set, in words that are true: "However
badly X stands, the group counts it as at least 30%."

## What the person sees

The behavior is one rule, from [`stillpage.md`](stillpage.md): the tap took.

| State | What the person sees | Picture |
|---|---|---|
| before | The action in its place in the order. | [a-first](todosfirst/a-first.svg) |
| just tapped (100 ms) | The row is gone, and the sixth action joins at the foot, so five remain. "Settled today · 1" counts it. The notice reads "Done: Send the stall licence renewal… · Undo" for 8 s. | [a-tapped](todosfirst/a-tapped.svg) |
| on its way | Nothing more. | (the same) |
| kept on the device, box out of reach | Nothing more. After 5 s the shell's mark reads "1 not sent yet", as today. | (the same) |
| refused | The row is back in its place with "Not taken by the box: this device may not complete todos here." | [a-refused](todosfirst/a-refused.svg) |
| done | Nothing more. In the opened pile, the row has its time and Reopen. | (the same) |
| undone | The row is back in its place, and the count falls. | [a-first](todosfirst/a-first.svg) |

The levels in "How things stand" move with the tap, because the tab's own fold holds the act. They
are below the list. When the box's answer would change what is on the screen, it waits behind
"N updates", as PR 516 builds.

| Just tapped | Refused | A row open | Past and waiting open |
|---|---|---|---|
| <img src="todosfirst/a-tapped.svg" width="200" alt="Just tapped"> | <img src="todosfirst/a-refused.svg" width="200" alt="Refused"> | <img src="todosfirst/a-row.svg" width="200" alt="A row open"> | <img src="todosfirst/a-late.svg" width="200" alt="Past the deadline and Waiting open"> |

**Can a tap go wrong?** The checkbox is new on the row, and a finger that scrolls can touch it. Its
target is the 48 px column at the left edge, away from the title, which opens the row. After a tap
the rows close up under the finger, and `stay.ts` already drops a press on a control that moved in
the last 500 ms. A wrong tick is undone from the notice for 8 s, then from the pile for the rest of
the day. A recurring todo answers "Did it" and has no Undo, as today, so its checkbox keeps that
limit until the store can undo it. Cancel is rare and stands inside the opened row, at the far end.

**The bars.** "Add a todo" becomes the plus beside the magnifier, a 48 px target that opens the same
sheet. The fixed bar goes, and the tab bar gets a solid ground, so no text shows through.

## The two simplicities

- *For the person, simpler*: one order, no setting to choose, no number that reads zero, one tap to
  complete where there were two (open, then Done). *More complicated*: one new line, "Past the
  deadline", and adding a todo is at the top of the screen, farther from the thumb.
- *In the code, simpler*: one list and one tree in place of three trees, and no head column. *More*:
  one function in the library and one field on the wire.

## The design note, by person

**Conal Elliott: the meaning.** A gain is an order, so the page spends it on order alone. A level is
a quantity a person knows, so it is the only number printed. A pair is two readings of one tree at
one instant, under two plans.

**Alexis King: states that cannot be wrong.** A row is in one of three lists, and what is printed
beside a goal depends on its deadline. Both are sums:

```rust
/// What settling one todo does to one goal it serves (prodrome, reading/src/groups.rs).
pub struct Lift { pub goal: Located, pub now: Level, pub then: Then }

pub enum Then {
    Open { done: Level },
    Due { done: Level, missed: Level },
    Past { missed: Level },
}
```

A past row has no `done`, so no page can promise one. `Listed` on the page becomes the three lists,
each holding its rows, and the page has no flag for "waiting".

**Edward Kmett and Justin Le: the one general piece.** `Plan::lifts(&Located) -> &[Lift]` serves
both kinds of store, because a situation is a tree with one leaf. It names no Suzatary type, so it
goes to the Prodrome, in `reading/src/groups.rs`. Its law: after the act is written and nothing else
changes, the goal's level now is the `done` that was promised. The law is tested there.

**Evan Czaplicki: the page.** The model keeps the search words, which lines are open, which row is
open, and the sheet. `Grouping`, `Band`, `Worth` and most of `Filter` go, with their messages.

**The Rust maintainers: the library's parts.** `components::lists` for the lists and the pile,
`Disclosure` for each line that opens, `Checkbox`, `Button`, `Field`, `Sheet`. The raw buttons
`rowfold`, `rowmain`, `chipbtn`, `findbtn` and `pickerhandle` go. If a list row with a leading
control and an opening title is missing, it is a gap in Prosopon and is named in the PR.

## Before adding a concept

1. **Meaning.** `Lift` is a goal's level now and after one act. There is no other new concept.
2. **Already there.** The order (`waits::readings`), the reading of a tree at an instant
   (`Objective::reading`), a todo's goals (`Moves`, `link::goals_of`), the pile, the notice.
3. **Law.** The promise law above, and the order property of the page.
4. **By construction.** A past row cannot show a gain, and the page cannot sort: it receives a
   list, and it has no comparison to sort with.
5. **What goes.** In `app/pages/src/todos.rs`: `Grouping`, `Band`, `Worth`, the sections, the facet
   chips, the head column, the rule lines, the wide pane, the picker bar. Then `gained` in
   `todoparts.rs`, `gain` in `app/todo/src/shown.rs`, and the register `todos.by`. The wire's list
   of moved ids becomes the list of lifts.

## The order of work, after the review

1. Prodrome: `Plan::lifts` with its law. Then move the pin.
2. The wire: `Priced` carries lifts. The terminal prints them, and `gain` goes.
3. The page, on master after PR 516, with everything it replaces deleted in the same change.
4. The shots, and the journey: open the page, the most urgent action is on the first screen,
   complete it, find it in the pile, undo.
