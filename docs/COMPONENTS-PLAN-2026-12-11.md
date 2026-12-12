# COMPONENTS-PLAN-2026-12-11: the interface parts as a small component library

The owner, 12-11: the interface parts are not designed, reusable components with a thought-out
UX, and some are buggy; truly reusable parts should live in Prosopon as generic tools. Also: the
pie already has motion, so motion must be rethought with Prosopon.

This plan reads the code at `origin/master` of 12-11 and pictures drawn at phone width. It changes
no code. It proposed five parts and a definition that every part obeys. It proposes no part that
it cannot justify with a defect or with a copy that exists today.

## Revision of 2026-12-12

A survey of widget libraries (Zag.js, React Aria, Radix, Base UI, Masonry, Brick, elm-ui, the WAI-ARIA
patterns and the Material and Apple guides) tested this plan against what a phone app needs. The
survey keeps the plan's model. It finds seven parts the plan lacks, six foundations it leaves open,
and four places where the machine model has no primitive that a widget needs. This revision:

- adds the seven parts and the six foundations to §3;
- adds the four gaps (layers, gesture, selection over keys, announce) as Prosopon stages with their
  laws (§5, "The four gaps");
- adds a measurement stage before any further motion stage, and states the rule that its numbers
  confirm or refute (§4, "Measure before moving");
- replaces the stage list (§5): the move to Prosopon comes third, so every later part is born there,
  and each stage after Prosopon's `#[derive(Part)]` is written with it;
- states what the plan skips, and why (§5, "What is skipped").

Status: stage 1 has merged (#271). Stage 2 is open as #275. Its text below says what it landed.

## 0. What was read, and how the pictures were drawn

- The pages (`app/pages/src`, 26,648 lines, 19,929 of production code), the shell and host
  (`web/src/view`, `web/src/shell`, `web/src/pages`), `web/static/style.css` (6,474 lines).
- Prosopon's `docs/DESIGN.md` at the pinned revision `8db7501`. The machines note
  (`docs/design-machines.md`) and its crates `clocked` and `scene` are **not** at the pinned
  revision: they are on Prosopon's master, 79 commits later. This plan reads the note at master
  and says where a stage needs the pin to move.
- The merged pull requests since 2026-11-11 (258 of them).
- **The pictures.** The rehearsal scenes (`app/pages/tests/rehearsal/*.json`) are the inputs the
  warm-up worker replays to compile wasm before a visit (`web/src/pages/rehearse.ts`). They do not
  draw a page, and `todos.json` holds no input at all (it is the empty list). So the pictures come
  from the method of the gallery (`web/e2e/shots.test.ts`): the real app in headless Chromium,
  against the fixture servers of `scripts/web-e2e.sh`, at the harness's phone size, 390 × 844 px,
  light theme. A scratch scene, not committed, took them, and measured each part's box beside it.
  - "Keyboard open" is emulated by a window of 390 × 470 px: the layout that a browser makes when
    the keyboard resizes the window. Chrome on Android resizes only the visual viewport by
    default; there the fixed bars cover more, not less, so the emulation is the kinder case.
  - "Slow stream" is Fast 4G (`FAST_4G` in `web/e2e/harness.ts`) with the cache and the service
    worker bypassed.
  - The pictures are not committed: a published PNG is not plain text (`publishedplaintext`).
    Each is named below by the file the scene wrote. The figures quoted beside them (`h=36`)
    are `getBoundingClientRect` heights in CSS pixels, from the same run.

| picture | state |
|---|---|
| `list-default` | the Todos list, as it opens |
| `list-opened-in-place` | a row opened in place |
| `list-long-opened` | a row whose title is 180 characters, with one 80-character word, opened |
| `list-many-bottom` | 21 open todos, scrolled to the end |
| `list-empty` | the second chain, which holds no open todo |
| `list-focus-tab6` | six presses of Tab from the top |
| `finder-open`, `finder-keyboard` | the search, filters and grouping; the same with the keyboard |
| `addsheet-open`, `addsheet-refused-empty`, `addsheet-keyboard` | the add sheet; its refusal; with the keyboard |
| `secretary-default`, `composer-keyboard-long` | the default conversation; a long question typed |
| `stream-slow-0700`, `stream-slow-2200` | the conversation 0.7 s and 2.2 s into a cold load on Fast 4G |
| `todo-default`, `todo-details-open` | a todo's page; its disclosures opened |
| `more-sheet` | the More sheet |

## 1. Inventory

Every part the pages draw today, read from the code. "Copies" counts the places that build the
part themselves rather than call one function; "forms" counts the different representations of
one state.

| part | where it lives (file: function) | copies | pages that use it |
|---|---|---|---|
| **Row of a list** | `todos.rs: Model::line`, `peek`; `mail.rs: row` with `mailrow.rs`; `chats.rs: row`, `found_rows`; `briefings.rs: row`; `memory.rs: row`, `fact`; `releases.rs: item`; `needsyou.rs: view`; `palette.rs: Row`; `todo.rs` `"linkrow"` | 10 | Todos, Mail, Conversations, Secretary search, Briefings, Memory, About, Needs you, palette, Todo |
| **Section and its heading** (a group card that folds) | `todos.rs: Model::card`, `card`, `flat`, `Face` | 1 (the root's sections since #264; `docs/CATEGORIESGONE-PLAN-2026-12-11.md` continues it) | Todos |
| **Disclosure** (anything that folds) | button + `aria-expanded` over a `BTreeMap<String, bool>`: `todos.rs` `grouphead`, `rowfold`, `rowmain`; button over an enum: `todos.rs: Find`, `findbtn`; `todo.rs: Fold` with `Details @toggle`; `Details @toggle` over a `bool`: `inbox.rs` `setupgroup`, `settledtoday`, `card.rs` `proposaldetails` (`Ui.details`); `Details {Open => bool}` with no event: `answer.rs: more`; uncontrolled `Details`: `answer.rs: source`, `briefing.rs` `why`, `conversation.rs` `roundfold` ×2, `message.rs` `why`, `secretary.rs` `streamprompt`, `thread.rs: block`; TypeScript: `web/src/view/disclosure.ts` (left-out line); positional restore: `web/src/pages/rested.ts` | 18 sites, 8 forms | Todos, Todo, Inbox, Settings, Conversation, Secretary, Briefing, Message, Thread, shell |
| **Choice** (one of N) and **toggle** (on or off) | `todos.rs: Model::finder` (states `segment`, category and kind `chipbtn`, group-by `pill`, three `chipbtn` toggles); `form.rs: chips` (category), `Pricing::view` (`segment`); `chats.rs` `chatfilter`; `mail.rs: accounts` (one of N as links, `aria-current`); `secretary.rs` `topiclink` (toggles, as links); `todo.rs` the group chips of the edit sheet (toggles, from the categoriesgone plan's stage 4a); `web/src/shell/nav.ts: themeRow`, `chainRow` | 13 sites, 6 CSS classes (`segment`, `chipbtn`, `pill`, `topiclink`, `themepick`, `chainpick`), 3 ARIA patterns | Todos (finder, add sheet), Todo (edit), Conversations, Mail, Secretary, shell |
| **Sheet** (a layer over the page) | `todos.rs: Model::sheet_view` (`picker addsheet`, `scrim`, `up: bool`); `sheet.rs: frame` (palette and shortcuts, `overlayscrim`); `secretary.rs` `topicsheet`; `web/src/shell/nav.ts: paint` (`moresheet`) | 4 | Todos, every page (palette), Secretary, shell |
| **Text field** | `form.rs: line`, `day`; `form.rs: Pricing::view` (a second date field, not `day`); `composer.rs: view` (`composebox`, a textarea); search: `todos.rs: finder`, `mail.rs: view`, `chats.rs: head`, `palette.rs`; `card.rs: reason`, `"secretvalue"`, `"noteline"`; `conversation.rs` `renamefield`; `secretary.rs` `topicfield`; `settings.rs` `paircode`; Typst field: `form.rs: Markup` drawn by `web/src/typst/editor.ts` | 14 | Todos, Todo, Mail, Conversations, Conversation, Secretary, Inbox, Settings, palette |
| **Refusal under a form** | `form.rs: refusal`; the same words again as a toast | 1 + toast | Todos, Todo |
| **The pie and the percent** (a value) | `chrome.rs: pie`, `percent`, `pct`; `todos.rs: worth_mark`, the opened row's `"mark"`; `todoparts.rs: value_mark`; `releases.rs: value`; `form.rs` `share`; `secretary.rs` the stream's progress; `todo.rs` header (`pct` as text); `web/src/view/pie.ts` (drawn by `parts.ts`), `web/src/shell/syncing.ts` | 9 | Todos, Todo, About, Secretary, Conversation, shell |
| **Loading mark and placeholder** | `chrome.rs: placeholder`, `inline_wait`; `todo.rs` an inline copy of `placeholder` (line 1211); `web/src/view/placeholder.ts`, `loadmark.ts` | 4 | every page |
| **Empty state** | `chrome.rs: empty`; `mail.rs` an inline `para("empty", …)` | 2 | Todos, Inbox, Briefings, Memory, Conversations, Secretary, Mail |
| **Proposal card** | `card.rs` (`Cards`, `Ui`, `Ev`, `Out`, `view`), shared | 1 | Conversation, Inbox, Settings |
| **Composer** | `composer.rs` (`Composer`, `Ev`, `Out`, `view`), shared | 1 | Secretary, Conversation |
| **Tab bar and More** | `nav.rs: Nav::of` (Rust) painted by `web/src/shell/nav.ts: paint` (TypeScript) | 1 | shell |
| **Toast** | `web/src/view/toast.ts` (`notice`, a machine in TypeScript), Prosopon's `Toast` port | 1 | every page |
| **Dates** | `zone.rs: when`, `when_ms`, `day_ms` (text); `form.rs: day` and `Pricing::view` (fields) | 1 text owner, 2 fields | every page |
| **Checkbox** | `todo.rs` checklist (native, inside its label), reprice | 2 | Todo |
| **Elapsed clock** | `chrome.rs: clock` → `parts.ts: elapsed` | 1 | Conversation |
| **Switch** | none: the app has no switch; on/off is a toggle button (`aria-pressed`) | 0 | — |

The two parts that are already shared machines, the composer and the card, show the shape this
plan generalises: a state, a closed `Ev`, a closed `Out` the page folds into its own effects, and a
`view` of the state (`composer.rs: effects`, `card.rs: Out`).

## 2. Defects, with evidence

Each defect cites a picture of §0 or a line of code. A defect with neither is not listed.

### Choice (C)

- **C1. Tapping the chosen category clears it, and Add then refuses.** `form.rs:33`, "a choice
  among chips: tapping the lit one clears it" (line 46: `next = if on { String::new() }`). The
  category is required (`todos.rs: Sheet::read`, "Pick a category."). The e2e harness works around
  it (`web/e2e/harness.ts: pickCategory`, "a tap on it clears it"). The categoriesgone plan's stage 4
  replaces these chips with a group picker that may be left empty, which retires the refusal; the
  hidden "tap again to clear" stays unless that picker is a `Choice` whose "none" is an option
  one can see.
- **C2. One meaning, four looks; two meanings, one look.** `finder-open`: "pick one" is a segmented
  bar (Open / Done / All), filled chips (category) and bold capitals (group by); "switch on" (Needs a
  look, Waiting, Dated) is drawn as the same outline chip as an unchosen category. `more-sheet`
  adds two more looks for "pick one" (`chainpick`, `themepick`), and the Mail page's accounts are a
  fifth, links marked `aria-current` (`mail.rs:388`).
- **C3. An exclusive choice says "toggle button, pressed".** Every button copy sets `aria-pressed`
  (`todos.rs:2078`, `2082`, `2091`, `2123`; `form.rs:47`, `324`; `chats.rs:405`; `nav.ts:21`, `60`).
  A screen reader announces six toggles where there is one choice of three; the radio pattern
  (`role="radiogroup"`, `aria-checked`) says what it is.
- **C4. The chain picker's segments overlap.** `more-sheet`: the three `chainpick` cells (each
  124 px, `more-taps.json`) draw their borders over each other (`style.css:2434–2448`), and the
  focused one's ring is cut.

### Disclosure (D)

- **D1. A restore can open the wrong fold.** `rested.ts:15–26` names a `<details>` by its order
  under the nearest `[data-key]` or `[data-proposal]`. In a conversation only the cards carry one
  (`card.rs:1138`); no round does, so every other fold of the page is named `||#n` by its order in
  the whole page. A fold that appears above the one the reader opened shifts every name after it:
  an "Earlier attempt" (`conversation.rs:1645`, drawn only for a round that has one), a new trace
  fold (`1651`), a turn's "…" menu (`answer.rs:91`). The kept place then opens whichever fold now
  holds the old index.
- **D2. Openness lives in the DOM for eight of the eighteen sites.** The uncontrolled `<details>`
  (`answer.rs:82`, `briefing.rs:131`, `conversation.rs:1645`, `1651`, `message.rs:371`,
  `secretary.rs:915`, `thread.rs:102`), and `answer.rs:91`, which draws `open` but hears no toggle,
  keep no state in the model. A node the painter makes again (a new key) is shut again, and #234
  had to read openness back out of the DOM (`rested.ts`).
- **D3. Eight forms of one state.** `todos.rs:692` `folds: BTreeMap<String, bool>`, `todos.rs:693`
  `opened: String` (`""` for none), `todos.rs:694` `up: bool`, `todos.rs:577` `enum Find { Shut,
  Open }`, `todo.rs:108` `enum Fold { Shut, Open }`, `inbox.rs:76–77` and `card.rs: Ui.details`
  (`bool`s), `answer.rs: more(open: bool)`, the DOM (D2) and `disclosure.ts`'s `Open` record. A
  `bool` or an empty string for a state is what `constructivemodel` forbids.
- **D4. Five chevron speeds.** `style.css` rotates a fold's chevron in 0.15 s (`.setupgroup`, 3592),
  0.18 s (`.why`, 1347; `.history`, 4225; `.rowfold`, 4989) and 0.22 s (`.pickerhandle`, 1687).

### Sheet (S)

- **S1. The Add button sits under the tab bar.** `addsheet-open`: with the sheet at rest the
  button spans 748–792 px and the tab bar starts at 788. After a refusal the sheet grows and the
  button spans 757–801, its last 13 px under the bar (`addsheet-refused-empty`). A later tap of the
  scratch scene on the body field was refused by the harness: "something covers `.draftbody` at its
  centre: `a.tab`".
  `docs/WEB-SPEC.md` §3 states the law ("No refusal of the add sheet is drawn under the phone's tab
  bar") and says no test checks it.
- **S2. With the keyboard open the bars stay.** `finder-keyboard`, `addsheet-keyboard`: of a 470 px
  window, the tab bar keeps 56 px and the add sheet's handle 52 px; the sheet's foot (418) is under
  the bar (414). Nothing in `web/src` reads `visualViewport`, and the viewport meta
  (`web/static/index.html:7`) names no `interactive-widget`.
- **S3. Four sheets, four closings.** Escape is handled by `secretary.rs:997` (`escape`), by
  `sheet.rs` (the palette), by the Todos page's key subscription (`todos.rs:1096`), and the More
  sheet closes on a click on the body (`nav.ts`); three scrims (`scrim`, `overlayscrim`, none for
  More). Focus is handed back by hand in `nav.ts: paint` and by `sheetletsgofocus` in the palette.
- **S4. The toast covers the sheet's next field and the list's last row.** `addsheet-refused-empty`:
  "Say what the todo is." is drawn inline (`form::refusal`) and again as a toast, and the toast
  covers "why this number". `list-many-bottom`: the toast covers the last row.

### Text field (F)

- **F1. The composer does not grow, and cuts its second line in half.** `stream-slow-2200`: a
  restored draft of 400 characters shows one line and the top half of the next; `composer-keyboard-long`
  shows only the last two lines. The textarea has `rows="1"` (`composer.rs:740`) and a `max-height`
  of 10.5 rem (`style.css:4011`) that nothing fills; the Typst field does grow, by its own code
  (`web/src/typst/editor.ts:133`).
- **F2. The finder's search is 36 px tall.** `finder-taps.json`: `h=36`; `style.css:4927` sets
  `min-height: 2.25rem` over `--tap`.
- **F3. Two date fields.** `form.rs:23` (`day`) and `form.rs:341` write the same date input; only
  one sets a label through the function.

### The pie and the percent (V)

- **V1. A list row shows the pie with no number.** `list-default`: every row is a pie and a title.
  `todos.rs:1908` puts the number in a `title` (hover only, so never on a phone). The decision
  `fulfilmentgradient` says "a list row shows a small pie … with the number beside it in ink".
- **V2. An opened row draws its value twice, in two formats.** `list-opened-in-place`: the row's pie,
  then a second pie with "13%" (`todos.rs:2005`, added by #253). The todo's own page says "86.0%",
  a tenth of a percent and no pie (`todo-default`; `pct` against `percent`, `chrome.rs:212–219`).
- **V3. The stream's progress pie wears the urgency colour.** `secretary.rs:876` draws "n of m
  rounds shown" with `pie(share)`, which is `Part::Pie { share }` (`part.rs:17`) drawn by
  `pie.fulfilled` (`parts.ts:112`): a progress of 10 % is drawn red. `pie.ts:9` says a progress
  wears the neutral accent "so a pull at 10 % never looks urgent"; `Part::Pie` has no field to say it.
- **V4. An unpriced row breaks the title column.** `list-many-bottom`: "UNPRICED Read the tenancy
  rules" starts its title 70 px to the right of every other title, since `worth_mark`
  (`todos.rs:1909`) puts a chip where the pie stands.
- **V5. The loading mark is a second drawing of the pie.** `loadmark.ts` draws its own circles
  (`r = 10.25`, `4.75`) and `style.css:4546–4594` its own stroke; `pie.ts` draws the design
  system's geometry (`EDGE = 0.067`). `designsystem` forbids a second definition of a mark.

### Other parts

- **R1. The opened row's buttons are 36 px tall.** `list-opened-taps.json`: Open, Done, Ask and
  Add a subtodo are `h=36`; `style.css:5166–5172` sets `.capsule, .rowacts .act` to 2.25 rem. #219
  raised three other controls to `--tap` and missed these.
- **T1. The active tab's word is cut on a 390 px phone.** `secretary-default`: "Secret…". The
  active tab adds a diamond (`nav.ts: tabLink`), and the word, 72 px wide, gets 64 px of its 78 px
  slot; #244 made the cut an ellipsis rather than an overflow.
- **E1. An empty conversation says nothing.** `secretary-default`: under the composer the page is
  blank; the stream has an empty sentence (`secretary.rs:803`), the conversation page has none.
- **L1. Three placeholders.** `chrome.rs:117`, an inline copy at `todo.rs:1211`, and
  `placeholder.ts` in TypeScript.
- **K1. The elapsed clock starts at the first draw, not at the round.** `parts.ts:27–29`:
  `from = known?.from ?? time.now()`. A conversation opened, or reloaded, during an answer counts
  from 0 s again.

### The same defect, fixed twice, in the last month

| defect | fixed in | where it remains |
|---|---|---|
| a thumb control below 44 px | #219 (`.cardact`, `.pill`, `.topiclink`, each with its own height) | `.capsule`, `.rowacts .act` (R1), the finder's search (F2) |
| a flex child that will not shrink, so a word overflows | #224 (one rule over 50 selectors, `min-width: 0`), then #244 for the tab bar alone | the active tab (T1) |
| openness and place of a page kept by hand | #234 (conversation, Inbox, todo, each wired to `restore.rs`; the open folds read from the DOM by position) | D1, D2 |
| the row's value mark | #210 (the folded peek clipped to one line), #253 (a second pie and a number in the opened row) | V1, V2, V4 |

Each row is one part with several copies. A fix to one copy leaves the others; that is
`oneowner`'s "repeated bugs in one area mean copies to delete".

## 3. What a component is

### Design note: how the lens would tackle it

- **Conal Elliott: say what it means first.** A component is a pure function from what the page
  lends it to a view tree, together with a closed sum of what that view can say. It has its own
  state only where nobody else owns that state; then it is a Moore machine on the event clock (its
  view is its reading) and the page holds it as a field. Motion is a function of time; it is a
  machine on the frame clock only where its state is read.
- **Evan Czaplicki: reusable views, not stateful widgets.** Four of the five parts below hold no
  state: their open, chosen or typed value is the page's, so the page's model stays the one truth
  and its laws still see it. The composer and the card, which do hold state, stay as they are.
- **Alexis King: parse, don't validate.** A choice holds its options and its chosen one as a type
  (`Required` cannot be empty); a share is a `Share` in [0, 1], made once at the reading's edge;
  open is `Fold::{Shut, Open}`, never a `bool`.
- **Justin Le and Edward Kmett: one general piece with laws.** One `Component` shape, one law kit
  that checks every part the same way (the draw is idempotent; every node with a handler has the
  thumb size; the events are closed; the view names no time).
- **The Rust maintainers.** The parts are functions and small enums in a crate that depends on
  `viewtree` alone, so Cargo itself keeps it free of any application type; nothing is
  `pub` that a page does not call.
- **What they would delete.** Every copy in §1's "copies" column, the six choice classes, the
  eight fold forms, `rested.ts`'s disclosure half, `disclosure.ts`, `loadmark.ts`'s geometry, the
  three scrims, the five chevron speeds.

### The definition

```rust
/// A part of a page. `Lent` is a reading of the page's state, borrowed for one draw (the lent store
/// of the machines note, §6). `State` is `()` unless the part owns a state nobody else does.
pub trait Component {
    type Lent<'a>;
    type State;
    /// What the part's nodes say: a closed sum, parsed at the DOM's edge by viewtree's handlers.
    type Ev: Clone;
    /// What the part tells its page: a decision, never an effect. The page folds it into its own
    /// effects, as `composer::effects` and `card::Out` do today.
    type Out;
    fn step(state: &mut Self::State, lent: Self::Lent<'_>, ev: Self::Ev) -> Vec<Self::Out>;
    /// The part's reading. It reads no clock.
    fn view(state: &Self::State, lent: Self::Lent<'_>) -> Node<Self::Ev>;
}
```

The page embeds a part as `C::view(&m.part, lent).map(Msg::Part)` and `Msg::Part(ev) =>
C::step(&mut m.part, lent, ev)`; this is `Program` one level down, and Prosopon's note §3 names
it: `Machine<Clock = Event> + Readout`.

### States, enumerated

| part | `Lent` | `State` | `Ev` | `Out` |
|---|---|---|---|---|
| `Choice<T>` | the options, `Chosen<T>` (`Required(T)` or `Optional(Option<T>)`), a label; each option is pressed (a button) or is a place in the address (a link) | `()` | `Pick(index)` | `Chose(T)`; none when the pick is the chosen one of a `Required` |
| `Toggle` | `On` or `Off`, a label; pressed or a place, as above | `()` | `Press` | `Became(On / Off)` |
| `Disclosure` | `Fold` (`Shut`, `Open`), the summary, the body (drawn only when `Open`) | `()` | `Flip` | `Became(Fold)` |
| `Sheet` | `Fold`, the body, `Inset` (the keyboard's height, from the host) | `()` | `Flip`, `Dismiss` (Escape, the scrim) | `Became(Fold)`; on `Shut`, a `Focus` back to the opener |
| `Field` | `Kind` (`Line`, `Lines { most }`, `Search`, `Day { min }`), the text, `Said` (`Quiet` or `Refused(words)`) | `()` | `Typed(text)` | `Typed(text)` |
| `Settle` (motion) | — | `Resting(Share)` or `Moving { from, to, since }` | `Set { to, at }`, `Frame { at }` | — (its reading is `shown(at)`) |

### Parts the survey adds

Each is a composition of what exists. Only the last three need a new primitive (§5, "The four gaps").

| part | `Lent` | `State` | `Ev` | `Out` |
|---|---|---|---|---|
| `Button` | a `Label`, `Availability` (`Ready`, `Pending`, `Unavailable(words)`) | `()`; the press comes from `Gesture` | `Press` | `Pressed` |
| `Toggle`, with a `Role` | `Role` (`Pressed`, `Switch`), the reading, a `Label` | `()` | `Press` | `Became(On / Off)` |
| `Checkbox` | the `Toggle` reading with a third value, `Mixed`, that only a page can set | `()` | `Press` | `Became(On / Off)`; a press on `Mixed` gives `On`, so `Out` cannot say `Mixed` |
| `Slider` | a `Label`, a `Share` (or a range), the words a screen reader reads (`aria-valuetext`) | one `Gesture` | `Drag`, `Key(Step / Page / Home / End)` | `Moved(Share)` while dragging, `Committed(Share)` on release |
| `ActionSheet` | a `Fold`, a `Label`, one to five actions, each a `Label`, a `Tone` (`Plain`, `Destructive`) and the page's value | a `Layers` slot | `Pick(index)`, `Dismiss` | `Chose(value)`, `Became(Shut)` |
| `RowSwipe` | the row, its actions at each edge; the same actions are buttons for a keyboard or a screen reader | one `Gesture` and one `Settle` over the offset | `Gesture` events | `Acted(value)` |
| `Selected<K>` | the keys in order, `Mode` (`One`, `AtMostOne`, `Many`), a `Label` | focus and the set of chosen keys | `Move(Dir)`, `Pick(key)`, `Reading(keys)` | `Chose(key)`, `Cleared`, `Needs(Pick)` |

- **Switch is not a new part.** It is `Toggle` with `Role::Switch`: `role="switch"` and a switch's look,
  where `Role::Pressed` gives `aria-pressed` and the chip. The settings rows use it.
- **The checkbox's third value is a reading, never a decision.** `Mixed` shows a parent whose children
  differ. A press never makes it, so a page cannot receive it.
- **An action sheet is a sheet over buttons.** It has `menu` and `menuitem` roles, arrow keys, and
  Escape. It replaces the "…" menu of `answer.rs:91`, which draws `open` and hears no toggle (D2).
- **A swipe is never the only way.** Each action of a `RowSwipe` also stands as a button, drawn in the
  opened row, so a keyboard and a screen reader reach it. The swipe and the button give one `Out`.
- **A slider's drag has no delay.** While the finger is down, the value follows it (`D = 0`, §4). On
  release the page's value is the committed one, and a pie that shows it settles.

### Foundations

Six things that every part uses. Each is one definition, so a part cannot go its own way.

| foundation | what we decide | how a mechanism holds it |
|---|---|---|
| **Spacing scale** | Six steps on a 4 px base: 4, 8, 12, 16, 24, 32 as `--space-1` to `--space-6`. A gap, a padding and a margin name a step. The type scale stays in Typst. | `scripts/web-static.sh` fails on a `padding`, `margin` or `gap` in `style.css` whose length is no token, as it fails on a motion time that is no token (§4). The count of literal lengths falls to zero, and the check then holds it there. |
| **Layers** | Overlays are an ordered list of layers, top first. The head takes Escape, Tab and focus. One scrim stands above the list's lowest modal layer. | Gap G1: a type and five laws (§5). It deletes three scrims and four Escape handlers (S3). |
| **Collection** | A list with a selection has unique keys, never positions. A selection is a type (`One`, `AtMostOne`, `Many`) and says if it may be empty. | Gap G3 (§5). It retires D1's positional names for every list. |
| **Press semantics** | One press for a pointer, a finger, a key and a screen reader. A drag off the target, a scroll or a cancel gives no press. A key repeat gives none. | Gap G2 (§5). It replaces law 3 as the owner of thumb size: the press owns the target, and law 3 checks its class. |
| **Toast timing** | A toast has a `Kind` and the kind sets its dwell: `Success` 2 s, `Info` and `Error` 5 s, `Loading` none until it ends. Time stops while the toast is touched, hovered or focused, and while the page is hidden. At most `N` toasts show, and a new one waits in a queue. | `Dwell` is `For(ms)` or `Until`. The pause is the `Timer` verb, stopped and started by events, so a law over event sequences can check it. A toast sits above the head layer and covers none of its targets (S4). |
| **Required labels** | A part that takes input (`Button`, `Toggle`, `Choice`, `Field`, `Slider`, `Selected`) has a `Label` in its `Lent`, and `Label` has no empty value. A part drawn as an icon names its label for the screen reader. | A `Label` is made once, from non-empty words, at the edge (King). A part with no label does not compile. |

`--tap` stays the one thumb size. Its value is `--m-tap`, 2.75 rem, which is 44 px: WCAG 2.5.5's
enhanced size and Apple's 44 pt. Material uses 48 px. We keep 44 px and write it in the rule, so a
part cannot go below it, and the laws read the token.

### Laws, one kit for every part

`components::laws`, run by each part's standing test (AGENTS.md §8 asks a standing test for laws):

1. **The draw is idempotent**: two views of one `(State, Lent)` diff to no patch.
2. **The events are closed**: every handler in the view yields an `Ev` that `step` takes.
3. **Thumb size**: every node with a click or input handler carries the class whose rule sets
   `min-height: var(--tap)` (no per-part height; R1, F2 cannot recur).
4. **No time in a view**: `view` takes no instant, so the resting state is drawn without a clock.
5. Per part: a `Required` choice always has exactly one `aria-checked="true"` and picking it emits
   nothing (C1); `aria-expanded` equals `Fold` and two flips are the identity (D3); a shut sheet
   holds no focus and Escape on it does nothing (S3).

### UX decided once

- **Touch**: one class (`tap`) carries `--tap`; law 3 checks it.
- **Focus**: one `:focus-visible` rule; a part moves focus only by an `Out` the page turns into
  `Effect::Focus`, and a sheet lets go of its own field first (`sheetletsgofocus`).
- **Folding**: the page owns `Fold`, keyed by what the fold is about (a group's id, a round's index
  and kind), never by position; a page that keeps its place keeps the keys (`restore.rs`), so D1
  cannot happen.
- **Motion**: one token per kind of motion (`--motion-press`, `--motion-fold`, `--motion-sheet`,
  `--motion-settle`), each with a reduced-motion rest; §4.
- **Empty and error**: a part over a `Reading<T>` draws loading, error and empty through
  `chrome::status`, and the empty sentence is a required argument, so no list is blank (E1).
- **Look**: a part names classes, never colours (`designsystem`). Its CSS is one block per part
  over the design system's roles (`--accent`, `--ink`, `--rule`, `--tap`).

## 4. Motion

### Inventory

| # | motion | where | driven by |
|---|---|---|---|
| 1 | the loading mark fills and fades, looping | `loadmark.ts`; `style.css:4546–4594` (`loadmark-fill`, 2.4 s, infinite) | CSS keyframes on `stroke-dasharray` (painted on the main thread) |
| 2 | a placeholder appears after 300 ms | `style.css:4433–4448` (`placeholder-in`) | CSS animation with a delay |
| 3 | a fold's chevron turns | `style.css` 1347, 1687, 3592, 4225, 4989 | CSS transitions, 0.15 to 0.22 s |
| 4 | the add sheet slides up | `style.css:1735` (`.picker`, below 62 rem) | CSS transition on `transform` |
| 5 | a card's border and ground on press | `style.css:836` | CSS transition, 0.12 s |
| 6 | the send button fades in | `style.css:4039` | CSS transition, 120 ms |
| 7 | the stream draws its rounds a slice a frame, and its progress pie grows | `slices.rs`; `secretary.rs:333`, `conversation.rs:519` (`frames(Ask::Slice)`); the pie at `secretary.rs:876` | `Sub::Frames`: a whole page step per animation frame, with the state in the page (`Slices`) |
| 8 | the elapsed clock counts seconds | `parts.ts:25–38` | `setInterval` of 1 s, its start in a TypeScript map |
| 9 | the toast dwells, then goes | `web/src/view/toast.ts` | a machine in TypeScript with a `setTimeout` |
| 10 | the sync bar's pie | `web/src/shell/syncing.ts` | none: each update replaces the node, so the pie jumps |

### The model

Prosopon's note (§1, §8) separates a **behaviour**, a function of time with no state anybody
reads, from a **machine** on a clock, whose state a reading exposes. It also says that `Frames`
and `At` "become behaviours the painter samples". Applied here:

- A machine on the frame clock is stepped only by ticks the runner makes, and the draw reads its
  reading. Its resting state is drawn without the clock. A skipped or late frame gives the same end
  state, because the reading at an instant is a closed form of the instant and of the state's last
  event, not a sum of steps.
- There are two runners in a browser. **The style engine** runs a transition or an animation of
  `transform` and `opacity` on the compositor, beside the main thread. **The host's frame loop**
  (`requestAnimationFrame`) runs on the main thread. A motion of nothing but a transform or an
  opacity, which no part reads, goes to the style engine; the part's view draws only its resting
  state (a class, an attribute), so it names no time (law 4). A motion whose value means something
  (a share) is a Rust machine, held by the host and stepped by its frame loop. This split is the
  plan's first reading. Stage 4 tests it on a phone (below), and its expected rule moves a layer's
  transform from the style engine to a `Behaviour` that the scene samples.
- **No page steps per frame for motion.** `stepbench` (`scripts/web-e2e.sh stepbench`, CPU
  throttled 4×, three runs, this branch) puts one Todos page step at a median of 2.9 ms and a
  slowest of 77.4 ms on the fixture's 8 todos; the Inbox's slowest is 103.8 ms. A frame is 16.7 ms.
  A page step per frame would drop frames on the list the owner opens most. Motion 7 is the one
  exception, and it is not motion: each frame's step is the work (it draws more rounds).

### Measure before moving

The model above, and the figures that support it, are measured on a desktop. Prosopon's machines note
(§10) reports a recompile of 0.5 to 0.7 ms and a draw of 0.3 ms, native and off the frame path. No
figure exists for a phone, in a browser, with Typst as WebAssembly. A rule that decides how every
later motion stage works must not rest on those figures. So stage 4 measures first, and no stage
that adds motion starts before it reports. #275 is the one exception: its pie is an SVG attribute that
a Rust `Settle` sets each frame, and no Typst work stands on the frame path (§5, "#275 against this
revision").

**The expected rule.** The measurement can confirm it or refute it.

1. *Typst typesets what is read.* A number, a title and a label are typeset when their value changes,
   never per frame.
2. *Motion is a transform or a parameter that the scene samples each frame from a `Behaviour`.* The
   page names no time, and no page steps per frame.
3. *A continuous change of shape is a scene primitive.* A pie that sweeps is an arc that the scene
   draws from a share, with Typst only for the number beside it.

**What is measured.** On a phone, in the browser (Chrome on Android, with the module served as the
app serves it), with a scratch scene that is not committed:

| quantity | how |
|---|---|
| first compile | from the call to the first drawn frame, with the Typst module already instantiated, then with a cold start. Both are reported, each with its own label. |
| recompile of one changed value | one number in a page of the size of the Todos list's row, 30 times in a row after a warm-up |
| a pie that sweeps for 300 ms, three ways | (a) one typeset layer, moved, scaled and faded by the scene each frame; (b) the pie typeset again every frame; (c) the arc drawn by the scene as a parametric shape from a `Behaviour` of the share, with Typst only for the number |

Variant (a) cannot sweep an arc, since a transform of a finished picture changes its place, size and
opacity and nothing else. It is in the test for a different reason: it is the cost of the transform path
alone, so (c)'s cost can be split into the transform and the shape. The sweep is compared between (b)
and (c). If (a) alone gave the picture the design needs, for example a pie that appears by scaling
and fading, the plan would have no use for (c) there.

**What is reported.** For each variant, over at least 30 sweeps, run alternately with each other
and not one block after another (`alternatebenchruns`): the frame time (p50, p95 and the slowest, in
milliseconds from `requestAnimationFrame` to the next), and the number of dropped frames. A dropped
frame is a frame that took more than 1.5 times the display's frame interval. The report names the phone,
the browser version, the display's refresh rate and the thermal state (a first sweep and a sweep after
two minutes of load). A run on a desktop with a 4× CPU slowdown is labelled "emulated" and does not
confirm the rule. It makes the result provisional until a run on a phone.

**How the numbers decide.** The test is stated before the numbers, so it cannot be fitted to them. A
variant *holds* if its p95 frame time is at most 70 % of the display's frame interval (11.7 ms at
60 Hz) and fewer than one frame in 18 drops.

| result | the rule |
|---|---|
| (a) and (c) hold, (b) fails | The expected rule stands. The scene gains `Affine` and opacity when the first stage needs them (below), and an arc primitive when the first shape needs it. |
| (b) holds | Typesetting is fast enough for a short sweep. The rule loses its first clause for the pie only: we keep one mechanism if it is simpler (`fewerconcepts`). `Affine` and opacity stay where a whole layer moves (a sheet, a swipe). |
| (c) fails or is no faster than (a) | A change of shape stays an SVG parameter that the host sets, as #275 does. The scene gets no arc. |
| (a) fails | The scene's transform costs more than the style engine's. Layers and swipes keep CSS transitions on `transform` and `opacity`, and the scene gets no `Affine`. `Settle` stays for values. |

The stage's pull request carries the figures and the chosen rule, and a `Lesson:` line so that the
maintainer can record the rule as a decision. The scratch scene stays out of the tree, as the pictures
of §0 did.

### Result of stage 4, 2026-12-12: emulated, provisional until a phone run

No phone was reachable, so this is the "emulated" run that the stage describes. It confirms nothing
until a phone repeats it. The numbers below are the whole of what was measured; the test above is
unchanged.

**Setup.** Desktop `HeadlessChrome/158.0.0.0` (Linux x86_64, no GPU), 4 cores of an Intel Xeon at 2.3 GHz
shared with the container, the main thread slowed 4× by `Page.throttle(4)` (`Emulation.setCPUThrottlingRate`)
of `web/e2e/cdp.ts`, the harness that `stepbench` uses. The display runs at 60 Hz: 120 idle frames have a
median interval of 16.7 ms, so a dropped frame is one over 25 ms. The module is the one the app builds
(`suzatary-typeset-wasm`, 19.98 MB raw, 5.96 MB brotli), served from loopback with `Content-Encoding: br`
and no cache. `stepbench` itself needs the built `suzatary serve` fixture, which this scene does not use.
The scratch scene is a page, a small server and a driver in a directory outside the tree, plus a scratch Rust
crate that runs Prosopon's `scene` (`Behaviour`, `time`) and `components` (`Settle`, `Share`) as WebAssembly.
Its commands are in the pull request. Prosopon's `Item` has no arc, so (c)'s arc is that crate's own: the
`Behaviour` of the share is sampled at the frame's time, and the arc is a path string that the page sets as an
SVG `d` attribute. Typst for (a) and (b) is a pie drawn with `html.frame`; for (c) it is the number only.

**First compile**, one Todos-sized row (title, two lines of detail, mark, percent, two buttons), five runs each,
at 4×. From the call to the second animation frame after the DOM write:

| start | runs (ms) | median | of which |
|---|---|---|---|
| module already instantiated | 361, 368, 532, 558, 645 | 532 | compile 316–565, first paint 46–82 |
| cold start (fresh browser: fetch, instantiate, compile) | 643, 670, 727, 879, 1165 | 727 | fetch and instantiate 399–736, compile 173–376, first paint 17–52 |

**Recompile of one changed number** in that row, 30 times after 5 warm-up compiles: compile p50 6.3 ms, p95
8.9 ms, slowest 9.2 ms; compile plus writing the HTML p50 7.1 ms, p95 10.4 ms, slowest 10.7 ms. The machines
note's native figure is 0.5 to 0.7 ms.

**The sweep**, 300 ms, 60 Hz, 30 sweeps a variant in each phase, run in alternation with the starting variant
rotating each round. Frame time is requestAnimationFrame to the next; *work* is the main-thread time of the
frame's own callback, which the second reading below needs.

| variant | phase | frames | frame p50 | frame p95 | frame slowest | dropped | work p95 | work slowest |
|---|---|---|---|---|---|---|---|---|
| (a) one layer, moved | before load | 553 | 16.7 | 16.7 | 16.8 | 0 | 1.1 | 6.7 |
| (b) typeset each frame | before load | 527 | 16.7 | 16.7 | 333.3 | 1 | 12.0 | 319.6 |
| (c) arc from a `Behaviour` | before load | 543 | 16.7 | 16.7 | 33.3 | 1 | 3.3 | 26.7 |
| (a) | after 2 min of load | 549 | 16.7 | 16.8 | 16.8 | 0 | 2.4 | 5.3 |
| (b) | after 2 min of load | 548 | 16.7 | 16.8 | 16.8 | 0 | 8.6 | 11.1 |
| (c) | after 2 min of load | 548 | 16.7 | 16.8 | 16.8 | 0 | 2.1 | 6.0 |

The load was 336 further sweeps, about two minutes. A phone's thermal state cannot be emulated, so this
column says only that the engine had warmed. The slowest frames before load are the first Typst compile of
that tab (the sweep that began with (b) paid it).

**A first sweep**, each variant in a fresh tab, three times, so that the tab's first compile falls inside it:
every one of the nine has a frame of 183 to 433 ms (slowest per run, (a) 333, 433, 350; (b) 367, 267, 267;
(c) 350, 183, 217) and drops 1 or 2 frames. (a) and (c) need Typst for one layer or one number, and they pay
the same compile.
A second full run, which recorded frame times only, gave the same for (a) and (c), and for (b) before load 50
dropped frames of 491 (one in 9.8) where this run has 1 of 527; after load it had 5 of 540. (b) before load is
not stable between runs, which says it sits near its limit.

**Applying the test.** Read literally, no variant holds: a frame time taken from requestAnimationFrame to the
next cannot be under the display's interval, so every p95 is 16.7 ms or more against a limit of 11.7 ms. The test
cannot tell the variants apart as it is written, and the writer of §4 most likely meant the work in a frame, so
the table also shows that reading (work p95 at most 11.7 ms, fewer than one frame in 18 dropped). It is this
stage's reading and the maintainer may overrule it. By it, (a) and (c) hold in both phases and in both runs. (b)
fails before load (work p95 12.0 ms, and 50 drops in the other run) and holds after load (8.6 ms, which is half a
frame and leaves nothing for the page).

**The rule.** The first row of the decision table: (a) and (c) hold, (b) fails. The expected rule stands, and
stays provisional. The third row says "(c) fails or is no faster than (a)"; (c) is not clearly faster than a
bare transform (work p95 3.3 and 2.1 ms against 1.1 and 2.4), and cannot be, so this stage reads that
clause as a comparison of (c) with (b) and does not apply it. If the maintainer reads it the other way, the
arc stays an SVG parameter, as #275 does.

**One finding the table has no row for.** The first Typst compile in a tab holds the main thread for 0.3 to 0.6
s at 4×, and every variant paid it, (a) and (c) as well as (b). Typst for a motion must be on the page before
the motion starts. A browser has no worker for it today, so a scene's typesetter clock is the main thread's; the
rule is then that the motion starts after its layer is shown, and the first stage that adds motion tests that.

**What this run cannot say.** The throttle slows the main thread and nothing else: no GPU, raster or
compositor thread, so (a)'s cost in particular is a lower bound. The phone's wasm tier-up, memory and display
(60 or 120 Hz) are its own, so the phone run reports its own interval and thresholds.

Lesson: the first Typst compile in a tab blocks the main thread for 0.3 to 0.6 s at 4×, so a motion starts only
after its Typst is shown; after that, a layer's transform and a scene-drawn arc cost 1 to 3 ms a frame and a
pie typeset every frame costs 6 to 12 ms (emulated, provisional until a phone run).

**The scene gains `Affine` and opacity, with laws, when the first stage needs them.** That stage is
the sheet (stage 8), whose offset and scrim opacity are the first motion that moves a whole layer.
The item sum gains a transform and an opacity as one wrapper, and the laws are:

1. `Affine` is a monoid: the identity is a unit, and composition is associative.
2. An `Opacity` is a number in [0, 1], made once where it enters (as `Share` is). It cannot be made
   from a number outside the range.
3. `hit` through a transform: a point is in a transformed item exactly when its inverse image is in the
   item. A point that `hit` found before the transform, moved by the same transform, is found after it.
4. An item at opacity 0 is not drawn and holds no point, so a sheet that has faded out catches no tap.
5. The draw is idempotent: two draws of one scene at one instant diff to no patch.
6. A transform and an opacity that a `Behaviour` gives are read at the instant of the frame, so a late
   or a skipped frame ends in the same place (as `Settle`'s law 3).

### Each motion, restated

Rows 3 and 4 name the style engine, as the first reading above does. Stage 4's result can move them to
the scene.

| # | in the model | what replaces it | deleted | tested by |
|---|---|---|---|---|
| 1 | a behaviour: share(t) = loop((t − since) / 2.4 s), at rest a fixed share | the loading mark becomes the pie (`Part::Pie` with `Motion::Spin`), animated by one keyframe on the pie's own fill; at rest (reduced motion) the pie half full, as now | `loadmark.ts`, the `.loadring` and `.loadfill` geometry | the static check below; the pie's Rust view law 4 |
| 2 | a behaviour: shown(t) = t ≥ since + 300 ms | unchanged; its fade takes `--motion-press`, and its 300 ms delay, a wait and not a motion, stays | the literal duration | the static check |
| 3 | `Disclosure`'s angle, a behaviour of its `Fold` | one rule `.fold > .chevron` with `--motion-fold` | four of the five transitions | law 4 on `Disclosure`; the static check |
| 4 | `Sheet`'s offset, a behaviour of its `Fold` | one rule with `--motion-sheet` | `.picker`'s own transition | the same |
| 5, 6 | press feedback | `--motion-press` | the literals | the static check |
| 7 | a machine on the frame clock (`Slices`) whose reading (`shown`) the draw reads; the runner is the page's `Frames` source | kept; the pie it draws becomes `Kind::Neutral` (V3) | — | the existing proptest in `slices.rs`, and one more: a whole `Slices` asks no frame |
| 8 | a behaviour of the round's start, sampled at 1 Hz on the `At` clock | the part carries `since` from the reading; the host samples it | the `clocks` map in `parts.ts` | a Rust law: the part's props are the same at two instants |
| 9 | a machine on the event clock with an `At` timer | kept (it is a machine already) | — | its tests |
| 10 | a `Settle` (below) | the sync pie settles to each new share | — | `Settle`'s laws |

The static check is one more rule in `scripts/web-static.sh`: every `transition` and `animation` in
`style.css` names a `--motion-*` token, and every token has a reduced-motion value of 0. It is a
check on a file, as the cast ceiling is.

### The worked example: the pie

**What it means.** A pie shows a `Share`, a number in [0, 1], and a `Kind`: `Judgement` (a todo's
fulfillment, drawn on the fulfillment gradient) or `Neutral` (a progress, drawn in the accent). When
the share it shows changes while the person watches (a sync at 40 % then 55 %), the pie settles from
the old share to the new one over `D = --motion-settle` (200 ms), eased; when nothing changes, it
is still and draws its share. When the person drags the value (the add sheet's price slider), the
pie follows at once: direct manipulation never lags, so that pie has `D = 0`.

**The machine.**

```rust
pub enum Settle {
    Resting(Share),
    Moving { from: Share, to: Share, since: Instant },
}

impl Settle {
    /// A new share, told at `at`. A pie that is moving starts from where it is now, never from where it began.
    pub fn set(&mut self, to: Share, at: Instant);
    /// One tick of the frame clock, from the runner alone. Moving becomes Resting(to) once `at >= since + D`.
    pub fn frame(&mut self, at: Instant);
    /// The reading the draw reads: a closed form of the state and the instant.
    pub fn shown(&self, at: Instant) -> Share;
    /// Whether the host must keep asking for frames: only while Moving.
    pub fn moving(&self) -> bool;
}
```

`shown` is `to` when `Resting`, and `from + (to − from) · ease(min(1, (at − since) / D))` when
`Moving`; `ease` is the design system's easing, written once in Rust.

**Who holds it, and who ticks it.** The page holds only the target share, in its model, as it does
today: its view draws `Part::Pie { share, kind }` and names no time. The host's pie (the part
drawn by `parts.ts`) holds one `Settle` per pie node, as a class of the views module made by
viewtree's `export_machine!` (the door the onscreen fold uses today, `lib.rs:193`). On new props it calls `set`;
while `moving()` it asks one animation frame, calls `frame(now)` and draws `shown(now)`; when
`Resting` it asks no frame. So the resting pie is drawn without the clock, the runner is the
host's frame loop alone, and no page steps. A pie drawn for the first time starts `Resting` at its
share: a page that opens does not animate its pies from zero.

**Laws, over ticks** (proptest over random increasing tick sequences; a law over sequences, so run
once at 20,000 cases before ready and kept at the suite's default count, `lawsat20000`):

1. *Rest*: from `Resting(s)`, any ticks leave `Resting(s)`, and `shown` is `s`.
2. *Arrival*: after `set(to, at)`, any tick sequence whose last tick is at or after `at + D` ends in
   `Resting(to)`, whatever ticks were skipped or late.
3. *Path independence*: `shown(t)` after ticks t₁ < … < tₙ ≤ t equals `shown(t)` after no tick.
4. *Bounded and monotone*: while moving, `shown` stays between `from` and `to` and moves only
   towards `to`.
5. *No jump on a retarget*: `set` during `Moving` at `a` makes the new `from` equal the old
   `shown(a)`.
6. *Reduced motion*: with `D = 0`, `set` lands in `Resting(to)` at once.
7. *Reading purity*: `shown` k times changes no later reading (the note's `reading_is_pure`).

**What is deleted.** `loadmark.ts` and its CSS geometry (V5): the loading mark is the pie, spinning.
`pie.fulfilled` and `pie.view`'s two doors become one `Part::Pie { share, kind }`. The second pie of
the opened row (V2). `syncing.ts` keeps drawing its line, through the same pie host.

**What it costs.** One `Settle` step and one SVG attribute write per moving pie per frame,
against a page step of 2.9 ms (median, Todos, 4×). #275 measured a `Settle` frame at 0.012 ms (a
`Frame` step and a `Shown` read through the module's JSON door, 20,000 in a row, 4× CPU), below the
estimate of 0.05 ms made here.

**When Prosopon's `clocked` is pinned (stage 3).** `Settle::frame` takes `clocked::Tick<Frame>`, which only a
runner makes, instead of an instant; until then the instant is the host's `performance.now()`, and
the tick's unforgeability is a convention of the one caller, `parts.ts`.

## 5. The library

### What is generic, and what stays

| part | where it goes | why |
|---|---|---|
| `Choice`, `Toggle` | Prosopon `components` | names no application; 13 copies |
| `Disclosure` | Prosopon `components` | names no application; 18 sites, 8 forms |
| `Sheet` | Prosopon `components` (its keyboard inset is a new host input, `Inset`, in Prosopon's `sources.ts`) | names no application; 4 copies |
| `Field` | Prosopon `components` (its growth is the painter's, taken from `editor.ts:133`) | names no application; 14 copies |
| `Settle` | Prosopon `components`, then on `clocked`'s `Tick` (stage 3) | a machine of motion over a share; names no application |
| `Button`, `Slider`, `ActionSheet`, `RowSwipe`, `Selected<K>`, `Checkbox`, `Role::Switch` of `Toggle` | Prosopon `components`, born there | they name no application; §3 lists each |
| `Layers`, `Gesture` | Prosopon, beside `Pool` and the host's pointer input | the gaps G1 and G2 (§5) |
| `Announce` | Prosopon's local verbs, beside `Toast` and `Focus` | gap G4 (§5) |
| the component law kit | Prosopon `components::laws` | the laws of §3 |
| the pie and the percent | **stays**: one function, `chrome::value`, in core | its geometry is the design system's and its colour the fulfillment gradient's, both the application's |
| the section and its heading | **stays**, on `Disclosure` | it is the Todos page's grouping; it is the library's first user (stage 7) |
| rows, the proposal card, the composer, the editor | **stay** | their content is the application's; they use the parts above |
| the tab bar, More, the left-out line, the sync bar | **stay**, in TypeScript | the shell's bar is not a program; until it is, `nav.ts` and `leftout.ts` use the parts' classes and roles (the radio pattern, the fold's chevron), not their Rust |
| the toast | **stays** | already a machine, and already Prosopon's port |

Parts this plan does **not** propose, for want of a defect or a second copy: a row component (rows
share only their thumb size and their fold, which the parts above carry) and a date display (one
owner already, `zone.rs`). The survey changed two earlier entries of this list. A switch is a
`Role` of `Toggle`, so it adds no part. A list cursor has two copies (`todos.rs` and `palette.rs`),
and it is `Selected<K>` (gap G3), which also serves a list that has a selection.

### Where the crate lives

Stages 1 and 2 were born in core, as `app/components`, because core's pin of Prosopon then lagged its
master by 79 commits. That reason is gone: the pin is now `3e3b99a`, and every part from here on is
generic. So stage 3 moves `app/components` to Prosopon whole, once. Each later stage is a Prosopon
pull request (the part, its laws, its CSS structure) and then a core pull request that adopts it and
deletes the copies. A part born in core would only be moved again.

Stage 3 starts by listing what the pinned revision holds: `clocked`, `scene`, the machines note and
`#[derive(Part)]`. If the revision lacks one, stage 3 moves the pin to a revision that holds it. If
`#[derive(Part)]` has not merged by then, stage 3 takes the pin without it, and the first stage that
needs it (stage 8) moves the pin again.

### Composition, after `#[derive(Part)]` merges

A Prosopon session is building `#[derive(Part)]`. A struct of machines is then a machine of structs:
its events go to the field that owns them, and its `Readout` is the product of its fields' readings.
`Keyed<K, M>` is one machine per key, and `reconcile(keys)` makes the family match a new reading:
it adds the keys that came and drops the keys that went. We write each stage after it merges
with it, and we follow the merged API where it differs from the names here. The rule is:

> **No stage reads a child's state.** A parent sees a child through the child's `Out` and its
> `Readout`, never through a field of its state. If a parent needs a child's value, the child's
> reading carries it, or the page lends it.

A part that holds a state is a struct: `Slider` holds a `Gesture`; `RowSwipe` holds a `Gesture` and a
`Settle`; `Layers` holds a `Keyed<LayerId, M>` and an order; `Selected<K>` holds a `Keyed<K, Mark>` and
a focus. A part with no state of its own (`Button`, `Choice`, `Toggle`, `Disclosure`) stays a view
over what the page lends.

### The four gaps

The machine model has four places where a widget needs something it has no primitive for. Each is a
Prosopon stage with its laws, and each law is one the existing kit can run (`clocked::laws` style
functions, proptest over sequences). A law over sequences runs once at 20,000 cases before a stage is
ready, and stays at the suite's default count (`lawsat20000`).

**G1. Layers: an ordered stack.** *Stage 8.*

- *Why.* `product!` has a fixed order, and `Pool<M, N>` has slots in index order with no top.
  `Scene::hit` already orders pointer hits (the last drawn region that holds the point wins), so
  pointers need nothing new. Focus and keys have no order. That is why S3 has four closings and
  three scrims.
- *Meaning.* A finite list of layers, top first. An entry is a `LayerId`, a `Modal` or `Floating` tag
  (a sum, not a flag), and the opener to give focus back to, over a `Keyed<LayerId, M>`.
- *Events.* `Push(id, opener)`, `Pop`, `Remove(id)`, and `Key(key)` that goes to the head.
- *Laws:*
  1. Escape and Tab go to the head alone.
  2. `Pop` after `Push(id, opener)` gives focus back to `opener`, so `Push ; Pop` is the identity on
     focus (S3).
  3. A layer below a modal head holds no focus and receives no key.
  4. The toast layer sits above a sheet and claims no region over the head's targets (S4).
  5. `reset` empties the stack and leaves focus on the page.
  6. `Remove(id)` of a layer that is not the head leaves the head and focus where they were. (Added:
     the survey names `remove` and gives it no law.)
- *Size.* One type and six laws. It deletes three scrims and four Escape handlers.

**G2. Gesture: a press and a drag, from pointer input.** *Stage 5.*

- *Why.* Parts take DOM events (click, input). Pointer down, move, up, cancel and scroll are an input
  that no part owns, and law 3 measures size and not meaning.
- *Meaning.* A causal transducer on the event clock, from a stream of pointer events and keys to a
  stream of `Option<Gesture>`, where `Gesture` is `Press`, `Drag { from, to }` or `Release { velocity }`.
  It is a Mealy machine with the states `Idle`, `Down { at, origin }`, `Dragging { origin }` and
  `Cancelled`. Its target is `Scene::hit(origin)`. The edge parses the browser's events once into
  one closed sum of pointer events, and nothing else reaches the machine.
- *Laws:*
  1. A down and an up inside the target, with a move below the slop distance, give exactly one `Press`.
  2. A move past the slop, an exit from the target, a scroll or a cancel gives no `Press`.
  3. Enter or Space on a focused node gives the same `Press`. A key repeat gives none.
  4. Replay: recorded pointer events give the same gestures (`replay_is_exact`).
  5. While dragging, the driven value follows the pointer with no settle (`D = 0`). On release it
     passes to a `Settle`.
  6. A second pointer that goes down while one is down cancels the first. (Added: the survey does not
     say what a second finger does.)
- *Serves.* `Button`, `Slider`, a sheet's drag to dismiss and `RowSwipe`. It is the one owner of the
  touch target, and law 3 of the kit checks its class.

**G3. Selection over a keyed reading.** *Stage 9.*

- *Why.* The items of a list come from a reading of the store, not from a `Pool`. The selection and the
  focus belong to the page, and they must survive a new reading.
- *Meaning.* For keys in order `K`, the state is `(focus: Option<k ∈ K>, sel)`. `sel` is `One(k)`,
  `AtMostOne(Option<k>)` or `Many(Set<k>)`. React Aria's `selectionMode` and `disallowEmptySelection`
  become a type, as `Chosen<T>` already is for `Choice`.
- *Operation.* A new reading `K'` restricts: `sel ∩ K'`. In the keyed family this is `reconcile`. The
  focus moves to the nearest surviving neighbour in `K`'s order, or to `None`.
- *Laws:*
  1. `sel ⊆ K` and `focus ∈ K` after any reading.
  2. Restriction is idempotent, and two readings in a row give their intersection.
  3. A reorder of `K` changes neither `sel` nor `focus`.
  4. Arrow keys change only `focus`. Space and Enter change only `sel`.
  5. `One(k)` with `k ∉ K'` is a decision for the page, `Needs(Pick)`. The reading does not pick a
     new key, as the store does not pick a winner.
- *Effect.* It retires D1 for every list and not only for folds. The two list cursors (`todos.rs` and
  `palette.rs`) become instances of it.

**G4. Announce: a host verb, not a primitive.** *Stage 10.*

- *Meaning.* `Announce { words, politeness: Polite | Assertive }`, a local verb beside `Toast` and
  `Focus`. The host keeps two live regions, one for each politeness, in the document from the start.
- *Law.* The same words twice in a row are announced once. `reset` forgets the last words.
- *Uses.* A new round in a conversation, a refusal (assertive) and a toast (`Error` is assertive, the
  other kinds polite).

No other gap was found. Presence, the scrim, a typeahead buffer, a toast's dwell and pause, the
chevron and the loading mark are compositions of `Settle`, `Behaviour`, `Prev`, `Timer`, `Pool` and
`Scene::hit`.

### What is skipped, and why

| skipped | reason |
|---|---|
| Combobox, select, popover, tooltip, hover card | A phone has no hover. A `Sheet` over a `Choice` does the work of a select or a popover. A tooltip's words go in the `Label`. |
| A date picker | The browser's date input stays. `Field`'s `Day` kind is the one place that draws it, and it replaces both date fields (F3). |
| Carousel, rail, drawer, tree view, splitter, pagination, tour | No screen asks for one, no defect names one and no copy exists. This plan adds no part without a defect or a copy. |
| Dragged sheet detents | Vaul, the best known drawer, is unmaintained, and dragged detents are costly to keep correct. A sheet is open or shut, has a grabber, and a drag past a threshold dismisses it. It has no half-open stop. |
| A machine per widget that owns the value, and the two modes (controlled and not) | The page owns the value (§3, `State = ()`). A part with two owners of one value is a bug that the page's laws cannot see. |
| Typeahead | A phone has little use for it. `Selected<K>`'s law 4 leaves room: a buffer is a `Prev` of the typed prefix and a `Timer` that clears it, and a stage adds it when a list has a keyboard user. |
| Radix's two toast modes (foreground and background) and its F8 hotkey | One queue serves. An `Error` is assertive and the rest are polite. A phone has no hotkey for a toast. |
| A hidden state tree (Iced) or a state keyed by hash or by position (egui) | The page owns every state, and a part's identity is its key (D1, D3). |

### The stages, in order

Each stage is a series (the primitive, the uses, the CSS, the changelog), and each deletes its copies in
the same pull request. A stage that adds motion starts after stage 4 has reported. Stage 2 is the one
exception (§4, "Measure before moving").

**Stage 1 — `Choice`, `Toggle` and the thumb size (core). Merged as #271.**
- `app/components` with `choice.rs`, `toggle.rs`, `laws.rs`, the `tap` class, `.choice` and `.toggle`.
- Used by the finder's states, filters and group-by, `Pricing::view`, the conversations' filter, the
  mail accounts and the topic links. The category chips and the edit sheet's group chips stay with the
  categoriesgone plan's stage 4, which can take `Choice` and `Toggle`.
- Fixes C2, C3, C4, R1, F2 and T1.

**Stage 2 — the value mark and `Settle` (core). Open as #275.**
- One `chrome::value(Standing, PieKind)` draws a value (V1, V2, V4). `Part::Pie` carries a `PieKind`
  (V3) and a `PieMotion`. The loading mark is the pie, and `chrome::placeholder` is the one
  placeholder (V5, L1).
- `components::Settle` and `Share`, and the host's settler (`settled.ts`) that steps `Settle` while a
  pie moves. Its seven laws are in `tests/settle.rs`.
- What #275 landed differently from this plan, and why, is in its description: `Event::Rest`, `over` in
  each `Set`, `PieKind` for `Kind`, `PieMotion::Follows` for the pies that follow an input at once.
- The "#275 against this revision" section below says that it needs no change.

**Stage 3 — the move to Prosopon, and the pin (a Prosopon pull request, then a core one).**
Starts after #275 merges, so that `Settle` moves once.
- Prosopon: `crates/components` holds `Choice`, `Toggle`, `Share`, `Settle` and the law kit, moved
  from core with `git mv` so the history follows. `Settle::frame` takes `clocked::Tick`. Its
  stylesheet, `web/src/prosopon/components.css`, is structure over custom properties and has no
  colour. Its framework test (`web/test/framework.test.ts`) holds it to naming no application.
- Core: moves the pin (the revs of `app/Cargo.toml`, `flake.nix`, `flake.lock`, `app/Cargo.lock`) and
  deletes `app/components`. The pages import `components` from Prosopon. `scripts/prefetch-inputs.sh`
  runs again after the lock moves.
- To check in this stage: how the wire types of `Settle` and `Share` (made with `ts-rs` in core today)
  are produced for a crate that lives in Prosopon.
- Fixes nothing new. It takes the pin's commits whole and tests them.

**Stage 4 — measurement on a phone (Prosopon scene, core report).** No product code.
- A scratch scene, not committed, takes the figures of §4's "Measure before moving". It needs a
  phone that the browser's remote debugging reaches. If none is attached, the stage reports an
  emulated run, labels it so, and the rule stays provisional.
- Output: the figures and the chosen rule in the pull request, and a `Lesson:` line.
- **Status, 2026-12-12: an emulated run is done (§4, "Result of stage 4"); a phone run is still owed.** It uses
  Chrome on Android with wireless debugging, and the scratch scene's commands, which the stage's pull request
  gives, rerun it. Until then the rule is provisional.
- Decides what stage 8 adds to the scene (`Affine`, opacity, an arc), and whether stages 7, 8 and 9
  move by CSS or by the scene.

**Stage 5 — `Gesture` and `Button` (Prosopon, then core).**
- G2 and its laws. `Button` over `Label` and `Availability`, with `Pressed` as its one decision.
  Law 3 of the kit moves onto the gesture: the target is the gesture's, and the class is its check.
- Core uses it where a page draws a button node with its own click handler. The first commit counts
  those copies. Under this plan's rule, if they are fewer than three and no defect names one, `Button`
  waits and `Gesture` goes to `Slider` (stage 11) alone.
- Tests: the gesture's six laws (law 4 as a replay); a scene at 390 px: a scroll that starts on a
  button does not press it.

**Stage 6 — `Switch` and `Checkbox` (Prosopon, then core).**
- `Role::Switch` on `Toggle`, and `Checkbox` with the `Mixed` reading.
- Core uses the switch for the settings rows that are on or off (the first commit counts them), and
  the checkbox for the checklist and the reprice (`todo.rs`, two copies of the native input).
- Deletes the two native checkboxes and the hand-made on/off rows that it finds.
- The thumb's slide is motion, so it follows stage 4's rule.

**Stage 7 — `Disclosure`, and the section as its first user (core, once the categoriesgone stages
that touch `todos.rs: card` have merged; #264 has).** *Old stage 3.*
- `components::Disclosure` and the one `Fold`. The Todos section is drawn through it with the same
  keys, order and words that #264 landed.
- The page's folds are one `Keyed<FoldKey, Fold>` in place of the `bool` maps. The key is what the
  fold is about (a group's id, a round's index and kind). When the page reads a new list, `reconcile`
  drops the folds that went and keeps the rest. A fold that appears above another no longer changes
  the other's name. This is the fix of D1 by construction.
- Deletes `todo::Fold`, `todos::Find`, the maps and fields of D3, the disclosure half of `rested.ts`,
  `disclosure.ts` and four of the five chevron transitions. Fixes D1, D2, D3, D4.
- Tests: the kit's laws on `Disclosure`; `web/e2e/lensrestore.test.ts` gains D1's case.

**Stage 8 — `Layers`, `Sheet` and the action sheet (Prosopon, then core).** *Old stage 4, with G1.*
- G1 and its laws. `Sheet` is a `Disclosure` in a layer. Its offset is a `Settle` over the share of
  openness. Presence: the sheet is drawn while `shown(at) > 0`, so a closing sheet stays until it has
  gone. The scrim is a region under the sheet, and `hit` sends a tap on it to `Dismiss`.
- The host reads `visualViewport` and gives its height as the `Inset` input. An open sheet stands
  above the keyboard, the tab bar hides while a field in a sheet has the keyboard, and the toast stands
  above the open sheet.
- The scene gains `Affine` and opacity here, with the six laws of §4, if stage 4 says so.
- `ActionSheet`: a sheet over buttons that has `menu` and `menuitem` roles. It replaces the "…" menu of
  `answer.rs:91`.
- Deletes `todos.rs: up: bool` and its scrim, `overlayscrim`, the topic sheet's `escape`, and the
  per-sheet Escape cases of `todos.rs:1096`. Fixes S1, S2, S3, S4, D2's `answer.rs:91` case, and turns
  WEB-SPEC §3's first law into a test.
- Tests: G1's laws; the sheet's laws; a scene at 390 × 470 px for S1 and S2.

**Stage 9 — `Selected<K>`, and the list row's swipe (Prosopon, then core).**
- G3 and its laws. The Todos list and the palette take `Selected<K>` for their focus. The palette's
  cursor and the Todos page's cursor are two copies of it, and both go.
- `RowSwipe`: `Gesture` and `Settle` over the offset, with the same acts as buttons in the opened row.
  The first swipe acts are Done and Open.
- Tests: G3's laws; one scene where a row is dragged and where the buttons give the same act.

**Stage 10 — `Field` and `Announce` (Prosopon, then core).** *Old stage 5, with G4.*
- `components::Field`: a required `Label`, a hint, `Said`, thumb size, and growth to `most` lines
  through the painter (the code of `editor.ts:133`, moved and not copied). It takes the composer's box
  (F1), the four searches (F2), the two date fields (F3) and the pages' single lines.
- The refusal is said once, under its field, and the toast no longer repeats it (S4's first half).
  `Announce` (G4) says it for a screen reader.
- Deletes `form.rs: line` and `day`, the second date input and the per-search CSS heights.
- Tests: the kit's laws; the composer's draft scene checks that the last line is in view.

**Stage 11 — `Slider` (Prosopon, then core).**
- `Slider` over `Gesture`. While dragging, its `Out` is `Moved(Share)` and its pie follows at once
  (`PieMotion::Follows`). On release it is `Committed(Share)`.
- Takes the price slider of `Pricing::view` and `draftpct`, the readout that #275 left with its own pie
  and its own percent. Deletes both.
- Tests: the slider's keys (Home, End, Page Up, Page Down, the arrows); a scene that drags the price.

**Stage 12 — toast timing (core, in the toast's TypeScript machine until it is a Rust one).**
- `Dwell` per `Kind`: `Success` 2 s, `Info` and `Error` 5 s, `Loading` until it ends. The machine pauses
  while the toast is touched, hovered or focused, and while the page is hidden. A queue holds the
  toasts beyond `N`.
- Replaces `DWELL_MS` and `UNDO_WINDOW_MS` in `toast.ts` with the kinds' dwells. The undo window is an
  `Act` with an action, and keeps its own length.
- Tests: the toast's events as a law over sequences (a pause and a resume change the end by what was
  paused).

**Stage 13 — the empty state (core).**
- `chrome::status` takes the empty sentence as a required argument, so no list is blank (E1). Deletes
  the inline `para("empty", …)` of `mail.rs`.
- The 300 ms wait stays a `Behaviour`: `shown(t) = t ≥ since + 300 ms`.

### #275 against this revision

I read the branch of #275 (`claude/value-settle-stage-2-cuefks`): `settle.rs`, `share.rs`, `pie.ts`,
`settled.ts` and `parts.ts`, and its description. I could not run it. It needs no code change.

| this revision says | #275 | result |
|---|---|---|
| Motion is a parameter that a `Behaviour` gives, sampled per frame, and no page steps per frame. | `Settle::shown(at)` is a closed form of the state and the instant. The host asks a frame only while `moving()`. The page names no time. | holds |
| A change of shape is a parameter of a primitive, and Typst only draws the number. | The arc is an SVG `stroke-dasharray` that `pie.set` writes. The number is a view-tree node. No Typst stands on the frame path. | holds. It is variant (c) of the measurement, drawn by the host and not by the scene. |
| `#[derive(Part)]`: no stage reads a child's state. | `Settle` is a leaf machine and no struct of machines holds it yet. `settled.ts` reads only the answer that its own `Settle` gives. | holds |
| A slider's value follows the finger with no delay. | `PieMotion::Follows` gives that to the slider's pie and the stream's progress. | holds. Stage 11 takes the slider. |
| Every duration is a token with a reduced-motion value of 0, and the spacing scale has the same check. | `--motion-*` tokens and the static check in `web-static.sh`. | holds. The spacing check reuses it. |
| A required `Label`. | `chrome::value` has `said`, and a pie with no `said` is `aria-hidden` because the number beside it is its label. | holds |
| `Settle` and `Share` move to Prosopon. | Its description says "stage 6". That is now stage 3. | the numbering of the text only |

Two things follow from stage 4 and neither changes #275. First, if the measurement shows that the scene
should draw an arc, `settled.ts`'s write of `stroke-dasharray` becomes the scene's primitive, and
`Settle` stays as the `Behaviour` that gives the share. Second, if the JSON door per frame proves slow on
a phone, the call moves into the scene's `Behaviour`. #275 measured 0.012 ms per frame on a 4× slowed
desktop, so we do not expect it.

## 6. Cost

### Against the present ceilings

| figure | now (this branch, measured) | ceiling |
|---|---|---|
| the shipped wasm modules (`scripts/wasm-ceiling.sh web/dist`) | 8,823,786 bytes (views 772,022; core 1,780,132; typst 6,271,632, brotli) | 21,600,000 |
| one page step, median and slowest, CPU 4× (`stepbench`) | Todos 2.9 / 77.4 ms; Todo 2.6 / 58.3; Inbox 1.6 / 103.8; Secretary 1.0 / 26.8; Conversation 0.9 / 57.7; Settings 1.8 / 41.4 | a frame, 16.7 ms, for a step a tap waits on |
| the first round drawn, Fast 4G (`docs/COLDSYNC-PLAN-2026-11-24.md`) | 5.9 to 6.4 s, of which the boot is 3.5 s | — |

### The library's cost, estimated where it could not be measured

- **Size.** Method: the views module ships 772,022 brotli bytes for 19,929 production lines of
  `app/pages`, so at most 38.7 bytes a line (the figure counts the dependencies too, so it is an
  upper bound). The five parts and the kit are about 500 production lines: at most 19 KB. The seven parts of the
  revision, the four gaps and the scene's `Affine` add perhaps as many again, so about 40 KB at most; each
  stage measures its own. Each stage
  deletes more lines than it adds (stage 1 alone replaces six builders of 3 to 20 lines each and
  their `class`/`aria` matches), so the expected change is a few KB either way, and under 0.4 % even at the bound
  of the ceiling's 12.8 MB of room. Generic parts are monomorphised per page message type; the
  builders they replace already were. Each stage measures `scripts/wasm-ceiling.sh` before and
  after and declares any rise in a `Wasm-growth:` line.
- **First draw.** No stage changes a read, the boot or a module that loads before the first draw.
  The views module grows by the estimate above, a few milliseconds of transfer on Fast 4G at most
  (19 KB at 1.0 MB/s is 19 ms, the upper bound). Stage 2 adds `Settle`, which runs only while a pie
  moves, never at the first draw: a pie that opens starts at rest.
- **Per step.** The parts build the same nodes the copies build, so a page step costs what it does
  now; each stage runs `stepbench` before and after and states the medians.
- **Per frame.** Only `Settle`, only while a pie moves: one wasm call per moving pie per frame,
  measured by #275 at 0.012 ms, against the 2.9 ms page step that a
  page-driven animation would cost.
- **Reading set.** `app/components` is a unit in `context.toml` of about 500 lines and its README
  until stage 3 moves it to Prosopon, and its lines then leave the set; each stage deletes more from `app/pages` than it adds there, and states its
  `scripts/context.sh` delta.

## 7. What the owner sees first

After stage 1: in the search panel, the price picker and the More sheet, "pick one" has one look
and "switch on" has another, the opened row's Open, Done and Ask buttons are a thumb's height, and
the bottom bar shows "Secretary" whole.

After stage 5, a press on any button stands or falls as one act: a scroll that starts on it, or a finger
that drags off it, does not press. After stage 8, one Escape closes the top sheet and nothing else, and
a refusal never sits under the tab bar. After stage 9, a list keeps the selected row when it reloads.
