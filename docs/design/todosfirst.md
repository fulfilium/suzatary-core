# The Todos page answers "what do I do next?"

Task `todosfirst`. The page and the Edit sheet are built from this design. "Where the page differs",
at the end, names each place where the built page is not the drawing. The pictures are in
[`todosfirst/`](todosfirst/), 390 × 844 unless the name says wide. They are drawings, not
screenshots. They draw an invented store of 60 todos with four deadlines, two of them missed, blocked
todos, and a todo that serves two goals. The first five actions have titles of 140, 115, 110, 170
and 30 characters, because real titles are long. The levels in the pictures are invented too. They
show where a number stands and not how large it is.

The drawing script orders the actions with a small copy of the price formula (the power mean, the
root now over the root after). The shipped page takes the order from the core.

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

An action shows a checkbox, at most three lines of its title, its due date if it has one, and what
it does to each goal it serves, as that goal's level now and after. The opened row shows the whole
title. No number stands at its head. The pie is drawn only beside a group or a situation, so it has
one meaning: how well this stands.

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
not the first one; actions that wait on another open todo left the list; and a missed deadline has a
line of its own, above the actions.

The second part of the page, with a group open. A situation with no open action says "Nothing
planned", and it has no arrow, because there is nothing to open:

<img src="todosfirst/a-group.svg" width="260" alt="The house open, and the kitchen open in it">

At desktop width:

<img src="todosfirst/a-wide.svg" width="900" alt="A at desktop width: actions on the left, how things stand on the right">

On a wide window the two parts stand side by side, and "More actions" starts later. A row opens in
place there too, as on the phone. The separate pane beside the list goes.

## The questions of the brief

**Meaning.** For a store's reading `r` at an instant:

```text
order(r)   = the rows of `todos open` for this store   (suzatary_plan: prices, then waits::readings)
page(r)    = (past, next, waiting, stand)
past       = order(r), only the rows past their deadline
waiting    = order(r), only the rows that wait on another open todo and are not in past
next       = order(r), without past and waiting
stand      = the tree of the groups, each node with its level now
```

The projection exists. `app/pages/src/needs.rs` already asks `waits::readings` for the same number
that `suzatary todos open` sorts by. The page filters that list and never sorts it. That is the one
property to test: the actions the page lists are a subsequence of `todos open`.

**A missed deadline** is a state a person must understand, because there is something to decide. The
red line "Past the deadline · 2" stands above the actions. Below them it would be off the first
screen, because five rows with long titles fill it.

A past row has no checkbox, because one tap cannot say which of two things happened. It says
"Was due 20 Dec", gives both levels (`The shelves are stocked 78% in time, 60% if not`), and has
three buttons:

- **Done** asks for the day, with the day of the deadline filled in, and takes any day up to today.
  One line for each goal stands under the field and changes with the day: "The shelves are stocked:
  78%" for a day up to the deadline, "The shelves are stocked: 60%, it was late" for a later one.
  Save records the completion at that day, because the completion event carries its instant. The
  goal's level is derived from that day, so a thing done late is done, and its goal still reads the
  `missed` level.
- **Not done** closes the todo as cancelled. The goal stays at its `missed` level.
- **New date** opens the date field, and the row goes back to its place among the actions.

**A row that waits on another open todo** is not something to do next, and its price has passed to
that todo (`waits::readings`). So it leaves the list for the closed line "Waiting · 2", and inside
it says what it waits on. The todo that unblocks it says "Lets you: File the tax return". Without
that line, a person sees `68 → 70%` in second place and does not know why.

**A row that waits in words** ("Waits on: a reply") has passed its price to nothing. It keeps its
price and its place among the actions, and shows the words. So nothing urgent is behind the closed
line.

**A tie** is not shown. Two rows that tie are equally good to do next, so either order is right.
`todos open` breaks the tie the same way each time, so the rows do not swap.

**The groupings go**, all three, with their setting and its stored register `todos.by`. Groups is
the second part of the page, Urgency is the first, and Flat is "More actions" opened. The section
chips, the kind chips and the toggles Needs a look, Waiting and Dated go too. The magnifier opens
one search field. It searches every todo, open ones first in the page's order, then settled ones.
The mark `(unconfirmed)` stays on the row, where the constitution wants it.

**Long text.** A closed row shows at most three lines of the title and ends them with "…". The open
row shows all of it, up to the longest of about 400 characters. A goal stands on one line with its
numbers. Where they do not fit, as in a wide font, the goal's name is cut and the numbers never are:
`The spring concert is r… 72% in time, 65% if not`. The same holds for a group's line and its
percent.

**The first screen by size of store.** With 60 todos and long titles, the red line, five actions and
"More actions" fit. "How things stand" starts just below. With 300 the picture is the same, and only
the counts grow. With 3 todos all of them show, and "How things stand" is on the first screen. With
nothing to do now, the card says "Nothing to do now" and has the button "Add a todo". A line whose
count is zero is not drawn. The line "Today's briefing" goes, because Briefing is a tab. A new
store's "Finish setting up" line stays above everything until the setup is done.

**Where the numbers come from.** The levels are the todo's `Effects`, which exist: `Open { moves }`
for a todo with no deadline, and `Due { deadline, moves }` for one with a deadline, where each move
also holds the level if missed. The plan reads the effects by SPEC 7.6's link reading. The pair on a
row is that reading: the goal's level now, and its level with this todo done. For a goal with one
todo, the second number is the level typed in the Edit sheet. Where another todo of the goal was
done since this level was typed, both count, and the number can be higher. Finishing a todo
writes nothing on the goal. The page computes none of the numbers. It draws three: now, then, and if
missed.

- *A deadline.* `The stall may trade 60 → 90%, 10% if missed`.
- *A pair that rounds to one number* prints one number: `The kitchen works 55%`. With a deadline,
  `The books balance 60%, 10% if missed`. Many todos only keep a level, and the missed level is the
  one way to say why they matter.
- *Two goals.* One line each, the larger rise first. With more than two, two lines and "and 3 more".
  The opened row shows all.
- *Through a group.* The nearest one. The levels above it are in "How things stand".
- *A todo that serves nothing* says "Serves no goal yet" and stands at the end of the order.

The first number of a pair is the number drawn beside that goal in "How things stand". Both are the
goal's level now. What the coming weeks threaten is said by the order and by "if missed".

**The terminal.** `todos open` prints the same pair, from the same function, where it prints `+0‰`:

```text
File the annual return    due 27 Dec    The household papers are filed 45 → 100%, 20% if missed
```

**The sentence about an offset** ("matters little: cannot pull the group below 0.3") leaves the page,
and so does the group's rule. It is said where a group's members are set, in words that are true:
"However badly X stands, the group counts it as at least 30%."

**The Edit sheet** is the one place where a person types what a todo does (`app/pages/src/editing.rs`,
and `serves.rs` for its goals). The list and the todo's own page open the same sheet. The drawing says
"With this done" where the sheet says "Once done":

<img src="todosfirst/a-edit.svg" width="260" alt="The Edit sheet: the todo's words, its deadline, and two goals with a level done and a level if missed">

- *No percent of the todo's own.* Nothing reads one once a link states levels. The last two in
  today's form are the sliders of a cycle, and they go.
- *The deadline* is one field of the todo, above the goals. A todo has a deadline, or repeats, or
  neither, and the three buttons choose which.
- *Each goal* shows its level now as plain text, because this sheet does not set it. "Once done"
  is a field. "If missed" is a second field only where the todo has a deadline. Each goal needs it then,
  and an empty one is refused under the field: "With a date, give the level if it is missed."
- *"Add a goal"* searches the goals and adds the one chosen. Its field is empty until the person types
  a level, and a goal whose levels nobody changed is not in what is sent.
- *A level that cannot be meant.* "If missed" above "Once done" is refused under the field,
  because the store refuses it too. "Once done" at or below the level now is refused there as well: "At
  60% now, so once done it must be above 60%." The link is stored as a part of what the goal lacks, so
  it stays true when the goal rises later.
- *How likely the todo is to work* is not asked, and a link does not hold it.

*A todo that repeats* has the field "Repeats every N days" in place of the deadline, so no goal has
"If missed". "Once done" is the goal's level just after each time it is done. The level then
falls until the next time, and the sheet says so once, under the days: "Each goal falls again until
the next time." This is the course that `docs/CHORES-PLAN-2026-12-16.md` sets from the days alone.

*A goal's own level* is set on the goal's line in "How things stand": open the line, "Set the level",
a percent and the reason, which is required as today.

## What the person sees

The behavior is one rule, from [`stillpage.md`](stillpage.md): the tap took.

| State | What the person sees | Picture |
|---|---|---|
| before | The action in its place in the order. | [a-first](todosfirst/a-first.svg) |
| just tapped (100 ms) | The row is gone, and the sixth action joins at the foot, so five remain. "Settled today · 1" counts it. The notice reads "Done: Send the stall licence renewal… · Undo" for 8 s. | [a-tapped](todosfirst/a-tapped.svg) |
| on its way | Nothing more. | (the same) |
| kept on the device, box out of reach | Nothing more. After 5 s the shell's mark reads "1 not sent yet", as today. | (the same) |
| refused | The row is back in its place with "Not taken by the box: this device may not complete todos here." | (in words) |
| done | Nothing more. In the opened pile, the row has its time and Reopen. | (the same) |
| undone | The row is back in its place, and the count falls. | [a-first](todosfirst/a-first.svg) |

The levels in "How things stand" move with the tap, because the tab's own fold holds the act. They
are below the list. When the box's answer would change what is on the screen, it waits behind
"N updates", as PR 516 builds.

| Just tapped | A row open | Past the deadline open |
|---|---|---|
| <img src="todosfirst/a-tapped.svg" width="260" alt="Just tapped"> | <img src="todosfirst/a-row.svg" width="260" alt="A row open, with its whole title"> | <img src="todosfirst/a-late.svg" width="260" alt="Past the deadline open: the first row asks for the day it was done"> |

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
  deadline", with three answers in place of one tap. The Edit sheet asks for two levels per goal
  where there is a deadline, in place of a cycle's two percents that nothing read. Adding a todo is
  at the top of the screen, farther from the thumb.
- *In the code, simpler*: one list and one tree in place of three trees, and no head column. *More*:
  one function in the library and one field on the wire.

## The design note, by person

**Conal Elliott: the meaning.** A gain is an order, so the page spends it on order alone. A level is
a quantity a person knows, so it is the only number printed. A pair is a goal's level now and its
level with the todo done.

**Alexis King: states that cannot be wrong.** A row is in one of three lists, and what is printed
beside a goal depends on whether the todo has a deadline. This is what the page needs:

```rust
/// One todo's work for one goal, from `Plan::moved_with` (prodrome, reading/src/groups.rs).
pub struct Lift { pub goal: Located, pub now: Level, pub then: Then }

pub enum Then {
    Open { done: Level },
    Due { done: Level, missed: Level },
}
```

`Then` has the two constructors of `Effects`, one goal at a time, so nothing is stored for it. A todo
with no deadline has no `missed`, so no page can print one. A past row is a `Due` row in the
list `past`, and only that list draws the three buttons in place of the checkbox. `Listed` on the
page becomes the three lists, each holding its rows, and the page has no flag for "waiting".

**Edward Kmett and Justin Le: the one general piece.** `Plan::moved_with` gives the levels
of each goal of a todo: now, with the todo done, and if it is missed. It is the Prodrome's. Its laws,
where nothing else changes: once the todo is done by its deadline, the goal reads `done`; once the
deadline has passed with the todo not done, or done on a later day, the goal reads `missed`. The day
is the completion's own, never the day it was recorded. They are tested there.

**Evan Czaplicki: the page.** The model keeps the search words, which lines are open, which row is
open, and the sheet. `Grouping`, `Band`, `Worth` and most of `Filter` go, with their messages.

**The Rust maintainers: the library's parts.** `components::lists` for the lists and the pile,
`Disclosure` for each line that opens, `Checkbox`, `Button`, `Field`, `Sheet`. The raw buttons
`rowfold`, `rowmain`, `chipbtn`, `findbtn` and `pickerhandle` go. If a list row with a leading
control and an opening title is missing, it is a gap in Prosopon and is named in the PR.

## Before adding a concept

1. **Meaning.** `Lift` is a goal's level now and after one act. There is no other new concept.
2. **Already there.** `Effects` and its link reading, the order (`waits::readings`), a todo's goals
   (`Moves`, `Effects::situations`), the instant on a completion event, the pile, the notice.
3. **Law.** The two laws above, and the order property of the page.
4. **By construction.** A past row cannot be completed by one tap, and the page cannot sort: it receives a
   list, and it has no comparison to sort with.
5. **What goes.** In `app/pages/src/todos.rs`: `Grouping`, `Band`, `Worth`, the sections, the facet
   chips, the head column, the rule lines, the wide pane, the picker bar. In the Edit sheet: the
   two percents of a cycle, in `form.rs`. Then `gained` in
   `todoparts.rs`, `gain` in `app/todo/src/shown.rs`, and the register `todos.by`. The wire's list
   of moved ids becomes the list of lifts.

## The order of work

1. Prodrome: `Plan::moved_with` with its laws. Done in 0.14.0. Settling a todo writes no level.
2. The wire carries each todo's `Work`. The terminal prints it, and `gain` goes. Done.
3. The page and the Edit sheet, with everything they replace deleted in the same change. Done.
4. The shots, and the journey: open the page, the most urgent action is on the first screen,
   complete it, find it in the pile, undo.

## Where the page differs

- **Every goal's line opens**, also a goal with nothing planned, because "Set the level" is inside it.
  The drawing gives such a goal no arrow.
- **A goal that no group counts** has a line of its own under "How things stand", and the heading then
  has no number.
- **The Edit sheet has one header, "Edit" with a cross, and "Save" at its foot.** The drawing has Close,
  Edit and Save in one row at the top. The foot stays above the keyboard, near the thumb.
- **A closed line on the sheet reads "groups"** where the drawing reads "section".
- **"Repeats every N days" is stored as the cycle that the store already has**: full at once, and empty
  after twice the days. No stored kind changes.
- **The notice is light**, as every notice of the app is. The drawing has a dark one.
- **Two todos that wait on each other** both stand under "Waiting", because neither can be done next.
- **The todo's own page stays.** The opened row links to it, for its history and its conflicts.
