# The Todos page answers "what do I do next?"

Task `todosfirst`. The page and the Edit sheet are built from this design. The pictures are drawings of
an invented store, 390 × 844 unless the name says wide. "Where the page differs", at the end, names
each place where the built page is not the drawing.

## The page

The page has two parts, because it holds two kinds of thing.

- **Actions** are what a person can do. They come first, in one order, over all groups.
- **How things stand** is the tree of the goals: each group on one line with its level. A group opens
  to its situations, and a situation opens to its actions. One with no open action says "Nothing
  planned" and does not open.

An action shows a checkbox, at most three lines of its title, its due date, and what it does to each
goal it serves: the goal's level now and after. The opened row shows the whole title. The pie stands
only beside a group or a situation, so it has one meaning: how well this stands.

| The first screen | How things stand, opened |
|---|---|
| <img src="todosfirst/a-first.svg" width="260" alt="Five actions in order, then how things stand"> | <img src="todosfirst/a-group.svg" width="260" alt="The house open, and the kitchen open in it"> |

On a wide window the two parts stand side by side, and a row opens in place there too:

<img src="todosfirst/a-wide.svg" width="900" alt="At desktop width: actions on the left, how things stand on the right">

## What it means

For a store's reading `r` at an instant:

```text
order(r)   = the rows of `todos open` for this store   (prices, then waits::readings)
past       = order(r), only the rows past their deadline
waiting    = order(r), only the rows that wait on another open todo and are not in past
next       = order(r), without past and waiting
stand      = the tree of the groups, each node with its level now
page(r)    = (past, next, waiting, stand)
```

The page filters the list and never sorts it. **The law:** the actions that the page lists are a
subsequence of `todos open`.

- **Ties are not shown.** Two rows that tie are equally good to do next. `todos open` breaks a tie the
  same way each time, so the rows do not swap.
- **A row that waits on another open todo** has passed its price to that todo. It stands under the
  closed line "Waiting · 2", and the todo that unblocks it says "Lets you: File the tax return".
- **A row that waits in words** ("Waits on: a reply") has passed its price to nothing. It keeps its
  place among the actions and shows the words.
- **The groupings go**, with their setting and its register `todos.by`, and so do the chips. One
  search field covers every todo, open ones first in the page's order. The mark `(unconfirmed)`
  stays on the row.
- **Long text.** A closed row ends its title with "…" after three lines. A goal stands on one line
  with its numbers; where they do not fit, the name is cut and the numbers never are.
- **An empty line is not drawn.** With nothing to do, the card says "Nothing to do now" and offers
  "Add a todo".

## A missed deadline

The red line "Past the deadline · 2" stands above the actions. A past row has no checkbox, because
one tap cannot say which of two things happened. It gives both levels ("The shelves are stocked 78%
in time, 60% if not") and has three buttons:

- **Done** asks for the day, up to today, with the deadline's day filled in. The goal's level under
  the field changes with the day. The completion carries that day, so a thing done late is done and
  its goal reads the `missed` level.
- **Not done** cancels the todo. The goal stays at its `missed` level.
- **New date** opens the date field, and the row goes back among the actions.

## Where the numbers come from

```rust
/// One todo's work for one goal, from the Prodrome's `Plan::moved_with`.
pub struct Lift { pub goal: Located, pub now: Level, pub then: Then }

pub enum Then {
    Open { done: Level },
    Due { done: Level, missed: Level },
}
```

A todo with no deadline has no `missed`, so no page can print one. The page computes none of the
numbers. The first number of a pair is the number that stands beside the goal in "How things stand".
For a goal with one todo, the second number is the level typed in the Edit sheet. Where another todo
of the goal was done since this level was typed, both count, and the number can be higher.

- *A deadline*: `The stall may trade 60 → 90%, 10% if missed`.
- *A pair that rounds to one number* prints one: `The kitchen works 55%`.
- *Two goals*: one line each, the larger rise first. With more, two lines and "and 3 more".
- *A todo that serves nothing* says "Serves no goal yet" and stands at the end.

`todos open` prints the same pair, from the same function:

```text
File the annual return    due 27 Dec    The household papers are filed 45 → 100%, 20% if missed
```

## The Edit sheet

The sheet is the one place where a person types what a todo does (`app/pages/src/editing.rs`, and
`serves.rs` for its goals). The list and the todo's own page open the same sheet. The drawing says
"With this done" where the sheet says "Once done".

<img src="todosfirst/a-edit.svg" width="260" alt="The Edit sheet: the todo's words, its deadline, and two goals with a level done and a level if missed">

- The todo has no percent of its own, and the two sliders of a repeating todo go.
- A todo has a deadline, or repeats, or neither. Three buttons choose which.
- A todo that repeats has "Repeats every N days" and no "If missed". Its course follows from the days
  alone: 1 just after it is done, 0.5 on the day it is due, 0 at twice the days. The sheet says
  "Each goal falls again until the next time."
- A goal's own level is set on its line in "How things stand", with a percent and a required reason.

## What the person sees

| State | What the person sees |
|---|---|
| just tapped | The row is gone, and the next action joins at the foot. "Settled today · 1" counts it. The notice reads "Done: Send the stall licence renewal… · Undo" for 8 s. |
| on its way, or kept while the box is out of reach | Nothing more. After 5 s the shell's mark reads "1 not sent yet". |
| refused | The row is back in its place with the box's reason. |
| done | Nothing more. In the opened pile, the row has its time and Reopen. |
| undone | The row is back in its place, and the count falls. |

| Just tapped | A row open | Past the deadline open |
|---|---|---|
| <img src="todosfirst/a-tapped.svg" width="260" alt="Just tapped"> | <img src="todosfirst/a-row.svg" width="260" alt="A row open, with its whole title"> | <img src="todosfirst/a-late.svg" width="260" alt="Past the deadline open: the first row asks for the day it was done"> |

The levels in "How things stand" move with the tap, because the tab's own fold holds the act. The
checkbox's target is the whole column at the left edge, away from the title, which opens the row.
"Add a todo" is a plus beside the magnifier, and the fixed bar goes.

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
- **Done, Not done and New date are words without an outline**, as every small button of the library is.
- **"Nothing to do now" is plain words in the card.** The drawing puts a dashed box around it.
- **The wide list shows five actions, and then "More actions"**, as the phone does.

## The page as built

A script drew these from the boxes and words of the running page over an invented store. The lines and
the words are the page's. A viewer without the app's fonts shows its own, and the small icons are
simplified.

| The first screen | The late ones, opened | A row, opened |
|---|---|---|
| <img src="todosfirst/built-first.svg" width="260" alt="The built first screen: five actions, then More actions"> | <img src="todosfirst/built-past.svg" width="260" alt="Past the deadline open: each late todo asks Done, Not done or New date"> | <img src="todosfirst/built-open.svg" width="260" alt="A row open, with its whole title, its detail and its acts"> |

| How things stand | The Edit sheet | The first screen, dark |
|---|---|---|
| <img src="todosfirst/built-stand.svg" width="260" alt="More actions, Waiting, and the three groups with their levels"> | <img src="todosfirst/built-edit.svg" width="260" alt="The Edit sheet: the todo's words, its deadline and its goals"> | <img src="todosfirst/built-first-dark.svg" width="260" alt="The built first screen in dark colours"> |

<img src="todosfirst/built-wide.svg" width="900" alt="The built page at desktop width: actions on the left, how things stand on the right">
