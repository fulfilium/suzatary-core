# COMPONENTS-PLAN-2026-12-11: the interface parts as a small component library

The owner, 12-11: the interface parts are not designed, reusable components with a thought-out
UX, and some are buggy; truly reusable parts should live in Prosopon as generic tools. Also: the
pie already has motion, so motion must be rethought with Prosopon.

This plan reads the code at `origin/master` of 12-11 and pictures drawn at phone width. It changes
no code. It proposes five parts and a definition that every part obeys. It proposes no part that
it cannot justify with a defect or with a copy that exists today.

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
  (a share) is a Rust machine, held by the host and stepped by its frame loop.
- **No page steps per frame for motion.** `stepbench` (`scripts/web-e2e.sh stepbench`, CPU
  throttled 4×, three runs, this branch) puts one Todos page step at a median of 2.9 ms and a
  slowest of 77.4 ms on the fixture's 8 todos; the Inbox's slowest is 103.8 ms. A frame is 16.7 ms.
  A page step per frame would drop frames on the list the owner opens most. Motion 7 is the one
  exception, and it is not motion: each frame's step is the work (it draws more rounds).

### Each motion, restated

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
against a page step of 2.9 ms (median, Todos, 4×). Stage 2 measures the step with
`performance.measure` in the scratch scene's method and states it; the method's estimate is below
0.05 ms, a wasm call with two numbers and no JSON.

**When Prosopon's `clocked` is pinned.** `Settle::frame` takes `clocked::Tick<Frame>`, which only a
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
| `Settle` | Prosopon `components`, then on `clocked`'s `Tick` | a machine of motion over a share; names no application |
| the component law kit | Prosopon `components::laws` | the laws of §3 |
| the pie and the percent | **stays**: one function, `chrome::value`, in core | its geometry is the design system's and its colour the fulfillment gradient's, both the application's |
| the section and its heading | **stays**, on `Disclosure` | it is the Todos page's grouping; it is the library's first user (stage 3) |
| rows, the proposal card, the composer, the editor | **stay** | their content is the application's; they use the parts above |
| the tab bar, More, the left-out line, the sync bar | **stay**, in TypeScript | the shell's bar is not a program; until it is, `nav.ts` and `leftout.ts` use the parts' classes and roles (the radio pattern, the fold's chevron), not their Rust |
| the toast | **stays** | already a machine, and already Prosopon's port |

Parts this plan does **not** propose, for want of a defect or a second copy: a row component (rows
share only their thumb size and their fold, which the parts above carry), a switch (none exists),
a date display (one owner already, `zone.rs`), a list cursor (two copies, `todos.rs` and
`palette.rs`, no defect seen).

### Where the crate is born

The parts are written first in core as a crate `app/components`, whose `Cargo.toml` depends on
`viewtree` and `serde` alone, so it cannot name an application type. It moves to Prosopon whole,
in one pair of pull requests, once four parts have used the definition (stage 6). Why not in
Prosopon from the first stage: core pins Prosopon at `8db7501`, 79 commits behind its master
(`clocked`, `scene`, the effect changes of the machines note). Each early stage would be two pull
requests and a pin move; batching the move costs one.

### The stages, most reused and most broken first

Each stage is a series (the primitive, the uses, the CSS, the changelog), and each deletes its
copies in the same pull request.

**Stage 1 — `Choice`, `Toggle` and the thumb size (core).** *Small enough for one Sonnet
session.*
- Adds `app/components` with `choice.rs`, `laws.rs` (laws 1–3, and the `Required` law), a README
  that names no application, its unit in `context.toml`, and the one `tap` class.
- Uses it where the categoriesgone plan does not reach: `todos.rs: finder`'s states, its three
  filter toggles and its group-by row (the row's options change in that plan's stage 4; the builder
  does not); `form.rs: Pricing::view`; `chats.rs` (filter); `mail.rs: accounts` and
  `secretary.rs`'s topic links (the link form: each keeps its address). The category chips
  (`form.rs: chips`, the finder's category and kind chips) and the edit sheet's group chips
  (`todo.rs:1640`) are left to that plan's stage 4, which replaces the first and owns the second;
  it can take `Choice` and `Toggle` then.
- Deletes those six builders and the CSS of `.segment`, `.pill` and `.topiclink`, for one
  `.choice` block (pick one: filled when chosen, radio pattern) and one `.toggle` block (switch on:
  outlined, a check when on, `aria-pressed`). `nav.ts`'s `themeRow` and `chainRow` take the
  `.choice` classes and the radio roles.
- Gives `.capsule`, `.rowacts .act` and the finder's search the `tap` class and deletes their
  2.25 rem (`style.css:4927`, `5166–5172`).
- Fixes C2, C3, C4, R1, F2. A separate commit fixes T1 (the active tab's diamond stands outside
  the word's slot, `style.css:428`).
- Tests: the components crate's law tests; the scenes that select `.segment`, `.pill` or the
  mail page's `.chipbtn` (`list`, `mail`, `writes`, `shots`) take `.choice` and `.toggle`.

**Stage 2 — the value mark and `Settle` (core).**
- One function draws a value: `chrome::value(Worth | Standing, Kind)`, a pie in a fixed gutter
  and its number in ink, or a word in the same gutter (V1, V2, V4). `Part::Pie` gains `kind`
  (V3). The loading mark is the pie (V5, L1: one placeholder, `chrome::placeholder`; the TypeScript
  one and `todo.rs:1211` deleted).
- `components::Settle` and its seven laws; its class in the views module; `parts.ts` and
  `syncing.ts` step it (§4).
- Deletes `todos.rs: worth_mark` and `todoparts.rs: value_mark` as two functions, the opened row's
  second pie, `loadmark.ts`, `placeholder.ts`, `pie.fulfilled`.
- Tests: `Settle`'s laws (20,000 cases once); `app/pages/tests/laws/todos.rs`: a row draws its
  number; the static motion check in `web-static.sh`.

**Stage 3 — `Disclosure`, and the section as its first user (core, once the categoriesgone
stages that touch `todos.rs: card` have merged; #264 has).**
- `components::Disclosure` and the one `Fold`. The Todos section (its heading, its count, its
  fold) is drawn through it without changing what #264 landed and the categoriesgone plan lands:
  the same keys, the same order, the same words.
- Every `<details>` of §1 becomes a `Disclosure` over a page-owned `Fold`, keyed by meaning
  (`round 3 trace`, not `#0`). The page's kept place (`restore.rs`) keeps those keys; `rested.ts`
  keeps the scroll offset only.
- Deletes `todo::Fold`, `todos::Find`, the `bool` maps and fields of D3, the disclosure half of
  `rested.ts` (`names`, `details`, the click capture), `web/src/view/disclosure.ts` (`leftout.ts`
  draws a button with the fold's classes), and four of the five chevron transitions.
- Fixes D1, D2, D3, D4.
- Tests: the kit's laws on `Disclosure`; the e2e scene of #234 (`web/e2e/lensrestore.test.ts`)
  gains the case of D1 (a retry arrives after the place was kept).

**Stage 4 — `Sheet` and the keyboard (core, plus one host input).**
- `components::Sheet` with `Inset`: the host reads `visualViewport` and hands its height as an
  input; an open sheet stands above the keyboard, the tab bar hides while a field in a sheet has
  the keyboard, and the toast stands above the open sheet.
- Uses it for the add sheet, the topic sheet and the palette and shortcuts overlay. The More
  sheet keeps its TypeScript and takes the classes.
- Deletes `todos.rs: up: bool` and its scrim, `overlayscrim`, the topic sheet's `escape`, and the
  per-sheet Escape cases of `todos.rs:1096`.
- Fixes S1, S2, S3, S4. Turns WEB-SPEC §3's first law into a test (the refusal and the Add button
  stand above the tab bar), and deletes the sentence there.
- Tests: the kit's sheet laws; one e2e scene at 390 × 470 for S1 and S2.

**Stage 5 — `Field` (core).**
- `components::Field`: label, hint, `Said`, thumb size, and growth up to `most` lines through the
  painter (the code of `editor.ts:133`, moved, not copied).
- Uses it for the composer's box (F1), the four searches (F2), the two date fields (F3), the
  card's and the pages' single lines. The refusal is said once, under its field; the toast no
  longer repeats a refusal a field shows (S4's first half).
- Deletes `form.rs: line`, `day`, the second date input, the per-search CSS heights.
- Tests: the kit's laws; the composer's existing draft scene (`web/e2e/draftrestore.test.ts`)
  checks that the restored draft's last line is wholly in view.

**Stage 6 — the move to Prosopon (a Prosopon pull request, then a core one).**
- Prosopon: `crates/components` (the five parts and the kit, `git mv` from core's history),
  `web/src/prosopon/components.css` (structure over custom properties; no colour), the `Inset`
  source and the field's growth in the painter, the `Settle` host in `parts`' place. `Settle::frame`
  takes `clocked::Tick`. Its framework test (`web/test/framework.test.ts`) holds it to naming no
  application.
- Core: moves the Prosopon pin (`app/Cargo.toml`'s three revs, `flake.nix`, `flake.lock`,
  `app/Cargo.lock`) and deletes `app/components`; the pages import `components` from Prosopon.
  `scripts/prefetch-inputs.sh` runs again after the lock moves.
- Fixes nothing new; it is the move. It is last because the pin move brings 79 commits of
  Prosopon, which this stage must take whole and test.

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
  upper bound). The five parts and the kit are about 500 production lines: at most 19 KB. Each stage
  deletes more lines than it adds (stage 1 alone replaces six builders of 3 to 20 lines each and
  their `class`/`aria` matches), so the expected change is a few KB either way, under 0.1 %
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
  estimated below 0.05 ms (to be measured in stage 2), against the 2.9 ms page step that a
  page-driven animation would cost.
- **Reading set.** `app/components` is a new unit in `context.toml` of about 500 lines and its
  README; each stage deletes more from `app/pages` than it adds there, and states its
  `scripts/context.sh` delta.

## 7. What the owner sees first

After stage 1: in the search panel, the price picker and the More sheet, "pick one" has one look
and "switch on" has another, the opened row's Open, Done and Ask buttons are a thumb's height, and
the bottom bar shows "Secretary" whole.
