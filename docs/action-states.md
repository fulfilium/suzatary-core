# Every action answers: an audit of what each action draws

An audit of master at `501a036` (2026-12-14). It changes no code. For each action a person can take in
the app, it lists what the page draws in each state of that action, and it counts two readings: how
many of those cells draw right, and how many states a person must understand. It ends with the one
mechanism that would make a silent press impossible, and the work as rows for the reviewer to file.

Why: a card button looked dead on a phone for a day. The tap was kept on the device and the store was
right, but the page drew the kept tap as no tap, so the card went back to its buttons with no word.
The change that brought the kept tap (#160) designed the data and its laws, and never asked what the
person sees in each state. #367 (open) draws the kept state on the card; #368 (merged) added
`answered` to the browser harness.

## The two readings

| Reading | All actions (235) | Writes only (53) | Local actions (182) |
|---|---|---|---|
| Cells that draw right, of the cells that apply | **747 of 914 = 81.7%** | **205 of 323 = 63.5%** | 542 of 591 = 91.7% |
| States a person can see, per action: mean | **2.36** | **4.17** | 1.84 |
| States a person can see, per action: worst | **6** | 6 | 4 |

- "Every action answers" stands at **81.7%** of the action-state cells. For the actions that write
  (those with a held state), it stands at **63.5%**.
- A person must understand **2.36** states per action on average, and **6** at worst. A write asks
  **4.17** on average. The fourteen actions at 6 are all writes: the seven Inbox card answers (one
  press, Confirm, Always, Endorse, secret, Dismiss, and the same acts in Settings), Done, Reopen and
  Add todo on the list, Done, Cancel and Reopen on the todo page, and Send in a conversation.
- A "write" is an action that reaches the box, so that it has a held state. A local action changes
  only the tab (a fold, a filter, a field, a link).

The weak states, by column, over every action (R right, N nothing, W wrong):

| State | before | tap (100 ms) | on its way | held | refused | done | undone |
|---|---|---|---|---|---|---|---|
| All actions | 217 / 0 / 4 | 190 / 38 / 5 | 60 / 34 / 3 | 23 / 13 / 17 | 55 / 12 / 26 | 192 / 5 / 10 | 10 / 0 / 0 |
| Writes | 48 / 0 / 1 | 28 / 22 / 3 | 27 / 26 / 0 | 23 / 13 / 17 | 25 / 6 / 22 | 45 / 3 / 5 | 9 / 0 / 0 |

So the held state draws right for 23 of the 53 writes (43%), and the refused state for 25 of 53
(47%). The first tenth of a second draws right for 28 of 53. These three columns are the gap.

## 1. The Inbox cards: is the simpler behavior right?

**Yes.** On a tap, the card leaves at once, as if done. A held write is the app's business: the
device keeps it and hands it over when the box is back. One quiet mark, in one place, says how many
answers are not sent yet. Only a real refusal (the card comes back, with the box's words) or a loss
speaks. This is right for every card act except three, named below.

**Why it is right.**

1. *It is true.* The tab's inbox replica holds the tap. `phonereplica` says a page is folded from
   what the browser holds, with nothing optimistic and nothing rolled back. A card that leaves on
   the tap is the replica drawn honestly: the device does hold the answer. The card that stays,
   with a line saying the tap is not at the box, draws the box's view on the person's screen.
2. *The standing line gives the person nothing to do.* On the card that #367 draws, the person can
   read "Tapped 17:00 · not at the box yet" and press Reply. They cannot undo the tap (no act
   un-taps a card), cannot make it go faster, and cannot send it another way. What they need to know
   is "something of mine is not sent", and that is one fact about the device, not about each card.
   The quiet mark carries it, with a count, and opens to the list of what waits, each with Open.
3. *It is one state fewer, on every card.* Today a card answer shows up to six states: the button,
   a spinner, the toast "Tapped", the buttons back (the bug), "Tapped HH:MM · at the box", and the
   outcome. #367 makes the fourth one right ("not at the box yet") and adds "Keeping your answer on
   this device". With the simpler behavior a person sees three: the button, the card gone, and (rarely)
   the card back with the refusal's words.
4. *The same tap gives the same result everywhere.* Done on a todo already behaves so: the row is
   done at once from the fold, and the shell's outbox says once, after 5 s, "A change is still on its
   way. It goes through once the connection is back." (`app/pages/src/outbox.rs`,
   `web/src/main.ts:488-498`). A card answer that behaves the same is one rule, not two.
5. *A refusal still speaks.* `refusalnoundo` says a refusal has no undo, so it is named and never
   dropped quietly. In this design the door's refusal brings the card back into the open list with
   "Not taken by the box: …" (`Pending::of_tap`, already written), which is the one state that needs
   the person.

**What the standing line on the card does better, and why it is not enough.** It is placed where the
person's eye already is. But a person on one bar of signal taps three cards and moves on; three
standing lines say the same fact three times, and they stay on cards the person has finished with.
The mark says it once, where the person can find it again.

**The three exceptions**, where the press needs the box before anything can be true:

- *A typed secret.* `acts.keep` first reads the card's key from the box (`web/src/stores/acts.ts:58`),
  so a secret cannot be kept with no signal. The card must stay and say so in plain words ("This
  needs the box. Try again when you have signal."), not in the network's words, which is what master
  shows (`web/src/pages/program.ts:107`).
- *A fix (`Ev::Fix`).* Its press goes on to the place the fix makes. With the box out of reach, that
  place does not exist yet. The card keeps a way state with words and a bound, and the Fix button is
  busy, not pressable twice (today it spins forever and takes a second press, `card.rs:417,529-533`).
- *Endorse while the device signs.* The signature is made on the device, so the card can leave once
  it is signed; until then the button is busy (today it snaps back to its idle buttons while it
  signs, `card.rs:488,1390-1394`).

**What the person sees, per state, in this design (a card answer):**

| State | What the person sees |
|---|---|
| before | The card with its buttons. |
| just tapped (100 ms) | The card leaves the open list. |
| on its way | Nothing more. |
| kept on the device, box out of reach | The card stays gone. The shell's quiet mark reads "1 answer not sent yet"; tapping it lists the card with Open. |
| refused | The card comes back into the open list with "Not taken by the box: <the door's words>" and its buttons. |
| done | Nothing more; the card is under "Settled today" once the box performs it. |
| undone | Not applicable: no act un-taps a card. |

**What it would take, from #367 as it stands.** #367 is open. Its `tap_drawn::over` join is the piece
this design needs: it puts the device's `Held` and `Refused` over the box's rows. The change on top:

1. Draw `TapDrawn::Held` as answered: the card is not in the open list (`waiting.rs`, the list it
   reads). About 20 lines.
2. Delete the held line and its words: "Tapped … · not at the box yet", "Keeping your answer on this
   device", the "Tapped" toast and the `sealing` spinner the toast stands for (`card.rs`
   `tapped_line`, `Cards::update`). About 40 lines out.
3. Count the inbox replica's held taps in the shell's outbox beside the chain's unsent acts, and make
   the outbox's word a standing mark, not a toast (row W2 below). About 60 lines.
4. Keep `Refused` as #367 draws it, on the card, back in the open list.

That is one pull request after #367 merges (row W1), or a follow-up commit on #367 if the reviewer
prefers. If #367 merges first, nothing of it is thrown away except its two held words.

## 2. How the list was found

Every action is a `Msg` (or a nested `*Msg`, `Ev`, `Event`) variant that a press, an input or a key
makes, or a link the shell turns into `desk::Msg::Requested`, or a handler of the web shell's own.

- In `app/pages/src`: every `enum Msg` and nested event enum; then every `@click`, `@input`,
  `@change`, `@keydown`, `@files`, `form::field`, `form::heard`, `keydown_of`, `Choice`,
  `Disclosure::drawn`, `Panel::drawn` and `.map(...)` in a `view` that makes one; then the
  `update`/`step` arm of each, and the arm that takes the answer to each effect it asks.
- Key bindings: each page's `wanted_keys` and `key()` arms, traced back to `keys.rs`.
- In `web/src`: every `addEventListener`, `onclick:` and pointer or key handler in `web/src/shell`,
  `web/src/view/toast.ts`, `web/src/view/act.ts`, `web/src/app/newbuild.ts`, `web/src/app/theme.ts`,
  and the editor's listeners in `web/src/typst/editor.ts`.
- To read a held or refused state, each write was followed from its effect to `acts.keep`
  (`web/src/stores/acts.ts`), to its store's hand-over (`web/src/stores/storeset.ts`,
  `web/src/stores/written.ts`, `web/src/stores/chainsync.ts`), and back through the readings that
  draw it (`held.rs` `Unsents`, `pending.rs` `Pending`, `TapDrawn`, `refused.rs`).

**Excluded, as not a person's action:** every `Msg::Host(..)` (readings, answers, context, stream
frames, the restore shelf); timers (`palette::Ask::Opened`, the 250 ms rests, `secretary::Ask::Day`,
`conversation::Ask::Slice`); the answers to effects (`Ask::Reading`, `Ask::Tree`, `Ask::Added`,
`Ask::Line`, `Ask::Said`, `Ask::Stop`, …); `desk::Said::{Dock, Room, Behind}` and a `Changed` that
the shell makes itself; `card::Cards::settled`, `performed` and `resend`, which run when readings
move; and the shell's restore of the edit and defer forms (`todo.rs:443-448`). `ActName::Confirm`
and `Acting::Redo` have handlers but no control or key reaches them on the list.

**Files with no action of their own:** `mailrow.rs`, `header.rs`, `nav.rs` (data for
`web/src/shell/nav.ts`), `dock.rs`, `layers.rs`, `link.rs`, `destination.rs`, `places.rs`,
`onscreen.rs`, `slices.rs`, `shell.rs`, `releases.rs`, `question.rs`, `digest.rs`, `needs.rs`,
`waiting.rs`, `pending.rs`, `outbox.rs`, `login.rs`, `pairlink.rs`, `restore.rs`, `rank.rs`,
`span.rs`, `keys.rs` (it only maps keys), `web/src/app/ui.ts`, `web/src/todo/undo.ts`,
`web/src/todo/share.ts`. `tiles.ts` has no swipe or close gesture on master.

**Where the code was unclear, the page was read instead.** Two cells rest on what a browser showed,
not on the code alone: the Inbox card back on its buttons 55 ms after a tap and for good while the
hand-over fails (measured in #367's description), and a todo given a move listed under "Moves no
situation" (seen in #368's journey 5). No other cell needed a picture: this audit changes no page,
so it carries none.

## 3. The states and the codes

| State | What the cell says |
|---|---|
| before | The control at rest. |
| tap | What the page draws within 100 ms of the press: the step's own change. |
| way | The effect in flight, before the tab keeps the write or before the box answers a read. |
| held | The tab keeps the write and the box is out of reach (the hand-over fails). |
| refused | The tab could not keep it, or the box's door refused it. The exact words, and where. |
| done | The box holds it, or the result is shown. |
| undone | Where an undo exists: what the undo draws. |

**R** draws right: the person knows the tap took, or what happened, and nothing said is false.
**N** draws nothing: a state the person can reach in which the page shows no change and no word.
**W** draws the wrong thing: it falls back, says something false, or contradicts itself.
**X** does not apply.

**One fact under every held cell.** A hand-over that gets no answer, or a 5xx, is
`Unreceipted::Unanswered` (`app/store/src/receipt.rs:19`): "the post goes with the next sync,
unsaid" (`app/wasm/src/telling.rs:173`). So the toast "This tab's … writes were not handed over (…);
the next sync tries again." (`web/src/stores/storeset.ts:235`) does not fire when the box is out of
reach; it fires only when the hand-over throws. On master, one mechanism speaks for a held write:
the shell's outbox, and only for the open chain's acts (`app/pages/src/outbox.rs`, fed with
`unsent().todos` at `web/src/main.ts:492`). It says once per todo, after 5 s, "A change is still on
its way. It goes through once the connection is back." Every held cell of a chain act on a page that
draws no mark of its own is marked R for that toast. A held tap, line, ask or topic has no such
voice.

## 4. The tables

One table per page or part. Line numbers are in `app/pages/src/<file>` unless a path is given.
`seen` is the count of states a person can see; `twins` names another action that does the same thing.

### 4.1 The Todos list (`todos.rs`, with `form.rs`, `todoparts.rs`, `keys.rs`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Row tap (`rowmain`, every line) | `Tap(todo,key)` | R: row title, worth mark, chips (2100) | R: in-place panel opens/closes, `inplace` class; Beside: navigates (1256-1264) | X | X | X | R: panel with Open/acts/Ask/Add a subtodo (2118) | X | 2 | Enter/`l` (#33) toggles differently: a 2nd Enter navigates to the todo, a 2nd tap closes the panel (1758-1765) |
| 2 | Row fold chevron (`rowfold`, a line with lines below) | `Fold("t:id",..)` | R: chevron, aria-expanded (2069) | R: children shown/hidden at once, kept on device (1252-1254) | X | X | X | R | X | 2 | `l`/`h` keys (#33/#34); group head (#3) |
| 3 | Group card head (Disclosure `groupfold`) | `Fold(card key,..)` | R: label, worth, "N open"; folded shows the peek line (2157-2163, 2180) | R: card opens/folds (2216-2221) | X | X | X | R | X | 2 | `l`/`h` on a card head (1751, 1775) |
| 4 | "N more" entries disclosure under a group head | `Fold("e:…",..)` | R: "N more" (todoparts.rs:426) | R: rest of the notes shown (2195-2206) | X | X | X | R | X | 2 | — |
| 5 | **Done** capsule (in-place panel, open non-recurring todo) | `Act(id, Done)` | R: "Done" capsule (2131) | R: capsule `Disabled` via `running` (1414, 2130) | N: only a greyed capsule, no spinner or word; keep may wait on the network (chainsync.ts:243-249 `exchange`/`readable`/`trusted`) | R: row stays (owed), chip "done · sending", class `act-Sending` (953-960, 2035, 2056) | R: keep refused → Error toast in the keep's words (1680); box refused → toast in the box's words (written.ts:48) + chip "refused: open it" (2033) | R: toast "marked done" with Undo for 8 s (todoparts.rs:392); panel shows Reopen; row leaves once a drawn reading holds it (1506) | R: see #31 | 6 | Todo page `Run(Verb)` (todo.rs:1241) offers all acts with a note field; message card Done (message.rs:291); typst list (typstlist.rs:307); `c` key (#35) has no disabled state |
| 6 | **Did it** capsule (Tend, recurring open todo) | `Act(id, Tend)` | R: "Did it" (todoparts.rs:40) | R: Disabled (2130) | N: as #5 | R: chip "sending", since the state stays Open (2037) | R: as #5 | R: Info toast "done again", no Undo (todoparts.rs:397) | X: not undoable (todoparts.rs:88) | 5 | `c` on a recurring todo (`finish`, 1830); todo page |
| 7 | **Reopen** capsule (panel of a done/cancelled todo, filter Done/All) | `Act(id, Reopen)` | R: "Reopen" | R: Disabled | N: as #5 | R: chip "sending" | R: as #5 | R: toast "reopened" + Undo; panel shows Done | R: see #31 | 6 | todo page Reopen; no key |
| 8 | Open link (panel) | — (href) | R: "Open" (2141) | R: navigation | X | X | X | R | X | 1 | Row tap when Beside; second Enter |
| 9 | Ask link (panel) | — (href) | R: "Ask" (2143) | R: navigation | X | X | X | R | X | 1 | `a` key goes to the default conversation without the todo ref (keys.rs:92) |
| 10 | **Add a subtodo** (panel, writer, open todo) | `Under(id)` | R: capsule (2144) | R: sheet rises on "A subtodo of X", the typed body kept and the Draft register rewritten | X | X | X | R: focus in body (1298) | X | 2 | `n` key / handle (#40/#20) keep the draft and preselect a group instead |
| 11 | Find button (magnifier, head) | `Find` | R: icon + the narrowing words (2381-2384) | R: finder shows/hides (1266) | X | X | X | R | X | 2 | `/` (#39) only opens it, and focuses search |
| 12 | Search field (finder) | `Narrow(Query)` | R: field, prompt "Search todos" (2322) | R: text echoes; filter kept (1274-1276) | R: old tree stays until the worker answers (regrow 1062); fast | X | X | R: list narrowed, or the empty text "Nothing matches…" (2458) | X | 3 | — |
| 13 | State choice Open/Done/All (finder) | `Narrow(States)` | R: segmented choice (2274) | R: pick lit | R: old tree until the worker answers | X | X | R | X | 2 | — |
| 14 | "Needs a look" toggle | `Narrow(Attention)` | R: pressed toggle (2329) | R | R: as #13 | X | X | R | X | 2 | — |
| 15 | "Waiting" toggle | `Narrow(Waiting)` | R (2330) | R | R | X | X | R | X | 2 | "waiting" chip on rows is a different test (`waits`, 927, vs `waiting_on`, 291) |
| 16 | "Dated" toggle | `Narrow(Dated)` | R (2331) | R | R | X | X | R | X | 2 | — |
| 17 | Section chips (finder, Groups only) | `Narrow(Section)` | R: chips "All", groups (2242-2266) | R: chip lit and cards filtered in `cards()` at once (1198) | X | X | X | R | X | 2 | `preselect` uses it for the add sheet (1306) |
| 18 | Kind chips (finder, >1 kind) | `Narrow(Kind)` | R (2335) | R | R | X | X | R | X | 2 | — |
| 19 | Group by Groups/Urgency/Flat | `By(g)` | R: choice (2338) | R: pick lit; `data-by` lags until the tree answers (2463) | R: old tree drawn in the old grouping until the worker answers | X | X | R | X | 2 | — |
| 20 | Add sheet handle (`pickerhandle`; also the sheet's own head, scrim, Escape via web/src/shell/layers.ts:82) | `Sheet(Handle)` | R: "+ Add a todo" (2438) | R: sheet up/down, focus in body (1291-1302, 1325-1329); lowering drops the chosen parent (1327) | X | X | X | R | X | 2 | `n` (#40) only raises |
| 21 | Sheet body (Typst editor) | `Sheet(Body)` | R: editor (2416) | R: typed text; draft kept in tab (1338) | X | X | W: an old "Say what the todo is." stays under the field while typing until the next Add (`said` is never cleared, 1350) | R | X | 2 | — |
| 22 | Sheet group chips | `Sheet(Group)` | R: chips, prompt (form.rs:73-92) | R: chip lit; "A subtodo of …" appears (1355, 2409) | X | X | X | R | X | 2 | `×` (#28) clears the same parent but is not drafted |
| 23 | Cycle kind None/After a pass/On the calendar | `Price(Kind)` | R (form.rs:320) | R: cycle fields appear (form.rs:311-318) | X | X | X | R | X | 2 | todo page edit form, same `Pricing` |
| 24 | Cycle days field | `Price(Days)` | R: number (form.rs:309) | R | X | X | W: "The cycle runs 1 to 3650 days." stays after a fix, until the next Add (`said` is not cleared, 1358) | R | X | 3 | — |
| 25 | "Just after a pass" range | `Price(From)` | R: range + pie + % (form.rs:315) | R | X | X | X | R | X | 2 | — |
| 26 | "Where it settles" range | `Price(To)` | R (form.rs:316) | R | X | X | X | R | X | 2 | — |
| 27 | "Why this cycle" field | `Sheet(Rationale)` | R: compact field (2422) | R | X | X | X | R | X | 2 | — |
| 28 | `×` "add it as a todo of its own" | `Sheet(Unparent)` | R: "A subtodo of X ×" (2409-2413) | R: line hides (1366) | X | X | X | R: the Draft register is rewritten (`Unparent` is in `typed`), so a reload keeps the group the person chose | X | 2 | the lit group chip (#22) does the same and is drafted |
| 29 | **Add todo** (sheet) | `Sheet(Add)` | R: "+ Add todo" (2424); **drawn for a login that cannot write** | R: disabled (`Adding::Writing`, 1400, 2424); validation errors go under the field + Announce (1381-1383, 2417/2421); a non-writer gets N: nothing at all (1375) | N: a greyed button only; keep may wait on the network (as #5) | R: new row with chip "sending" (2037) | W: keep refused → words under the button + **Announce only, no toast** (1636-1639); if the sheet was lowered meanwhile the person sees nothing; box refused → toast + chip "refused: open it" | R: toast "added X [under Y]", sheet down, draft cleared (1648-1673) | X: no Undo offered for an add | 6 | todo page has no add; Ask/secretary cards add through the box |
| 30 | Retry (status line "Could not load: …") | `Retry` | R: "Could not load: e Retry" (chrome.rs:155) | N: nothing changes on the press (1286) | W: if the fold reading itself failed (`fold` None), `reread` emits nothing and Retry is dead (1594-1609) | X | N: a repeated failure redraws the same words | R: list drawn, the line goes | X | 2 | the `.problem` paragraph shown when a tree is drawn has no Retry (2503) |
| 31 | Toast **Undo** (after Done/Reopen, 8 s) | `Ask::Undo` → `act(Undo)` | R: "marked done · Undo" (todoparts.rs:392) | R: toast ends (toast.ts:76) | N: nothing until kept | R: chip "sending" | R: Error toast in the core's words (1680) | N: no word; the row flips back to open with "sending"; an Undo already running is dropped silently (1414) | X | 3 | `u` key (#37): the same act, no toast either; todo page Undo, same `said` |
| 32 | `j`/`k` move cursor | `Keyed::Move` | X: no visible cursor until moved | R: focus moves to the line/head (1793-1796, 1806-1822) | X | X | X | R | X | 1 | — |
| 33 | `l`/Enter open | `Keyed::Open` | X | R: unfold → open in place → navigate (1749-1770) | X | X | X | R | X | 2 | Row tap (#1) toggles instead |
| 34 | `h` close | `Keyed::Close` | X | R: close in place → fold → climb to the parent (1773-1791) | X | X | X | R | X | 2 | — |
| 35 | `c` Done (Tend if recurring) | `Keyed::Act{Done}` | X | N: nothing until kept; no button to disable; on a card head or with no cursor, nothing at all (1826-1828) | N: nothing | R: chip "done · sending" | R: as #5; inapplicable → toast "x is completed — nothing to complete" (1843-1854) | R: toast + Undo | R: as #31 | 4 | Done capsule (#5) greys while running |
| 36 | `x` Cancel | `Keyed::Act{Cancel}` | X | N: as #35 | N | R: chip "cancelled · sending" (2036) | R: as #35 | R: toast "cancelled" + Undo | R: as #31 | 4 | **the only Cancel on the list**; todo page has a Cancel button |
| 37 | `u` Undo last event | `Keyed::Undo` | X | N: nothing; on a card head, nothing ever (1857-1859) | N | R: chip "sending" | R: Error toast (1680) | N: no toast or word of what was undone (`said` → nothing for Undo, todoparts.rs:401) | X | 2 | toast Undo (#31) |
| 38 | `U` Redo | `Keyed::Redo` | X | N: as #37 | N | R: chip | R: Error toast | N: as #37 | X | 2 | — |
| 39 | `/` search | `Keyed::Search` | X | R: finder opens, focus in search (1863-1867) | X | X | X | R | X | 1 | Find button (#11) |
| 40 | `n` add | `Keyed::Add` | X | R: sheet up, focus (1869) | X | X | X | R | X | 1 | Handle (#20); Add a subtodo (#10) wipes the draft, `n` does not |
| 41 | Escape | `Keyed::Escape` (+ shell layers for the sheet) | X | R: closes the in-place row, else clears the cursor (1870-1877); the sheet closes via layers.ts:82 | X | X | X | R | X | 1 | — |
| 42 | Head links ("N waits on you", "Finish setting up", "Today's briefing") | — (href) | R (2375, 2496, 2500) | R: navigation | X | X | X | R | X | 1 | — |

#### How a row draws `Unsent` (todos.rs:2031-2059, 2092)

| Unsent | class on the row | chip text |
|---|---|---|
| `Sending`, completed | `pending act-Sending` | "done · sending" |
| `Sending`, cancelled | `pending act-Sending` | "cancelled · sending" |
| `Sending`, open or none | `pending act-Sending` | "sending" |
| `AwaitingTrust` | `pending act-AwaitingTrust` | "waits for this device to be trusted" |
| `Refused` | `pending act-Refused` | "refused: open it" |

- The line is kept on the list while it is unsent, or while it is owed until a drawn reading holds it (953-960, 1504-1510, 1521-1531). Its card is forced open (1113-1129).
- `Sending` also stands for "the box is out of reach". A failed chain hand-over is swallowed with `.catch(() => {})` (chainsync.ts:197, 204), and written.ts:84 swallows it too. The chip stays "sending" with no word that nothing is going.


### 4.2 The todo page, the Typst editor and the Typst list

#### 4.2a Todo page: lifecycle, note, build (todo.rs, todoparts.rs)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | "Done" / "Did it" button, act row | `Run(Done\|Tend)` | R: button in actrow (1237-1241, todoparts 106-116) | R: this button Disabled (1238-1241, 530) | R: stays disabled until kept | R: no mark on the page (977-1024); the shell's outbox says it once after 5 s (outbox.rs) | W: tab-refused → error toast of keep's words (970-973) R; box-refused → generic browser-wide "The box refused N…" box, head still "completed" (1442-1471) | R: toast "marked done"+Undo / "done again" (todoparts 390-399), Reopen button, note cleared (1038) | R: fold flips back, Done/Cancel return, no words (940) | 6 | List row says "done · sending" (todos.rs:2035), page says nothing; Typst list "Done" has no busy state and the same label for Tend (typstlist 303-307, kit.typ:48,63) |
| 2 | "Cancel" button, act row | `Run(Cancel)` | R: (1251-1252) | R: disabled (1238) | R: disabled | R: as #1 | W: as #1 | R: toast "cancelled"+Undo | R: as #1 | 6 | List "cancelled · sending" (todos.rs:2036); Done stays enabled while Cancel is in flight, so both can be sent |
| 3 | "Reopen" button (closed todo) | `Run(Reopen)` | R: (todoparts 110) | R: disabled | R: disabled | R: as #1 | W: as #1 | R: toast "reopened"+Undo | R: as #1 | 6 | — |
| 4 | "Confirm" button (unconfirmed) | `Run(Confirm)` | R: shown with the "unconfirmed" chip (todoparts 112-114, 244) | R: disabled | R: disabled | R: as #1 | W: as #1 | R: toast "confirmed", chip gone (todoparts 397-400) | X: not undoable (todoparts 85-90) | 5 | Saving an edit of an unconfirmed record also confirms it (1911) and says "updated id", not "confirmed" |
| 5 | "Undo" on the toast | `Ask::Undo`→`run(Acting::Undo)` | R: toast button "Undo" (todoparts 392-396) | N: nothing until the fold moves; busy state invisible (940, 528-541) | N: nothing | R: fold shows it undone; the shell's outbox says it once after 5 s (outbox.rs) | W: tab-refused → toast R; box-refused → generic box (1442) | R: fold flips back; no words (said: Undo → nothing, todoparts 401) | X: no Redo control | 3 | Typst list's Undo uses the same `Asked` path (todoparts 375-386) |
| 6 | "Why, or what next" field, act row | `Note(String)` | R: field (1254) | R: typed | X | X | X | R: cleared after a kept act (1038); kept after a refusal | X | 2 | Edit form has its own "Why, or what next" note (1927), and it is a separate value |
| 7 | "Build it" button (builder, open) | `Build` | R: "Build it" (1244) | W: "Building…" (1246); after an earlier refusal, the old refusal and an enabled button stay until kept (1247, pending.rs:118-124) | R: "Building…" with spinner | W: "Building…" forever while the ask never reaches the box | R: box's reason above the button (886-889, 1247); tab-refused → error toast (930-938) | R: goes to the build conversation (880-885) | X | 4 | — |

#### 4.2b Todo page: Edit panel (todo.rs Edit, form.rs Markup/Pricing, groups_row)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 8 | "Edit" disclosure | `Edit(Toggle(b))` | R: disclosure (1269-1272) | R: form opens on the entry's record (582-586) | X | X | X | R: open/shut | X | 2 | — |
| 9 | Body editor (Typst) | `Edit(Body)` via `Markup::view @input` (form.rs:122-138) | R: textarea with preview (1913) | R: text, shade (editor rows E1-E9) | X | X | X | W: a box page whose record differs from the one the form opened on (it can differ only in `rich`) resets every typed field without a word (790-797, 826) | X | 2 | — |
| 10 | Detail editor (Typst) | `Edit(Detail)` | R: (1915) | R | X | X | X | W: same silent reset (790-797) | X | 2 | — |
| 11 | "what it is blocked on" field | `Edit(Waiting)` | R: (1917) | R | X | X | X | R | X | 2 | — |
| 12 | "change the cycle" checkbox | `Edit(Reprice)` | R: (1918-1919) | R: cycle fields appear (1920) | X | X | X | R | X | 2 | — |
| 13 | Cycle kind choice | `Edit(Price(Kind))` | R: (form.rs:297-302) | R | X | X | X | R | X | 2 | — |
| 14 | Cycle days | `Edit(Price(Days))` | R | R | X | X | X | R | X | 2 | — |
| 15 | "just after a pass" slider | `Edit(Price(From))` | R | R: pie follows | X | X | X | R | X | 2 | — |
| 16 | "where it settles" slider | `Edit(Price(To))` | R | R | X | X | X | R | X | 2 | — |
| 17 | "Why the new cycle" field | `Edit(Rationale)` | R: (1922) | R | X | X | X | R | X | 2 | — |
| 18 | Edit note field | `Edit(Note)` | R: (1927) | R | X | X | X | R | X | 2 | #6 |
| 19 | "Cancel" (edit) | `Edit(Cancel)` | R: (1925) | R: form shuts; typed text dropped without asking (588-591) | X | X | X | R | X | 2 | — |
| 20 | "Save changes" | `Edit(Save)` | R: (1926) | R: Disabled (1265, 1926) | R: disabled | R: the head shows the edit as its source with no note, and Why, Moves and History say "As of" the time the box's page was read (`Model::shown`, `Model::dated`) | W: check failed or tab-refused → words under the form + announce (592-596, 951, 1929) R; box-refused → generic box, the edit still shown as made | R: form shuts, toast "updated id" (1041-1046) | X: no undo offered | 5 | — |
| 21 | Group chip (Groups row in the edit form) | `Regroup(group, how)` | R: switch lit where it is a member (1935-1945) | N: chip unchanged until the fold moves; another chip's tap is dropped while one is in flight (492-493, 525) | N | R: no mark on the page; the shell's outbox says it once after 5 s (outbox.rs) | W: tab-refused → toast R; box-refused → generic box | R: toast "regrouped id" (1060-1063), names no group and no join/leave | X | 3 | — |

#### 4.2c Todo page: Defer, Level, Moves (todo.rs, gives.rs)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 22 | "Defer to…" disclosure | `Defer(Toggle)` | R: (1285-1287) | R: opens on tomorrow (623-630) | X | X | X | R | X | 2 | — |
| 23 | Defer date field | `Defer(Day)` | R: (1281) | R: (opens box if shut, 621-630) | X | X | X | R | X | 2 | — |
| 24 | "Defer" button | `Defer(Send)` | R: (1282) | R: Disabled | R: disabled | R: nothing on the page shows a deferral; the shell's outbox says it once after 5 s (outbox.rs) | W: bad day → "Pick a date to defer to." under the field (644-648) R; tab-refused → **toast only**, not under the field (refused() maps Defer to None, 955-973); box-refused → generic box | R: toast "deferred id to day", panel shuts (1048-1057) | X | 4 | — |
| 25 | "Set the level…" disclosure (situation) | `Level(Toggle)` | R: (1331-1333) | R: opens with the current % (725-731) | X | X | X | R | X | 2 | — |
| 26 | Level percent field | `Level(Percent)` | R: (1325) | R | X | X | X | R | X | 2 | — |
| 27 | "Why this level" field | `Level(Why)` | R: (1326) | R | X | X | X | R | X | 2 | — |
| 28 | "Set level" | `Level(Send)` | R: (1327) | R: Disabled | R: disabled | R: head % from the fold is new; "Why this number" says "As of" the time the box's page was read (`Model::dated`) | W: "Give the level as a whole percent, from 0 to 100." / tab words under the form (750-754, 952, 1329) R; box-refused → generic box | R: toast "set the level of id", form shuts (1064-1069) | X | 5 | — |
| 29 | "Moves…" disclosure | `Moves(Toggle)` | R: (1308-1310) | R: opens empty (674-676) | X | X | X | R | X | 2 | — |
| 30 | Situation chip | `Moves(Pick)` | R: (gives.rs:112-117) | R: row of levels appears | X | X | X | R | X | 2 | — |
| 31 | "done level" field | `Moves(Done)` | R: (gives.rs:122-128) | R | X | X | X | R | X | 2 | — |
| 32 | "missed level" field (dated) | `Moves(Missed)` | R: (gives.rs:129-135) | R | X | X | X | R | X | 2 | — |
| 33 | Moves date field | `Moves(Due)` | R: (gives.rs:145) | R: missed fields appear | X | X | X | R | X | 2 | — |
| 34 | "Set moves" | `Moves(Send)` | R: (gives.rs:146) | R: Disabled (1306) | R: disabled | R: "What doing it moves" says "As of" the time the box's page was read while the fold is ahead of it (`Model::dated`) | W: validation/tab words under the form (gives.rs:77-108, 703-707, 953) R; box-refused → generic box | R: toast "set the moves of id", form shuts (1071-1077) | X | 5 | — |

#### 4.2d Todo page: checklist, folds, page controls

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 35 | Checklist checkbox | `Tick(line)` | R: checkbox (1394-1399) | R: drawn flipped while running (1392-1393) | R: flipped | R: no mark on the page; the shell's outbox says it once after 5 s (outbox.rs) | W: tab-refused → toast, box reverts (949, 970) R; box-refused → generic box, the tick stays | W: the flip is kept only while running; at the answer it reads the fold, which may not have moved yet, so the box can flick back (1027). R: two lines ticked quickly: each `Set` is built from the list with the ticks still on their way applied (`Model::ticking`) | X | 4 | — |
| 36 | "Detail" disclosure | `Flip(Detail)` | R: open by default (131, 1345) | R | X | X | X | R | X | 2 | — |
| 37 | Context "N more" disclosure | `Flip(Context)` | R: (todoparts 426, 1522-1528) | R | X | X | X | R | X | 2 | — |
| 38 | "Written by …" provenance | `Flip(Provenance)` | R: (1427) | R | X | X | X | R | X | 2 | — |
| 39 | "History (n events)" | `Flip(History)` | R: (1540) | R | X | X | X | R | X | 2 | — |
| 40 | Retry (page status, failed fetch) | `Retry` | R: in the Failed/Behind status (chrome.rs:72-80) | N: nothing until slow mark (asked.ts:75-80) | N | R: status/offline note with the reason (1110-1117) | R: error status again | R: page drawn | X | 3 | — |
| 41 | "Reset this replica from the box" | `Reset` | R: in the refusal box, losses counted (1469-1470) | N: no confirm, nothing drawn (483-488) | N | N: the page says nothing if the box cannot be reached (host) | N: no words on the page | R: the box goes once Unsent moves | X | 2 | — |

#### 4.2e Typst editor (editor.rs, host web/src/typst/editor.ts): the body and detail fields

| # | Action (control, where) | Event | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| E1 | Type in the textarea | `Input` | R: textarea, shade, preview (editor.ts:187) | R: text shaded; menu asked (445-457) | R: preview marked stale until compiled (505, editor.ts:163) | X | R: problems "line:col: msg (hint)" (495, 558-569); hang → "the text did not finish compiling within 2 s" (editor.ts:28); tripwire → problem para (editor.ts:170) | R: preview updated (339) | X | 4 | — |
| E2 | Ctrl+Space | `Key(Complete)` | R | N: nothing until the worker answers (276-280) | N | X | N: no offers → nothing drawn (358-359) | R: menu (497-503) | X | 2 | — |
| E3 | Down/Up in the menu | `Key(Down\|Up)` | R: menu open | R: choice moves (282-283) | X | X | X | R | X | 2 | — |
| E4 | Enter/Tab in the menu | `Key(Enter\|Tab)` | R | R: text inserted, caret placed (284-300) | X | X | X | R | X | 2 | — |
| E5 | Escape in the menu | `Key(Escape)` | R | R: menu shuts (287) | X | X | X | R | X | 2 | — |
| E6 | Pointer on a menu item | `Picked` | R: (editor.ts:155) | R: inserted (459) | X | X | X | R | X | 2 | — |
| E7 | Click in the text | `Clicked` | R | N: hover asked; nothing until the answer (460-463) | N | X | N: empty hover | R: hover line (162) | X | 2 | — |
| E8 | Arrow key up | `Arrowed` | R | N: as E7 (464-467) | N | X | N | R | X | 2 | — |
| E9 | Leave the field | `Blurred` | R | R: menu shuts (468) | X | X | X | R | X | 1 | — |

#### 4.2f Typst-drawn list (typstlist.rs; buttons in web/typst/kit.typ)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| T1 | Row "open" button | `Intent("open ref")` | R: (kit.typ:58) | R: Go to the todo (296-301) | X | X | N: an intent that does not parse is dropped silently (316) | R | X | 2 | The list page's row open |
| T2 | "Done" button (row and open pane) | `Intent("complete ref")` | R: "Done" (kit.typ:48,63) | N: no busy state, so it can be tapped again (303-307) | N | R: no mark in this view; the shell's outbox says it once after 5 s (outbox.rs) | N: tab-refused → toast (todoparts 380-383) R; box-refused → nothing in this view | R: toast "marked done"+Undo (a recurring todo says "done again" under a "Done" label), row leaves when the fold moves | R: row returns | 3 | #1: the page disables, uses Tend's label "Did it", clears the note; list rows say "done · sending" |
| T3 | Toast "Undo" after T2 | `Asked::Undo` | R | N: nothing until the fold moves (todoparts 377) | N | R: the shell's outbox says it once after 5 s (outbox.rs) | N: tab-refused → toast; box-refused → nothing | R: row back, no words | X | 2 | #5 |

### 4.3 The Inbox, its cards, Settings and the Needs-you popup

#### Inbox page (`inbox.rs`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| I1 | "Setup · n things to set up" fold | `Flip(Setup)` | R: shut disclosure with count (inbox.rs:500-519) | R: opens; shelf kept (inbox.rs:227-231,360-363) | X | X | X | R: setup cards + "Open Settings" (inbox.rs:504-518) | X | 2 | I2, C1: same Disclosure |
| I2 | "Settled today: n decisions" fold | `Flip(Settled)` | R: shut disclosure (inbox.rs:554,574) | R: opens (inbox.rs:227-231) | X | X | X | R: completed/cancelled rows with time (inbox.rs:555-572) | X | 2 | I1 |
| I3 | Links: card's conversation title, "Open Settings", "Open its conversation" | none (href) | R: link (inbox.rs:509-513,530; card.rs:1210-1214) | R: navigates | X | X | X | R: page opens | X | 1 | C17 Reply also goes to the conversation, with the card attached |

#### Card (`card.rs`), as drawn in the Inbox (`Placed::Inbox`/`Setup`) and Settings (`Placed::Settings`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| C1 | "Details" fold | `Ev::Details` | R: shut disclosure (card.rs:1175) | R: flips (card.rs:433-436) | X | X | X | R: sources, fields, body, rows (card.rs:1176-1186) | X | 2 | Opens by itself when a question opens (card.rs:438-440) |
| C2 | One-press answer (`Asks::Now`) | `Ev::Yes(n)` | R: labelled button (card.rs:918-920) | R: act row becomes spinner (card.rs:467,553,1058) | R: spinner, no words (chrome.rs:306-307) | W: toast "Tapped", then buttons back as if untapped (card.rs:464,525; routes.rs:369) | W: toast "The box refused a tap: …"; card shows buttons (pending.rs:109 unreachable) | R: "Tapped HH:MM · at the box", then outcome; row leaves for Settled (card.rs:997) | X | 6 | C5 needs two presses; C7 toasts its done word, not "Tapped" |
| C3 | Answer that asks a question (Confirm/Always/Endorse) | `Ev::Open(Confirming)` | R: labelled button (card.rs:921-922) | R: question + yes + "No" + note field; details open (card.rs:438-440,1066-1084) | X | X | X | R: kept in device register (card.rs:494-499) | X | 2 | C12 also opens a field, but focuses it; this one does not |
| C4 | Note field "Why, or what next" | `Ev::Typed` | R: empty field (card.rs:1077-1083) | R: words; register written per keystroke (card.rs:605,494-499) | X | X | X | R | X | 1 | C13 the same |
| C5 | Confirm, second press (yes label) | `Ev::Yes(n)` | R: question + yes button (card.rs:1074-1075) | R: spinner (card.rs:467,1058) | R: spinner, no words | W: toast "Tapped", card back at first buttons; question and note gone (card.rs:452,479,525) | W: as C2 | R: "Tapped … · at the box", then outcome (card.rs:997) | X | 6 | C2 one press |
| C6 | Always, second press | `Ev::Yes(n)` (always=true) | R: as C5 (card.rs:651) | R: spinner | R: spinner | W: as C5 | W: as C2 | R: as C5 | X | 6 | C5 is the same except for `always` |
| C7 | Endorse ("Yes, trust it", device card) | `Ev::Yes(n)` → `Out::Endorse` | R: question + "Yes, trust it" (inbox card.rs:445-450) | W: row snaps back to idle buttons while signing; no sealing yet (card.rs:488,1390-1394) | R: spinner once signed (card.rs:1393) | W: toast "trusted" though only kept; buttons back (card.rs:1357,528) | W: signing fails → error toast (vouch.ts:13-15); door as C2 | R: at the box, then outcome | X | 6 | C5 toasts "Tapped"; this toasts "trusted" |
| C8 | "No" in a question | `Ev::Close` | R: "No" (card.rs:1076) | R: idle buttons; note dropped (card.rs:606) | X | X | X | R | X | 1 | C16 and C22 say "Keep" for the same act |
| C9 | Secret field typing ("Paste it here") | `Ev::Entered` | R: masked field (card.rs:902-909) | R: words; clears "Paste the value first." (card.rs:441-444,911) | X | X | X | R | X | 2 | — |
| C10 | Secret answer (button, or Enter in field) | `Ev::Yes(n)` + `Secret::Field` | R: field + button; empty → "Paste the value first." under the field (card.rs:445-447,907) | R: spinner, field hidden (card.rs:467,1028,1037) | R: spinner; a GET to the box for the card key (acts.ts:58) | W: "Tapped", buttons back, typed value still in field, entry reset → "Paste the value first." (card.rs:457) | W: offline GET fails → toast in raw network words (program.ts:107); same full-field trap | R: at the box, then the field leaves (card.rs:1029) | X | 6 | Enter answers here but not in C4/C13 (C11) |
| C11 | Enter in note/reason field; Escape in secret field | `Ev::Typed(same)` / `Ev::Entered(same)` | R: field | N: nothing happens (form.rs:38; card.rs:913) | X | X | X | X | X | 1 | Enter in the secret field submits (card.rs:912) |
| C12 | "Dismiss" (opens a reason) | `Ev::Open(Saying dismiss)` | R: "Dismiss" (card.rs:970-976) | R: "Why not?" field + "Dismiss" + "Keep"; focus to field (card.rs:491-493,1086-1090) | X | X | X | R: kept in device register | X | 2 | C19 has the same label but a different verb and placeholder |
| C13 | Reason field typing | `Ev::Typed` | R: empty field (card.rs:875-883) | R: words, register written per keystroke | X | X | X | R | X | 1 | C4 |
| C14 | "Dismiss" pressed with an empty reason | `Ev::Dismiss` | R: field + Dismiss | N: focus only, already in field; no words (card.rs:592-596) | X | X | X | X | X | 1 | C10's empty case says "Paste the value first." |
| C15 | "Dismiss" with a reason | `Ev::Dismiss` | R: field + Dismiss (card.rs:1088) | R: spinner (card.rs:467) | R: spinner, no words | W: toast "Tapped" (not "dismissed"), card back at idle buttons, reason cleared (card.rs:461-465,479) | W: as C2 | R: row leaves to "Settled today … cancelled" (inbox.rs:564-569) | X | 6 | C21 (Drop) the same |
| C16 | "Keep" (cancels dismiss) | `Ev::Close` | R: "Keep" (card.rs:1089) | R: idle buttons; reason dropped (card.rs:606) | X | X | X | R | X | 1 | C8 "No" |
| C17 | "Reply" (Inbox only, not Settings) | `Ev::Reply` | R: "Reply" (card.rs:1217-1222) | R: goes to the conversation with the card referenced (inbox.rs:399-413) | X | X | X | R: conversation opens | X | 1 | Not drawn in Settings (card.rs:1221) |
| C18 | Fix link button (`CardLink::Fix`) | `Ev::Fix` | R: label button, writers only (card.rs:1280-1282) | R: spinner in act row; the Fix button stays pressable (card.rs:467-476,553) | R: spinner | N: spinner forever, no words; waits for card to move (card.rs:417,529-533) | W: tab refusal toast is right (card.rs:539); door refusal leaves spinner forever | R: goes on to the fix's place (card.rs:417,534,186) | X | 4 | — |
| C19 | Coding session "Dismiss" (opens a reason) | `Ev::Open(Saying drop)` | R: "Dismiss" on a running/reported session (card.rs:842-850,866) | R: field + "Dismiss" + "Keep" (card.rs:860-864,491) | X | X | X | R | X | 2 | C12. Unreachable in Inbox/Settings: only open proposals are listed (waiting.rs:203-207) |
| C20 | Coding "Dismiss" with an empty reason | `Ev::Drop` | R | N: focus only (card.rs:592-596,613) | X | X | X | X | X | 1 | C14 |
| C21 | Coding "Dismiss" with a reason | `Ev::Drop` | R (card.rs:862) | R: spinner (card.rs:852) | R: spinner | W: toast "Tapped" (not "Dropped"); "Dismiss" back (card.rs:461-465,866) | W: as C2 | R: "Dropped: reason" (card.rs:813) | X | 5 | C15 |
| C22 | Coding "Keep" | `Ev::Close` | R (card.rs:863) | R: back to "Dismiss" | X | X | X | R | X | 1 | C8, C16 |
| C23 | Card links: help page, "Trust it →", sources, open todo/message/file, coding URL | none (href) | R (card.rs:1277-1279,949,788,759,768-775,821) | R: navigates | X | X | X | R | X | 1 | — |

#### Settings (`settings.rs`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S1 | "Retry" in status | `Msg::Retry` | R: "Could not load: e Retry" / "Could not refresh… Retry" (chrome.rs:154-167) | N: nothing changes; no busy state (settings.rs:421) | R: "As of …; asking the box again…" once long (chrome.rs:160) | X | R: failure words again | R: page drawn | X | 3 | — |
| S2 | Offer button ("Connect an account") | `Run(Begin)` | R: titled button, writers only (settings.rs:1001-1013) | R: disabled (settings.rs:406,1006) | R: disabled while the line is sealed locally | X | R: error toast (settings.rs:569) | R: goes to the conversation, focused (settings.rs:573-576) | X | 3 | The "Ask to add or change anything" link opens without a line |
| S3 | "Replace {label}" | `Run(Replace)` | R (settings.rs:953-965) | R: disabled (settings.rs:956) | R: disabled while kept | N: toast "The card for the new value comes…", button live, nothing waits (settings.rs:585-588) | N: box decline never shown; asks not read (settings.rs:316-334) | R: card appears in the line (settings.rs:362-371) | X | 3 | — |
| S4 | "Enter the code from the box" | `Pairing(Open "")` | R (settings.rs:1077,1110-1115) | R: form opens; field not focused (settings.rs:1079-1088) | X | X | X | R | X | 1 | Also drawn beside a pending key ask |
| S5 | Code field typing (Enter/Escape) | `Pairing(Open code)` | R: "BCDF-GHJK" (settings.rs:1081-1085) | R: words; Enter does not submit (form.rs:38) | X | X | X | R | X | 1 | C11 |
| S6 | "Trust this device" (code) | `Run(Pair)` | R: disabled while empty (settings.rs:1086) | R: spinner "Trusting this device…" (settings.rs:409-414,1091) | R: same | X | R: no answer → "No answer came from the box…" + "Ask again"; 4xx → toast, form back (settings.rs:553-566) | R: syncs; closes when the key reads trusted (settings.rs:579,354-358) | X | 4 | S8 is the other way to trust |
| S7 | "Cancel" (code form) | `Pairing(Closed)` | R (settings.rs:1087) | R: form shut | X | X | X | R | X | 1 | — |
| S8 | "Ask to trust this device" | `Run(AskTrust)` | R (settings.rs:1161-1165) | R: "Waiting for a trusted device to tap the card in the Inbox." (settings.rs:1092-1093,1170) | R: same | X | R: as S6; 4xx closes and re-reads (settings.rs:560-562) | R: same words until trusted (settings.rs:580) | X | 3 | S6 |
| S9 | "Ask again" | `Run(trust.act())` | R (settings.rs:1100-1107) | R: back to the waiting line | R | X | R: as S6 | R: as S6/S8 | X | 3 | S6/S8 |
| S10 | "Use a new key on this device…" | `Run(Renew)` | R: label varies by standing (settings.rs:1147-1194) | R: disabled (settings.rs:1144,1153) | R: disabled (local key) | X | R: error toast + re-read (settings.rs:568) | R: new key, "not trusted yet" (settings.rs:581-584,1062) | X | 3 | No confirm even on a trusted key |
| S11 | Card acts in Settings (C1–C16, C18; grant inside link card) | `Msg::Card` | R: as C rows, no Reply (card.rs:1221) | R: as C rows | R: spinner | W: as C2/C5; then the overview is read again (settings.rs:400-402) | W: as C2 | R: as C rows | X | 6 | Inbox card: Reply and conversation link only there |
| S12 | "Ask to add or change anything"; "How to set this up at the box" | none (href / native details) | R (settings.rs:528,940-945) | R: navigates / opens | X | X | X | R | X | 1 | — |

#### Needs-you popup (`needsyou.rs`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| N1 | "Open" | href + `Close(k)` | R: "Needs you" + text + Open + × (needsyou.rs:185-191) | R: goes to the Inbox row; popup closes (needsyou.rs:189,176) | X | X | X | R: row scrolled into view (inbox.rs:337-346) | X | 2 | N2 |
| N2 | "×" (title "Later") | `Close(k)` | R (needsyou.rs:190) | R: popup gone (needsyou.rs:176) | X | X | X | R: never pops again; baseline (needsyou.rs:112-118) | X | 1 | N1 |

### 4.4 Conversations, the composer, the secretary stream and memory

#### A. Conversation page and panel (conversation.rs, refused.rs, answer.rs)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A1 | Rename button, page head | `Rename` | R: "Rename" beside title, writers only (1369-1371) | R: field replaces title, holds stored name, focused (654-659) | X | X | X | R: field open (1356) | X | 2 | Topic "Rename" opens a sheet with Rename/Cancel (secretary.rs:893) |
| A2 | Type the new name | `Renamed` | R: field (1357) | R: words shown (661-666) | X | X | X | X | X | 1 | — |
| A3 | Commit the name (Enter in field) | `Named(Some)` | R: field with words (1360) | N: field stays open, no wait mark (733) | N: same, nothing until seal answers | N: title reads new name; no word that the box lacks it (own_words reads turns only, 1625) | R: toast with seal error, field kept (1291); for good: row "The box refused what you wrote: …" + title (refused.rs:81) | R: field closes (1296), title from replica (1336) | X | 4 | Topic rename closes its sheet at tap (secretary.rs:477) |
| A4 | Leave rename (Escape) | `Named(None)` | W: no Cancel control; a phone keyboard has no Escape (1356-1362) | R: field closes (667-670) | X | X | X | X | X | 1 | Topic sheet has a Cancel button (secretary.rs:1061) |
| A5 | Erase, in turn's "…" menu | `Erasing(Some)` | R: "Erase" in menu (1529) | R: "Erase these words for good? Now the box deletes…" + Erase/Keep, menu held open (1522, 1602) | X | X | X | X | X | 2 | — |
| A6 | Keep (closes the confirm) | `Erasing(None)` | R: "Keep" (1525) | R: confirm closes (626-629) | X | X | X | X | X | 1 | — |
| A7 | Erase (confirm) | `Erase(i)` | R: "Erase" confirming (1524) | W: confirm vanishes, words still shown (631) | N: words stay, no mark until the seal lands | W: turn drawn erased; the box still holds the words, no word says so (1519, 1561) | N: for good, no row (erase has no words, held_replica.rs:367); words reappear | R: turn drawn gone, data-gone (1561) | X | 4 | — |
| A8 | Reply, under a turn | `Quote` | R: "Reply" (1600) | R: composer gets "> quote", focused (composer.rs:375-392) | X | X | X | X | X | 1 | Card Reply attaches a reference chip instead (858-861) |
| A9 | Copy / Copy Typst / block Copy / refusal Copy | `Copy` | R: button (answer.rs:27, refused.rs:83) | X | X | X | R: toast with clipboard error (effects.ts:70) | R: toast "Copied" (effects.ts:69) | X | 2 | Secretary block Copy is the same |
| A10 | Folds: Earlier attempt, Checked…, Show as text, "…" | `Flip` | R: disclosure (1753, 1766, answer.rs:93,109) | R: opens/shuts (675-679) | X | X | X | X | X | 2 | Secretary "What the box asked" sets an absolute fold (secretary.rs:376) |
| A11 | Earlier… | `Earlier` | R: shown when first>0 (1945) | N: button stays, nothing until the window rereads (613-616) | N: same | X | R: "Not on this device yet: N lines of this conversation (why)." (1329) | R: older rounds, scroll kept (1139) | X | 3 | Secretary "Earlier"; chats "Show older · N" |
| A12 | ↓ new answer pill | `Pill` | R: pill when reader drifted (1953) | R: scrolls to end, pill hides (618-622) | X | X | X | X | X | 1 | — |
| A13 | Hide (panel) | `Hide` | R: "Hide" (695) | R: panel released (674) | X | X | X | X | X | 1 | — |
| A14 | Stop button; Escape in composer | `Stop`, `Ev::Stop` | R: only while running (1854,1879) | N: nothing changes (784-796) | N: Stop stays; each tap seals another Stop | N: Stop and "Thinking ·" stay, no word; not a turn | R: toast with seal error (1282) | R: state Idle frame hides Stop (200-201) | X | 2 | Escape cancels an edit instead when editing (composer.rs:499) |
| A15 | Regenerate | `Regenerate` | R: idle with an again question (1855,1880) | N: nothing changes (829-847) | N: same | N: no turn carries the line, so no "Sending…" (1625) | R: toast with seal error (1282); for good, nothing | R: "Thinking ·" clock, new answer (1858) | X | 3 | Edit question, then Send unchanged |
| A16 | Edit question button; ArrowUp in empty box | `Edit`, `Ev::Up` | R: "Edit question" (1881) | R: words in box, banner "Editing your question — Send asks it again" (767) | X | X | X | X | R: Cancel empties the box (538-543) | 2 | ArrowUp does nothing on the secretary page (secretary.rs:500) |
| A17 | Forget, on a "Remembered" receipt | `Forget(fact)` | R: "Forget" (1716) | N: nothing until the asks store moves (647-653) | R: spinner "Forgetting…" (1723) | W: "Forgetting…" forever; failed post silent (telling.rs:173) | R: toast "Could not forget fact N: …" (1304); declined: problem + Forget (1725) | R: no Forget once the box has done it; the window is read again and the receipt reads "forgotten" | X | 4 | Memory page Forget rereads memory; its toast has no prefix |
| A18 | Dismiss, refused own line | `Dismissed` | R: "The box refused what you wrote: why" + words + Copy/Dismiss (refused.rs:80-85) | N: nothing until the device row moves (673) | N: brief | X (device only) | R: toast "What you did with a refused line was not kept on this device (…); a reload shows it again." (storeset.ts:458) | R: row leaves | X | 2 | Auto take-back acts on a question refusal with no press (1501-1511) |

#### B. Composer (composer.rs, on the conversation page, the panel and the secretary page)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| B1 | Type in the box | `Ev::Typed` | R: "Ask, or say what to do" (751) | R: words shown; draft kept on device (447, 324-331) | X | X | X | X | X | 1 | — |
| B2 | Send arrow; Ctrl/⌘-Enter; Enter on a physical keyboard (conversation and panel) | `Ev::Send` | R: send arrow; "unsaid" when empty (757,763) | N: words stay, button live; a second press is silently dropped (561,579) | N: seal waits on stores ready and the lock, nothing drawn (storeset.ts:361) | W: turn says "Sending…" while the stream retries, though the post failed silently (1463) | R: toast + words back into an empty box (1959-1973); for good: row or words placed back (1501) | R: box empties (415), turn, "Thinking ·" (1858) | X | 6 | Secretary-page Send has no per-turn word (B3) |
| B3 | Send (secretary stream page) | `Ev::Send` → `say` | R: same capsule | N: as B2 | N: as B2 | N: round drawn like any other; no stream, no retry (secretary.rs:508-526) | N: for good, nothing on this page; words never come back (no refusals/taken_back) | R: box empties (529-533); round appears, topics tagged (545-567) | X | 3 | Conversation page draws "Sending…", "Not sent…" and refusal rows |
| B4 | Attach a photo or PDF (clip) | `Ev::Picked` | R: clip, "Attach a photo or PDF" (758) | R: thumb at once (514) | R: thumb; put follows (program.ts Hold) | N: thumb looks the same whether or not the box has the file | R: toasts "At most N files in one turn." / "That file could not be read." (461,630); withheld: "name: why." + choices (711) | R: thumb | X | 4 | — |
| B5 | Remove file × | `Ev::Unfiled` | R: × "Remove" (728) | R: thumb leaves (525-529) | X | X | X | X | X | 1 | "Don't send it" does the same step (471) |
| B6 | Remove reference chip × | `Ev::Detached` | R: × on chip (736) | R: chip leaves (467-470) | X | X | X | X | X | 1 | — |
| B7 | Keep it private (withheld file) | `Ev::KeepPrivate` | R: "Keep it private" (715) | R: button disabled (479,715) | N: only disabled, no words or spinner | R: Put is live; toast with the request's error, button re-enabled (607) | R: toast with box's why (606) | R: lock chip "Kept private in your Drive at …" (661) | X | 3 | — |
| B8 | Don't send it | `Ev::Drop` | R (716) | R: block and file leave (471) | X | X | X | X | X | 1 | Same as × (B5) |
| B9 | Keep mine (draft typed elsewhere) | `Ev::KeepMine` | R: "This draft was also typed elsewhere…" (741) | R: offer leaves (488-491) | X | X | X | X | X | 1 | — |
| B10 | Take the other words | `Ev::Take` | R: button with other words (743) | R: box takes them (492-496) | X | X | X | X | X | 1 | — |
| B11 | Cancel (editing banner) | `Ev::Cancel` | R: "Cancel" (769) | R: banner and box empty (538-543) | X | X | X | X | X | 1 | Escape while editing (499) |

#### C. Secretary stream page (secretary.rs), chats list (chats.rs), conversations page (conversations.rs)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| C1 | Search conversations field (both pages) | `Searched` | R: "Search" (chats.rs:174) | R: stream or list replaced by placeholder rows (chats.rs:100,223) | R: status Waiting until the 250 ms rest and the read (chats.rs:155) | X (device search) | R: "The search did not run: …" (chats.rs:224) | R: hits; "Nothing said matches “q”."; "Searched N of M…" (chats.rs:202-227) | X | 4 | Same on both pages |
| C2 | Topic toggle chip in the bar (link) | href | R: chip with count, pressed state (879-891) | R: address moves, filter applies | X | X | X | X | X | 2 | — |
| C3 | Rename topic | `Rename(t)` | R: "Rename" on a chosen or disputed chip (893) | R: sheet "Rename “t”", focused (384-392) | X | X | X | X | X | 1 | Conversation rename is an inline field (A1) |
| C4 | Add topic (+ on a round) | `Add(target)` | R: "+ Topic" (988) | R: sheet "Add a topic" with offers (393-401) | X | X | X | X | X | 1 | — |
| C5 | Type in the topic sheet | `Typed` | R: field (1055) | R: live check: "“t” is a new topic." etc.; Add disabled until it fits (1019-1031,1060) | X | X | X | X | X | 2 | — |
| C6 | Add/Rename button, Enter, or an offered chip | `Submit`, `Write` | R: disabled until ready (1060) | R: sheet closes at tap (477) | N: bar and chip unchanged until the replica keeps it | N: drawn as done; failed post silent (telling.rs:173) | R: toast with keep error (789-791); for good: "The box refused a topic: …" (telling.rs:188) | R: chip or bar; rename moves the address (783) | X | 3 | Keep ✓ (C8) adds without a sheet |
| C7 | Take a topic off a round × | `Chip(Remove)` | R: × "Take t off this round" (997) | N: chip stays until the replica moves (402) | N: same | N: drawn gone; no word the box lacks it | R: toast (789) | R: chip leaves | X | 2 | — |
| C8 | Keep a suggested topic ✓ | `Chip(Add)` | R: ✓ "Keep t on this round" (1003) | N: as C7 | N | N: drawn settled; no word | R: toast (789) | R: chip loses "suggested" | X | 2 | Sheet Add (C6) |
| C9 | Close the sheet: Cancel, Escape, panel close | `Close` | R: "Cancel" (1061) | R: sheet leaves (415-418) | X | X | X | X | X | 1 | Conversation rename has no Cancel (A4) |
| C10 | Earlier (stream) | `Earlier` | R: "N of M rounds · Earlier" with pie (926-929) | N: nothing until the stream rereads (380-383) | N: same | X | X | R: more rounds, scroll kept (717) | X | 2 | Conversation "Earlier…" (A11); chats "Show older" |
| C11 | "What the box asked" fold | `Fold` | R: disclosure (968) | R: opens/shuts (376-379) | X | X | X | X | X | 2 | Conversation folds flip (A10) |
| C12 | Copy, answer block | `Copy` | R: "Copy" (answer.rs:41) | X | X | X | R: clipboard error toast | R: "Copied" toast | X | 2 | A9 |
| C13 | Topics / Reviews · N choice (chats) | `Ev::Filtered` | R: segmented choice (chats.rs:406-417) | R: list filters (chats.rs:283-286) | X | X | X | X | X | 1 | — |
| C14 | Show older · N (chats) | `Ev::More` | R: (chats.rs:426) | R: 30 more rows (chats.rs:288) | X | X | X | X | X | 1 | A11, C10 |

#### D. Memory page (memory.rs)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| D1 | Back "Secretary" | `Back` | R: back control (208) | R: goes back (171-175) | X | X | X | X | X | 1 | — |
| D2 | Retry (status, summaries) | `Retry` | R: retry in the failed status (213; 272) | N: no synchronous change (176) | N: the last reading stays until the answer | X | R: Behind "since…" with why and Retry; "The summaries did not read: …" (77-79, 271) | R: facts and summaries | X | 3 | — |
| D3 | Forget, on a fact | `Run(Forget)` | R: "Forget" (384) | N: nothing until the asks store moves; `Pending::or` unused (178-182) | R: spinner "Forgetting…" (367) | W: "Forgetting…" forever; failed post silent (telling.rs:173) | R: raw keep error toast (164); declined: box's reason + Forget (368) | R: no Forget once the box has done it; the memory is read again and the row goes | X | 4 | Receipt Forget (A17) never rereads; its toast is prefixed |
| D4 | Wrong, on a summary | `Run(Retract)` | R: "Wrong" (394) | N: as D3 | R: "Retracting…" (367) | W: as D3 | R: as D3 | R: no Wrong once the box has done it; the record is read again | X | 4 | — |

### 4.5 Mail, the reading pages, the palette and the web shell
#### Mail page (`mail.rs`)

| # | Action (control, where) | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| M1 | Type in the mail search field | `Typed` | R: field, prompt "notmuch query — from:, subject:, date:" (mail.rs:220) | R: words in field (169-172) | X | X | X | R: field holds words | X | 1 | P3 palette field (searches mail at once, no Enter) |
| M2 | Enter in the search field | `Search` | R: field; no Search button, only Enter or the phone keyboard's Go (219-226) | R: Go to the query's address; old page stays until the new one mounts (173-179, tiles.ts:529) | R: placeholder rows (chrome.rs:153) | X | R: "Could not load: {box words} Retry" (chrome.rs:155) | R: "N messages matching" list (416-428) | X | 3 | P4 palette mail search (subject/sender rows, first GLANCE, no query language) |
| M3 | Escape in the search field | `Typed(current)` | X | N: sets the words to themselves, nothing changes (218, 224) | X | X | X | N: query not restored | X | 0 | `form::field` Escape restores; this one does not |
| M4 | Account chip (All / account) | link → desk `Requested` | R: chip row, the chosen one lit (400-405) | R: address moves | R: placeholder | X | R: Could not load + Retry | R: filtered list | X | 3 | — |
| M5 | Tap a mail row | link → `Requested` | R: row with sender, time, chips (377-386) | R: page moves (tiles.ts:328-333) | R: message placeholder | X | R: "Could not load…" / Gone text (message.rs:266-278) | R: message | X | 3 | P4 palette mail row (same route); thread "open" link |
| M6 | Cancel a watch ("Cancel" on watch row) | `Cancel(id)` | R: "Watching for …, until …" + Cancel (364-373) | N: no model change; Cancel stays enabled until the tab keeps the ask (195-199) | R: spinner "Cancelling…" once asks store says Waiting (358) | N: same "Cancelling…" forever; only storeset's one-time toast (storeset.ts:233-235) | R: tab: toast in its words (323); box: reason beside Cancel (359) | R: no Cancel once the box has done it; the watches are read again (`Heard::control`) | X | 5 | — |
| M7 | Load more | `More` | R: "Load more ›" (435) | R: button disabled (182, 435) | R: disabled, no word or spinner | X | R: box words under button, button live again (301, 431) | W: rows appended (296), then dropped whenever the first page is read again (266-268) | X | 3 | — |
| M8 | Retry (load failed / could not refresh) | `Retry` | R: "Could not load: e Retry" or "Could not refresh: … Retry" (chrome.rs:155,165) | R: Again → placeholder or "As of …; asking the box again…" (200-207, chrome.rs:160) | R: same | X | R: failure line again | R: list | X | 3 | S18 stale-bar Retry (disables itself, says nothing on failure) |

#### Message page (`message.rs`)

| # | Action | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| G1 | Back "‹ Mail" (page head) | `Back` | R: button (238, chrome.rs:180) | R: history back, or replace with Mail when cold (194-202, address.ts:49-52) | X | X | X | R: previous page | X | 1 | S6 crumb Back (same `address.back`, the destination's word as label); S9 browser Back |
| G2 | Retry | `Retry` | R: "Could not load: e Retry" (243) | R: placeholder / "asking the box again…" (203-207) | R | X | R: failure line again | R: message | X | 3 | M8 |
| G3 | Headers disclosure | `Headers(Fold)` | R: "Headers" shut (349, 384-387) | R: opens at once (208-210) | X | X | X | R: facts list | X | 2 | thread message disclosures (T3) |
| G4 | Done / Did it on a todo card | `Done(todo)` | R: "Done"/"Did it" button on an open card (289-292) | R: button disabled (215, 291) | R: disabled, then card dims as the fold takes it (293) | R: card dimmed "resolved" with no mark of its own (it reads no `Unsents`); the shell's outbox says it once after 5 s (outbox.rs) | W: tab: toast in its words, button live again (todoparts.rs:380-383; 186); box refusal: card stays dimmed as done, no word | R: card dims, button gone; toast "marked done" + Undo / "done again" (todoparts.rs:390-401) | R: toast Undo → Revise Undo, card reopens from fold, no toast (todoparts.rs:377) | 5 | Todos list Done draws "done · sending" / "waits for this device to be trusted" / "refused: open it" (todos.rs:2033-2037); this card draws none. Keyboard Act and the todo page are other files. |
| G5 | Card title link / "Whole conversation" | link → `Requested` | R (294, 305-311) | R | R: placeholder | X | R: Could not load + Retry | R | X | 3 | — |
| G6 | A link in the mail ("Links (n)") | none (browser default) | R: label + full URL (313-323) | R: the painter opens any http or https href in a new tab with noopener noreferrer (prosopon `painter.ts`, `hrefOf`), and `address.followed` takes only `#` links | W: app unloads | X | X | W: app gone, Back reboots it | X | 2 | typst rich links and chat links open a new tab with noopener (rich.ts:27-28, chat/refs.ts:19) |

#### Thread, briefing, briefings, calendar, about, unknown (`reading.rs` `One<V>`, `about.rs`, `unknown.rs`)

| # | Action | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| T1 | Back "‹ Mail" (thread) / "‹ Briefings" (briefing) | `reading::Msg::Back` | R: button (reading.rs:230) | R: address.back(fallback) (186-194) | X | X | X | R | X | 1 | G1, S6 |
| T2 | Retry (thread, briefing, briefings, calendar) | `reading::Msg::Retry` | R: failure line + Retry (234) | R: Again → placeholder (195-199) | R | X | R: line again | R | X | 3 | M8; A1 |
| T3 | A thread message's disclosure (sender · time) | `Fold(Message(id))` | R: newest open, others shut (thread.rs:79-84) | R: flips at once (reading.rs:201-203) | X | X | X | R: body shown | X | 2 | G3 |
| T4 | "open" on a thread message | link | R (thread.rs:119) | R | R: placeholder | X | R | R | X | 3 | M5 |
| B1 | Copy under a brief's block | `Copy(text)` | R: "Copy" button (answer.rs:41) | R: nothing until the clipboard answers | X | X | W: browser's raw exception message as a toast (prosopon effects.ts:65-69) | R: toast "Copied" | X | 2 | conversation answers use the same `answer::copy` |
| B2 | "…" More menu on a brief | `Fold(More)` | R: "…" (briefing.rs:118-126) | R: opens | X | X | X | R: Copy, Copy Typst, Show as text | X | 2 | — |
| B3 | Copy / Copy Typst (in the menu) | `Copy(text)` | R (answer.rs:90-91) | R: nothing until clipboard | X | X | W: raw exception text toast | R: "Copied" | X | 2 | B1 |
| B4 | Show as text / Source (saved briefing) | `Fold(AsText / Source)` | R: shut disclosure (answer.rs:93; briefing.rs:146-149) | R: opens | X | X | X | R: source text | X | 2 | — |
| B5 | Links: Reply in the conversation, Earlier briefings, a referenced todo/mail, Briefings rows, calendar Previous / Today / Next, About "saved briefings", Unknown "Back to the todos" | link → `Requested` | R | R: page moves | R: placeholder | X | R: Could not load + Retry | R | X | 3 | — |
| A1 | Retry (About) | `about::Msg::Retry` | R (about.rs:154-159) | R: Again for both readings (124-129) | R | X | R; releases failure said in page (releases.rs:128) | R | X | 3 | M8 |

#### Command palette and shortcuts sheet (`palette.rs`, `sheet.rs`, `shell/sheet.ts`, `shell/keyboard.ts`)

| # | Action | Msg | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| P1 | Open palette (Ctrl/⌘+K) | keyboard `Palette` → `sheet.sheets.find` | W: no on-screen opener anywhere; a phone cannot open it (keys.rs:65,219; main.ts:445 is the only caller) | R: sheet mounts, field focused (sheet.ts:16-48; sheet.rs:79-90) | X | X | X | R: places + commands listed | X | 1 | — |
| P2 | Open the shortcuts (`?`, or the "Keyboard shortcuts" row) | keyboard `Help` / `Then::Keys` | W: key only, as P1 | R: sheet, or the palette changes to it (sheet.rs:224-227) | X | X | X | R: list | X | 1 | `?` toggles it shut too (sheet.ts:51) |
| P3 | Type in the palette | `Ev::Typed` | R: placeholder "Go to a page, or find a todo" (palette.rs:436) | R: local rows re-ranked, first chosen (269-275) | X | X | X | R: rows, or "Nothing matches." (430-432) | X | 2 | M1 |
| P4 | Mail found for the words (≥2 chars, after the typing rests) | `Ev::Typed` → timer → Get | X | N: nothing said while waiting or asking (385) | W: "Nothing matches." while mail is still being asked (430-432) | X | R: "Mail" / "Mail search unavailable" (384) | N: an empty answer draws nothing; R: "Mail" group rows | X | 3 | M2 (searches the whole query; says "No message … matches") |
| P5 | ↑ / ↓ in the palette | `Ev::Move` | R: chosen row lit (411) | R: moves, wraps (340-345) | X | X | X | R | X | 1 | — |
| P6 | Enter / tap a row (page, todo, conversation, mail) | `Ev::Enter` / `Chose` | R: rows | R: sheet goes, address pushed (sheet.rs:232-234; sheet.ts:25) | R: placeholder | X | R: page-load failure line | R: page | X | 3 | S1 bar tab goes through `desk.requested` (push or replace chosen by `tiles::entry`); palette and `g` always push via `address.navigate` |
| P7 | "New todo" / "Search this list" rows | `Then::Press` | R: offered only when the page answers it (palette.rs:175-189) | R: sheet goes, key passed (program.ts Press) | X | X | X | R: the page acts | X | 1 | the `n` and `/` keys |
| P8 | Close the sheet (header, Escape, tap on scrim) | `Msg::Close` | R: header button (sheet.rs:246) | R: Release; focus returns to opener (layers.ts:58-63) | X | X | X | R | X | 1 | More sheet closes by the same stack |

#### Desk and shell (`desk.rs`, `web/src/shell/*`, `view/toast.ts`, `view/act.ts`, `app/newbuild.ts`, `app/theme.ts`)

| # | Action | Msg / handler | before | tap | way | held | refused | done | undone | seen | twins |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S1 | Bar tab / brand "Suzatary" | doc click → `Requested(Outside)` (address.ts:121-126) | R: tab, the active one lit, inbox badge (nav.ts:43-56) | R: bar lights before the page loads (tiles.ts:518-519) | R: old page until the new one mounts, then placeholder (529) | X | R: "This page could not be loaded. Reload" (main.ts:209-216) | R | X | 3 | P6, S15 (differ in push/replace) |
| S2 | More toggle (bar) | nav.ts:113 `More` | R: "More", aria-expanded (104-119) | R: sheet shows / hides (nav.ts:73-79) | X | X | X | R | X | 2 | — |
| S3 | A link in the More sheet | doc click → `Requested` | R | R: moves; the sheet closes on the move (app.ts:85-89) | R: placeholder | X | R | R | X | 3 | S1 |
| S4 | "Which list" chain pick (More sheet) | nav.ts:62 `Pinned` | R: radio, the current one checked (9-27) | R: radio moves; every page mounts afresh (main.ts:397-405) | R: placeholders | X | X | R: the chain's pages | X | 2 | — |
| S5 | Theme System / Light / Dark | nav.ts:38 `setTheme` | R: radio (30-40) | R: repaints at once (theme.ts:33-37) | X | X | X | R; kept on the device | X | 1 | — |
| S6 | Crumb Back button | tiles.ts:111 `backButton` | R: "‹ {word}" (view/page.ts:15-20) | R: address.back | X | X | X | R | X | 1 | G1 / T1 (the page's own Back) |
| S7 | Crumb before / after links | doc click → `Requested` | R (tiles.ts:112-115) | R | R | X | R | R | X | 2 | — |
| S8 | A link inside a tile | tile click → `Requested(Tile)` (tiles.ts:328-340) | R | R: in this tile's workspace | R: placeholder | X | R | R | X | 3 | — |
| S9 | Browser / phone Back or Forward | popstate → `Changed` (address.ts:66-80) | X | R: tiles move; a hidden page is drawn again where it stood (tiles.ts:297) | X | X | X | R | X | 1 | G1, S6 |
| S10 | Drag a divider | pointer → `Said::Resize` (tiles.ts:394-410) | R: separator handle (376) | R: class "dragged"; snaps stop by stop (401, 409) | X | X | X | R: aria-valuetext "The left page takes …" (desk.rs:792-811); not kept after a reload (desk.rs:25-27) | X | 2 | S11, S12 |
| S11 | Tap a divider's handle | pointerup → `Resize` (411-417) | R | R: next stop, wraps from the last to the first (416) | X | X | X | R | X | 1 | S12 arrows stop at the ends (431); a tap wraps |
| S12 | Arrow / Home / End on a focused divider | keydown → `Resize` (420-432) | R: focusable separator | R: clamped step | X | X | X | R | X | 1 | S11 |
| S13 | Secretary door "Secretary" (header) | main.ts:151 `show` | R: shown only when the rule offers a door (main.ts:180; dock.rs:195-228) | R: drawn beside the page, or pushed behind it; focus moves to the panel (140-151) | X | X | X | R; press kept per page, per tab | X | 2 | the bar's Secretary destination on a phone (dock.rs:196) |
| S14 | Hide the secretary (its page asks Release) | tiles release → main.ts:155 `hide` | R | R: panel goes; focus returns to the door (155-167) | X | X | X | R | X | 1 | S13 |
| S15 | `g` then a letter (go to a place) | keyboard `Arm` then `Go` | X | N: nothing drawn while armed; expires silently after 1.5 s (keyboard.ts:149-161) | X | X | X | R: page moves via `address.navigate` Push | X | 1 | S1 (different push rule), P6 |
| S16 | Page keys (j/k, o, Escape, u, Ctrl-Z, `/`, `n`, …) | keyboard.ts:63-84 → page Msgs | X | (states belong to the page; other files) | X | X | X | X | X | 0 | Enter on a focused button is the button's (146) |
| S17 | Toast "Undo" | toast.ts:73-79 → `Offer` answered | R: "{said}" + Undo for 8 s (toast.ts:37; undo.ts:3) | R: toast hides at once (76) | R: the page's own undo act (G4) | R: the reopened card shows no mark of its own; the shell's outbox says it once after 5 s (outbox.rs) | R: error toast in the tab's words | R: card reopens | X | 3 | keyboard Undo (`u`/Ctrl-Z, page-owned) gives no toast |
| S18 | Stale bar "Retry" | stale.ts:12 via act.ts:26 | R: "Stale since … " / "Offline: …" + Retry (onscreen/stale.rs:52-54) | R: button disabled (act.ts:29) | R: disabled | X | N: button live again, banner unchanged, nothing said (stale.ts:12 `failed: () => {}`) | R: banner hides | X | 2 | M8 / G2 page Retry (says "Could not load …" again) |
| S19 | Left-out line open / shut | leftout.ts, copied at each draw | R: "<said>." summary | R: opens; kept per tab | X | X | X | R | X | 2 | — |
| S20 | "Write over this copy from the box" (left-out row) | leftout.ts:22 → main.ts:173-177 | W: no confirm for a destructive reset (leftout.ts:21-22) | N: button not disabled, nothing drawn; a second press resets again | N: nothing until the next reading | N: worker rejection is `void`ed, nothing said (storesync.ts:173-174) | R: failures toasted (storesync.ts:174; sync.ts:206-207) | R: the row leaves the line | X | 2 | — |
| S21 | Update line "Reload" | newbuild.ts:79,125 | R: "Suzatary {v} is ready" + Reload + Dismiss (79) | N: nothing drawn while waiting for `inflight.settled` (125) | N: same | X | X | R: page reloads on the new build | X | 2 | main.ts:214 "Reload" after a failed page load (same act) |
| S22 | Update line "Dismiss" | newbuild.ts:78-79 | R: "Updated to Suzatary {v} ({rev})" or "ready" line | R: line hides (55-56) | X | X | X | R: hidden until a newer build | X | 1 | — |


## 5. The second count: simple behavior

The `seen` column of each table counts the states a person can see and must understand for that
action. The readings are above: a mean of 2.36 and a worst of 6 over every action; 4.17 and 6 over
the writes.

**One state, many words.** "Not at the box yet" is one fact. Today a person meets it in at least
seven forms, each in its own place:

| Where | Words |
|---|---|
| A todo row on the list | "done · sending", "cancelled · sending", "sending" (`todos.rs:2031-2037`), which also stays while the hand-over fails |
| The shell, after 5 s, chain acts only | "A change is still on its way. It goes through once the connection is back." (`outbox.rs`) |
| A question in a conversation | "Sending…", then, after three failed stream reconnects, "Not sent: the box cannot be reached. It goes when it can." (`conversation.rs:1463-1465`) |
| A box ask (Forget, Wrong, Cancel a watch, Build) | "Forgetting…", "Retracting…", "Cancelling…", "Building…", forever |
| An Inbox card (#367, open) | "Tapped … · not at the box yet", "Keeping your answer on this device" |
| A device not yet trusted | "waits for this device to be trusted" (row), "N of this browser's acts wait for this device to be trusted…" (todo page) |
| A hand-over that throws | "This tab's … writes were not handed over (…); the next sync tries again." |

And a refusal has five forms: "refused: open it" (list row), the browser-wide "The box refused N of
this browser's objects…" block (every todo page), "Not taken by the box: …" (a card, unreachable on
master), "The box refused what you wrote: …" (a conversation line), and toasts in the tab's or the
network's own words.

**More than one way to do one thing, or one thing that behaves two ways:**

1. **Done.** The list's capsule greys and the row says "done · sending"; the todo page's button
   disables, says "Did it" for a recurring todo and draws no unsent mark; the key `c` draws nothing
   until kept; the message page's card dims with no mark; the Typst list's "Done" has no busy state,
   can be pressed twice, and says "Done" where it does "Did it".
2. **Cancel.** A button on the todo page; on the list only the key `x`, so a phone cannot cancel from
   the list.
3. **Undo.** The toast's Undo and the key `u` do the same act; neither says what it undid
   (`todoparts.rs:401`), and the key never shows a toast.
4. **Forget.** On a conversation's "Remembered" receipt the toast is prefixed "Could not forget fact
   N" and the receipt is never read again; on the memory page the toast has no prefix and the page
   reads again.
5. **Dismiss a card.** A proposal's "Dismiss" and a coding session's "Dismiss" have the same label and
   two verbs (dismiss and drop); both toast "Tapped", and their own words ("dismissed", "Dropped")
   are thrown away (`card.rs:461-465`). "No" and "Keep" close the same question on different cards.
6. **Enter in a one-line field.** It answers in the secret field and in the mail search; it does
   nothing in a card's reason or note field and in the pairing code field (`form.rs:38`). A phone's Go
   key after a reason does nothing.
7. **Rename.** A conversation renames in an inline field that only Escape leaves (a phone has no
   Escape); a topic renames in a sheet with Cancel.
8. **Send a question.** From a conversation it draws "Sending…", "Not sent…" and refusal rows; from
   the secretary stream page it draws none of them and never retries.
9. **Refusal of a form.** Save, Set level and Set moves put the tab's refusal under the form; Defer
   puts it in a toast (`todo.rs:950-963`); Add todo puts it under the field and in a screen-reader
   announcement only, so a lowered sheet hides it.
10. **Retry.** A page's Retry says "Could not load" again on failure; the stale bar's Retry says
    nothing on failure (`stale.ts:12`); the list's Retry does nothing when the fold reading itself
    failed (`todos.rs:1594-1609`).
11. **Reset the device's copy.** "Reset this replica from the box" (todo page) and "Write over this
    copy from the box" (left-out line) are one act with two names; neither asks first, and neither
    says when it fails.
12. **Go to a page.** The palette and the `g` keys push a history entry; a bar tab replaces when
    nothing new comes into view (`desk.rs:480-487`). Back after the same move does two things.
13. **Earlier.** "Earlier…" (conversation), "N of M rounds · Earlier" (stream) and "Show older · N"
    (chats) are one act in three forms, and two of them draw nothing until the rows come.
14. **A link.** A link in a mail replaces the app in its tab (`message.rs:319`); a link in Typst or a
    chat opens a new tab.
15. **Escape in a search field.** In a form field it restores the words; in the mail search it sets
    the words to themselves (`mail.rs:218`).
16. **The divider.** A tap wraps from the last stop to the first; the arrow keys stop at the ends
    (`tiles.ts:416` and `:431`).
17. **A note.** The act row's "Why, or what next" and the edit form's note are two values with one
    label on one page.

## 6. The suspect from #368: "Moves no situation"

**Confirmed.** A todo given a move over a situation stays under "Moves no situation" after the box
holds the move, whenever the box sends no price for it. The label says the todo moves nothing; the
todo does move a situation.

The path:

- The list places each todo under the situations it moves, and reads those moves only from the box's
  prices: `members` sets `moves` from `self.fold…needs(…).moves(&e.todo)` (`todos.rs:985-988`), and
  `Needs::moves` is built from `prices` alone (`needs.rs`, `Needs::of`).
- The box sends a todo in `GET …/prices` only when its store has one root and the plan prices it:
  `priced::prices` returns nothing when `Rows::own` finds no `Root::One`
  (`app/plan/src/priced.rs:76-83, 154-157`), and `priced` drops a todo whose price the plan does not
  give (`priced.rs:175-190`).
- A todo with no moves from the prices is placed under `Place::Unattached`, whose label is "Moves no
  situation" (`todos.rs:507`).

In the cast world of #368's journey 5 the list draws groups by name, which is the list with no one
root (`Place::Sections`). So the box sends no prices at all, and every todo, the one with a move
included, stands under "Moves no situation". The `/api/fold` value `absent` that #368 saw is the
todo's own fulfillment, which is a separate reading and is right.

A second, smaller cause: `Prices::again` asks for the prices again only once the box has sent some
(`held.rs`, `Prices::again`), so a fold that moves on this device alone does not ask for prices
again in a store that had none. A move of the box does ask again (`web/src/app/asked.ts:133-134`).

The fix: the moves of a todo are a fact of its record (`moves::moves_of(entry)` reads them from the
entry's effects), not of its price. The list should read them from the fold, and keep the price for
the order alone; a todo with moves and no price stands under each of its situations, after the priced
todos, a situation no group holds is a section of its own, and "Moves no situation" holds only todos with
no move. Row W12.

## 7. The general fix

**Is there one mechanism every action could pass through, so that a new action cannot be silent by
construction? Yes, for three of the four gaps, and a law for the fourth.**

**What it means (Elliott).** A press is answered when, within one step, the page draws something it
did not draw before (focus does not count) or it makes a visible effect. After that step, a write is
not the page's business. Its fate is a function of the replicas: kept on the device, at the box, or
refused. The person needs to see two of those: that the tap took (which the page already draws,
because it folds the replica that holds the write) and a refusal or a loss. "Kept and not at the box"
is one fact about the device, not about each control.

**The one update path (Czaplicki).** Every write already goes through one effect,
`AppEffect::Act { ask, act, secret }` (`runtime.rs`), and one host function, `acts.keep`
(`web/src/stores/acts.ts`), into one of the tab's replicas. The defect is that the answer to that
effect comes back to each page, and each page decides what to draw for it: the list keeps `busy`, the
todo page `running`, the card `sealing` and `following`, the Forget receipt nothing at all. A missing
answer is a missing case in one page's `update`. Move the answer to the one path, and there is no
case to miss.

**The types (King, Le).** Split the effect by what the page needs back:

```rust
// app/pages/src/runtime.rs, in place of AppEffect::Act
pub enum AppEffect<A> {
    /// A write the tab keeps in its replica. The page is not answered: what it did is read from the
    /// replicas, and the shell says a refusal or a loss.
    Write { act: Act, secret: Secret },
    /// A write whose answer the page reads (the new todo's id, a new conversation's id).
    Made { ask: A, made: Made },
    // ...
}
```

A page cannot forget to answer `Write`, because there is nothing to answer: the case is not
representable. `Made` keeps an ask for the two writes that return a value (`Add`, a sealed line).

**The pieces, and where each lives.**

| # | Piece | Where | What it removes |
|---|---|---|---|
| G1 | **The pressed control is busy until its effect is answered.** When a press makes an effect that carries an ask, the host marks the control that was pressed (`aria-busy`, not pressable; a spinner only after 300 ms) until the ask is answered. A key press marks the cursor's row. | Prosopon (the painter and host), since it names no Suzatary concept | The per-page in-flight sets: `busy`/`running` (`todos.rs:1414`, `todo.rs:530`), `sealing` (`card.rs`), `adding`, `building`, `Pending::or(sending)`, the composer's dropped second press. Turns the tap and way N cells to R. |
| G2 | **One outbox over every store.** The shell's `Outbox` (`outbox.rs`) reads today the open chain's unsent acts. It should read every replica's unsent and refused objects (chain, inbox taps, lines, asks, topics, uploads), and draw one standing mark in the shell ("3 not sent yet"), not a toast. Tapping the mark lists each held item with Open. #355 starts this for lines. | The unsent and refused sets of a replica are generic over the schema: the Prodrome's replica sync (`web/src/prodrome/replicasync.ts` is this repository's copy). The words and the mark: this repository's shell. | Every per-place held word in section 5's table: the list's "· sending" chips, the todo page's trust count, "Sending…" and "Not sent…" on turns, the forever spinners of box asks, #367's card line, the storeset hand-over toast. |
| G3 | **A refused object is not believed.** The replica keeps a refused object, named, as `phonereplica` says; but the reading the page folds does not apply it. The row, the card or the fact comes back where it was, and the outbox names the refusal with the box's words and Open. | The Prodrome's reading of a replica (generic over the schema) | The W refused cells where the page still draws a refused act as made (todo head, message card), the browser-wide "The box refused N…" block, "refused: open it". |
| G4 | **The law "every press answers".** For each page's rehearsal worlds, find every handler in the drawn tree, step it, and assert that the draw changed (focus aside) or that the step made a visible effect. | Prosopon's law kit, run by each page's tests here | Finds the silent presses no mechanism covers: Dismiss with no reason, Escape in the mail search, the Retry buttons that draw nothing, Earlier, the `g` prefix, Reload. |

G1 to G3 make a new write unable to be silent by construction: it goes through `Write`, the host
marks its control, the outbox holds it, and the reading drops it if refused. G4 is a law, not a type:
"the draw changed" is a property of `view ∘ step`, which no Rust type can state cheaply, and a law over
every handler of every rehearsal world is the cheap mechanism. It is a law over one value (one model,
one press), so it runs at its default count.

**What it deletes, and what it costs.** These are estimates from the files read, to be measured in
each pull request.

| | Lines added | Lines removed | Pull requests |
|---|---|---|---|
| G1 busy mark (Prosopon, then the pages) | about 120 | about 250 | 2 (Prosopon; the bump and the deletions here) |
| G2 one outbox and one mark | about 200 | about 350 | 2 (the store-generic unsent set; the mark and the deletions) |
| G3 refused not believed | about 100 | about 150 | 2 (the Prodrome reading; the bump and the deletions here) |
| G4 the law | about 150 | 0 | 2 (Prosopon's law kit; the pages' tests and the fixes it finds) |
| `Write`/`Made` split | about 60 | about 200 | 1 |
| **Total** | **about 630** | **about 950** | **9** |

**Behavior, before and after.** A write shows the person, after the change: the control, the result
(the row done, the card gone, the fact gone), and, rarely, the item back with the refusal's words.
That is three states, against 4.17 on average and 6 at worst today, and one mark in one place for
every held write, against at least seven phrasings today. The code is simpler too: one answer path in
place of a per-page set and a per-page word for each write.

**What does not pass through it.** Reads (Retry, Earlier, Load more, search) are answered by
Prosopon's `behind` reading, which already draws "asking the box again…" once an ask is long; they
need G1's busy mark at the press and G4's law, not the outbox. Box asks whose result must be waited
for (Build, Pair, Trust, Fix) keep a way state, with words and a time bound.

## 8. The work, as rows

Each row is a pull request or a short series; the reviewer files them. "Cells" counts the cells of
the tables above that the row turns to R, or the states it removes. The figures are from the tables,
before any other row lands.

| Row | Work | Actions it covers | Cells it turns to R, or states removed | Size |
|---|---|---|---|---|
| W1 | Inbox card answers leave at once; `TapDrawn::Held` is answered; a door refusal brings the card back with its words; delete "Tapped", "not at the box yet" and "Keeping your answer on this device"; the toast says each act's own word, or none. A typed secret with no signal says "This needs the box…" | Card C2, C5, C6, C7, C10, C15, C21; Settings S11 | 8 held W, 8 refused W, C7 tap W: 17 cells; 3 states removed from each of 8 actions | 1 PR, after #367 |
| W2 | One outbox over every store, drawn as one standing mark with a count and a list; delete each place's held words (G2) | Every write: 53 | 30 held N or W (13 N, 17 W); the seven held phrasings become one | 2 PRs |
| W3 | A refused object is not believed: the item comes back in place, named by the outbox (G3) | Every write: 53 | 22 refused W and 6 refused N among writes | 2 PRs (Prodrome first) |
| W4 | The pressed control is busy until its effect is answered, and keys mark the cursor's row (G1) | Every write and every read with an ask: about 70 | 22 tap N and 26 way N among writes; about 15 more among reads | 2 PRs (Prosopon first) |
| W5 | The law "every press answers" over every page's rehearsal worlds (G4), and the fixes it finds: "Say why first" for an empty reason; Escape in the mail search restores the query; Retry draws at the press and works when the fold failed; Earlier draws at the press; the `g` prefix shows that it waits; Reload shows that it waits | C14, C20, M3, todos 30, S1, D2, todo 40, A11, C10, S15, S21, P4 | About 20 N | 2 PRs (Prosopon's law kit; the fixes here) |
| W6 | One act row for a todo everywhere: the list's panel offers Cancel; the Typst list and the message card use the same verbs, labels ("Did it" for a recurring todo) and busy state; Undo and Redo say what they undid | todos 5-7, 31, 35-38; todo 1-5; G4 message card; Typst list T2, T3 | About 12 N or W; twins 1, 2 and 3 removed | 1 PR |
| W7 | A box ask that is done reads as done: `Standing::Done` hides the control at once, and the conversation reads again what `Heard::hear` names | M6, A17, D3, D4 | 4 done W | 1 PR |
| W8 | The todo page draws its own todo's state from the fold, not a browser-wide block; the parts it reads from the box's page (Why this number, What doing it moves, History) are dated while the fold is ahead of them; a kept edit no longer reads "Typst could not draw it" | todo 1-5, 20, 21, 24, 28, 34, 35 | Held W of todo 20, 28, 34 turn to R; the box-refused W cells of todo 1-5, 20, 21, 24, 28, 34, 35 stay for W3, which holds a refused act out of the fold | 1 PR, landed except one part: Retry on the Todos list when its fold failed (todos 30), which needs `todos.rs`; row W5 owns it and its `KNOWN` entry in `presses.rs` stays until W5 lands |
| W9 | One place for a form's refusal, under its field and cleared on the next edit (Add, Defer, Save, Level, Moves, Rename); Enter submits a one-line field that has one action (reason, note, code); the conversation's rename gets Cancel | todos 21, 24, 29; todo 24; C4, C11, C13, S5; A3, A4 | About 8 W or N; twins 6, 7 and 9 removed | 1 PR |
| W10 | A reset of the device's copy, and a new key on a trusted device, ask first and say when they fail; one name for the two resets | todo 41, S20, S10 | 6 N, 1 W; twin 11 removed | 1 PR |
| W11 | The conversation: Stop, Regenerate and Erase are busy at the press; an erase held on the device is not drawn as erased; a refused erase is named; the stream page's Send draws as the conversation's does | A7, A14, A15, B2, B3 | About 12 N or W; twin 8 removed | 1 PR, after #355 |
| W12 | The list reads a todo's moves from its record, not from its price; "Moves no situation" holds only the todos with no move | The Todos list's tree | The suspect of section 6 | 1 PR |
| W13 | Small, one each: Load more keeps its rows (M7); a mail's links open a new tab (G6); the palette and shortcuts have an opener a phone can reach (P1, P2); the divider's tap and keys agree (S11, S12); the palette and the bar push alike (twin 12); a copy failure is said in the app's words (B1, B3); Add a subtodo keeps the typed draft and `×` is drafted (todos 10, 28); two quick checklist ticks do not undo each other (todo 35); a full secret field is not "Paste the value first." (C10) | As named | About 14 W or N | 3 PRs |

Rows W2, W3 and W4 are the general fix; W1 is its first instance; W5 is its law. Once those land,
the readings would be measured again from this document's tables.

## Suspects found on the way, outside the counts

These came up while reading the actions. They are not cells of the tables, and each needs its own
check before a row is filed.

1. **An act names a chain that the host does not read.** `AppEffect::Act` carries `chain` for
   `Lifecycle`, `Add`, `Update`, `Membership`, `Level` and `Moves`, but `writeAct`, `appendAct` and
   `reviseAct` write to `app.now().chain` (`web/src/stores/sync.ts:154,163,172`). A page of a chain
   other than the app's current one would write to the wrong chain; if no page can be of another
   chain, the field is one that nothing inspects.
2. **After a reload with no signal, the Inbox can lose its cards' buttons.** The cards come only from
   the box's `drawn` route (`web/src/pages/local.ts:124`). If that read fails with no earlier value,
   each row is drawn as plain problem text with no controls (`waiting.rs:421`), though the tab could
   keep a tap. The design of row W1 needs the cards drawn from the tab's replica when the box is out
   of reach.
3. **"refused: open it" on a list row leads nowhere on a phone.** On a phone the row's tap opens the
   in-place panel (`todos.rs:1263`), which shows no refusal; only its Open link leads to the todo
   page, which shows a browser-wide block. Row W3 removes both.
4. **A reading page ignores a fold press once 64 folds are set.** `reading.rs:201-203` drops the
   `Full` error of `Folds::set` with `.ok()`.

## What the person sees in a turn: thinking after a return, and stopped

Finding 12 of `AUDIT-WRITES-2026-12-14.md`. Two lines of a conversation turn, designed as the person reads them.

**Thinking.** The count is the time since the question was sent, read from the question's stored
instant (`Part::Elapsed { since }`). It is not the time since the page first drew the line.

- Before: nothing is asked; no line.
- Just tapped: the question stands in the transcript and the line reads "Thinking · 0 s".
- On its way: the count rises by a second each second; "Searching mail · 2 checked · 7 s" keeps the same count.
- Back after a visit to the Inbox: the line carries on from where the question started ("Thinking · 3 s"), never from 0.
- Box out of reach: the question is kept on the device, and the page shows no count, since no box is answering.
- Refused: unchanged; the toast names the refusal.
- Done: the line goes and the answer stands.

**Stopped.** The turn reads from the entry's actor, `by` in the stored `Stopped` line.

- Stopped by the person reading: the heading "You" over "You stopped the answer".
- Stopped by another person who writes to the box: that person's name over "<Name> stopped the answer".
- Undo: Regenerate or Edit question asks again; nothing else is needed.

The stored line holds the actor already, and its words are the box's own derivation, so no data migrates.
The words of every act begin with the actor's capitalised name; the page replaces that name with "You" for the reader's own act.

Simpler for the person: one heading rule for every act ("You", or the actor's name), where "You did" sat over another's name.
Simpler in code: the per-node start state in `parts.ts` is deleted.

## How the figures were counted

Each table row's seven state cells start with its code. The readings count every row of the five
tables below (235 rows), the codes as written, with one correction made in the tables themselves:
where a chain act's page draws no held mark, the held cell is R, because the shell's outbox says it
(section 3). The share is R over R + N + W; X is left out. `seen` is each row's count of the states a
person can see. A row that groups like controls (all links of a page, all card acts in Settings)
counts once.

