# The page that stays still

Task `stillpage`. This document is a design and changes no code. Its pictures are in
[`stillpage/`](stillpage/), drawn at phone width (390 px) with invented fixtures. Its last section
is the work as three stages.

## What goes wrong

A person presses Done on a todo and scrolls on. Seconds later the box answers, and the text they are
reading moves. Three things on master cause this:

1. **The row moves late, not at the tap.** `docs/action-states.md` §4.1 rows 5 to 7: after Done, the
   row stays with the chip "done · sending" and its card forced open (`todos.rs`, the `owed` set),
   until a drawn reading holds the act. Then the row leaves. The tap took one move. The answer takes
   a second move, at a time the person did not choose. `writepath.md` already moves an Inbox card at
   the tap. Todos do not.
2. **Nothing owns what is on the screen.** Prosopon's painter patches keyed nodes (insert, move,
   replace, remove; `web/src/prosopon/painter.ts`), and `scroll.ts` keeps a place only for a page
   that asked for one (`Scroll::Top`, `Keep`). For everything else it leaves the work to the
   browser's scroll anchoring. Chromium (Chrome on Android, and the Android WebView, which is the
   portal) anchors. Safari does not anchor in any stable release ([caniuse][caniuse],
   [WebKit 171099][webkit]). Chromium does not anchor when the anchor node itself is replaced or
   removed, and a change to a visible row is outside anchoring by definition.
3. **No rule covers movement in general.** Each page decides alone. The list re-sorts as the clock
   moves the percentages, the Inbox's settled pile appears under the cards, and a refused act is named
   in the shell's left-out line, away from where the person acted.

The measurement below says what our drawing does today in Chromium at phone width.

### Measured on master

A scratch scene (not committed) in the e2e harness, at 390 × 844 in headless Chromium, over the
`write` fixture: open `high` in place, hold `POST /objects`, press Done, wait 1.5 s, scroll, record
the viewport top of each visible row, release the post, wait for the row to leave, and record again.

| Case | The tapped row | When the answer lands |
|---|---|---|
| The row on screen (844 px high, `high`, no scroll) | Still there 1.5 s after the tap, 2 px taller (the chip "done · sending" was added). | The row leaves, and the two rows below it move up by **109 and 108 px**. The page shrinks from 955 to 847 px. |
| The row above the window (420 px high, `pack-bags`, scrolled 300 px down) | The same. | The row leaves. `scrollTop` falls from 469 to 361, and the visible rows keep their tops **within 1 px** (31 to 30, 258 to 258). |

So Chromium's scroll anchoring already keeps the reading place when the change is above the window.
The defect is the first row: a change *on* the screen that the box makes late. Anchoring cannot help
with that, and a rule must. Safari does not anchor, so there the second row moves too. The Android
WebView is Chromium, updated with it, and anchors as Chrome does. Its anchoring was not measured
separately here: the portal draws the same page in it (`androidportal`).

## The design note: how the roster would tackle it

**Conal Elliott: what it means first.** A page shows a *still view*: a function of what the person
did and of the readings the page has *taken*. There are two kinds of change, and they mean different
things.

- A **step of the person's own** (a press, a key, a scroll) changes the view at once, in the frame of
  the press. The person caused it, so it is not a surprise.
- A **reading** (the box's answer, another writer, the clock) is taken at once only when it leaves
  the *window* unchanged. The window is the list of keyed nodes that intersect the viewport, in
  order, each with its view subtree. A reading that changes the window is *waiting*. A count says
  how many rows it changes, and the person takes it with one press, or by opening the page.

"No visible line moved" then has a precise meaning: between two frames that no input of the person's
separates, each node in the window keeps its viewport top, to the pixel.

**Alexis King: parse, do not validate.** A tapped item is not a row with a flag. It is in exactly one
of two places: the open list, or the pile. Where it stands in the pile is a closed sum, `Way`
(below). The page never asks "is it pending?": it reads the `Way`. A press reaches a page only after
the host has decided that the press was aimed: a press on a control that just moved is never a `Msg`,
so no page can mishandle it.

**Justin Le: pieces that compose.** One `Pile` part draws the settled items of any page from a list
of `(key, words, Way)`. The Inbox's "Settled today" and the Todos' pile are two uses of it. One
`Still` gate is generic over a page's readings. It knows only the view tree and the window, so every
page gets it without code of its own.

**Edward Kmett: one combinator with laws.** `still(shown, newest, window) -> Taken | Waiting(n)`.
Laws (property tests, AGENTS.md §8: an order of events, and what the person reads):

1. **Stillness.** If the result is `Waiting`, nothing is patched. If it is `Taken`, the window of the
   new view equals the window of the old view, node for node.
2. **Idempotence.** Taking the same reading twice patches nothing the second time.
3. **Catch-up.** After `Apply` (the person's press, or opening the page), `shown == newest` and the
   count is 0.
4. **Order.** Readings that wait are kept as a queue and folded in order: the gate holds every one.
   A reading is not always a whole state (an effect's answer is a change to the model), so none may be
   dropped. The window is judged on the model after the whole queue is folded.

**Evan Czaplicki: the Elm architecture.** A page stays `update` and `view` over its model. The gate
sits between the sources and `update`: a reading message is held in the runtime, not in the page,
and the page never sees a reading it has not taken. The `Pile` is a view function of the page's
model plus the device's journal reading. The pile has no memory of its own.

**The Rust maintainers.** `Way` and `Pile` live in `app/pages` (Rust, with generated wire types).
`Still` and the moved-control guard live in Prosopon, the framework. They name no Suzatary type, so
they go upstream (`upstreamplacement`). The hold is one field of the journal row, which is
schema-free and is meant to move to the Prodrome (`writepath.md`).

**What they would delete.** Every per-page device of motion: the chips that say a row is on its way,
the card forced open while owed, the left-out line's word for a refused item, and the late removal of the row.
See "What this deletes" below.

**Order of the work.** First the pile and the tap's one move on Todos (the defect the person names),
then the Inbox with the hold, then the gate and the guard for every page. Stage 4 is upstream work in
Prosopon plus a revision bump here.

## The rules, each with one owner

| # | Rule | Owner (one place) | Replaces |
|---|---|---|---|
| 1 | The tap moves the page once, at once: within 100 ms the item leaves the open list, before any network. | The page's `update`, through one function `pile::take(key, way)` in `app/pages/src/pile.rs` (new). The journal keep stays after the move and does not gate it. | `todos.rs` `owed` and the forced-open card. (The Inbox card already leaves at the tap: `Cards::sealing` went with W2.) |
| 2 | The item goes to one pile on the same page. Its changes of state happen only there. The closed header shows the count, at a fixed height. | `app/pages/src/pile.rs`: `Pile::drawn(items)`. | `inbox.rs` `settled_section` (becomes a use of `Pile`); the chips of `todos.rs` `said` (`Unsent` to chip). |
| 3 | The box never moves what is on the screen. Off the screen, the reading place is kept. On the screen, the change waits behind one quiet "Updates" control. Opening the page applies it. | Prosopon: `still` in the runtime (Rust) and the window from `scroll.ts`. The browser's anchoring keeps the place off the screen, and the gate makes sure its anchor is never a node the reading changes. The control is a standing line of the foot notice (`toast.ts`). | One kept in `todos.rs`: `mine`, no second tree ask while the person's own is out; `regrow` is the cache of the worker's answer, not a wait for a reading (see Stage 4). |
| 4 | A refusal brings the item back by itself, with its reason, and moves nothing on screen. | The same `Way` reading (`Back`), placed by the gate of rule 3. | The left-out line's word for a refused todo act or card answer (`written.ts` `told`) and the "refused: open it" chip. |
| 5 | A press on a control that moved in the last 500 ms does nothing. | Prosopon's host, where a press becomes a `Report` (`host.ts`, `pointer.ts`). | Nothing: today no page guards. |
| 6 | Undo is close to the tap and in the pile. An Inbox answer is held on the device for a few seconds first. | Undo: the foot notice (`toast.ts`, already fixed over the window) and the pile row. The hold: `after` on the journal row (`web/src/prodrome/journal.ts`). | The "done again" toast with no undo. |
| 7 | Harmful and harmless buttons are not neighbours without space. Touch targets are at least 48 px on a phone. | `--tap` in `web/static/style.css` (one token) and the act row's layout (`todoparts::acts`, `card.rs` act row). | Separate spacing per page. |

## What the person sees

The simple behavior is one rule: **a tap takes**. The item leaves the list at once and is in the
pile. Only a refusal or a loss speaks. The pile is where a person looks if they want to know more.
They do not have to look.

**The pile row keeps its place when the box answers.** The row of an item on its way holds a ring and
the words "on its way"; the box's clock time replaces both. Two rules in `web/static/style.css` keep
the line still: the head centres its content in a fixed minimum height, so a ring taller than the words
no longer moves their baseline, and the time has the width of "on its way", so the answer narrows
nothing beside it.

Stage 2 built the Todos half. Stage 3 built the Inbox half, with the hold, as the Inbox table below
says. Stage 4 built the updates control, as the table below says.

### Todos: Done (also Cancel, Reopen and Did it), as built in stage 2

| State | What the person sees | Picture |
|---|---|---|
| before | The list. The opened row shows Done and Cancel at the two ends of one row, then Open, Ask and "Add a subtodo". At the end of the list: "Settled today: 2 todos", closed. | [todos-1-before](stillpage/todos-1-before.svg) |
| just tapped (100 ms) | The row is gone, and the list closes up in the same frame; a group that has no open todo left goes with it. The pile's header reads "Settled today: 3 todos", at the same height. The foot notice reads "Done: Return the library books · Undo" for 8 s. A fast second press on a control below the row that left, within 500 ms, never reaches the page (`web/src/view/stay.ts`). | [todos-2-tapped](stillpage/todos-2-tapped.svg) |
| on its way | Nothing else moves. In the pile, when the person opens it, the item has a ring, "on its way" and Undo. | [todos-3-onway](stillpage/todos-3-onway.svg) |
| kept on the device, box out of reach | The same, including a todo kept until this device is trusted. After 5 s the shell's mark reads "1 not sent yet" (`outbox.rs`, as today). | (as 3) |
| done | The ring becomes the time, and the item offers Reopen. Nothing else changes. A recurring todo that was done again stays in the pile for the rest of the page's life, with no Undo (the box refuses to undo a tending). | [todos-4-done](stillpage/todos-4-done.svg) |
| refused | The item leaves the pile and is back in the list where the last tree puts it, with the line "Not taken by the box: this device may not complete todos here." under its title. The refusal is no longer said in a notice; the shell's left-out panel still names it with its way out. The row returns when the reading comes, at the position its price gives, and if its place is in the window, the runtime holds it behind "Updates" until Show. | [todos-5-refused](stillpage/todos-5-refused.svg) |
| undone (Undo in the notice or in the pile) | The item is back in the list, and the pile's count falls. The notice reads "Undid: Return the library books". | [todos-6-undone](stillpage/todos-6-undone.svg) |

<img src="stillpage/todos-1-before.svg" width="190" alt="todos-1-before">
<img src="stillpage/todos-2-tapped.svg" width="190" alt="todos-2-tapped">
<img src="stillpage/todos-3-onway.svg" width="190" alt="todos-3-onway">
<img src="stillpage/todos-4-done.svg" width="190" alt="todos-4-done">
<img src="stillpage/todos-5-refused.svg" width="190" alt="todos-5-refused">
<img src="stillpage/todos-6-undone.svg" width="190" alt="todos-6-undone">

**Did it** on a recurring todo also goes to the pile ("Did it", then the tick). The todo stays out of
the open list for the rest of the day: the list is the open todos minus today's pile. It comes back
when the page is next opened on a later day. The box refuses to undo a tending (`Verb::undoable`), so
until the chain acts join the journal (`writepath.md` W5), Did it offers no Undo. Then it is held on
the device for 5 s, like an Inbox answer, and offers one.

### The Inbox: an answer that sends to another person, as built in stage 3

The card asks "Send Ada the quote for the shelf?" with Confirm. The existing two-press confirm stays.

| State | What the person sees | Picture |
|---|---|---|
| before | The card with its buttons. Confirm and Dismiss are at opposite ends of the act row. | [inbox-1-before](stillpage/inbox-1-before.svg) |
| just tapped (100 ms) | The card is gone, and the cards below close up. "Settled today: 1 decision" reads "2 decisions". In the pile (drawn open in the picture), the item has a ring, "sends in a moment" and Undo, for the hold (10 s for a mail to someone, 5 s for the other answers). The foot notice reads "Sending: Send Ada the quote · Undo" (or "Answered: …"), and the pile row has the same Undo. | [inbox-2-held](stillpage/inbox-2-held.svg) |
| on its way | After the hold, the pile row reads "on its way", with the ring. The Undo is gone, because nothing can call the answer back now. | [inbox-3-onway](stillpage/inbox-3-onway.svg) |
| kept on the device, box out of reach | The same. After 5 s the shell's mark reads "1 not sent yet". | (as 3) |
| done | The tick, "completed", and the time, as "Settled today" shows today. | [inbox-4-done](stillpage/inbox-4-done.svg) |
| refused | The card is back in the open list with "Not taken by the box: <the door's words>" and its buttons, through the gate of rule 3. | [inbox-5-refused](stillpage/inbox-5-refused.svg) |
| undone (within the hold) | The card is back where it was, with its buttons, at once. Nothing reached the box. | [inbox-6-undone](stillpage/inbox-6-undone.svg) |

<img src="stillpage/inbox-1-before.svg" width="190" alt="inbox-1-before">
<img src="stillpage/inbox-2-held.svg" width="190" alt="inbox-2-held">
<img src="stillpage/inbox-3-onway.svg" width="190" alt="inbox-3-onway">
<img src="stillpage/inbox-4-done.svg" width="190" alt="inbox-4-done">
<img src="stillpage/inbox-5-refused.svg" width="190" alt="inbox-5-refused">
<img src="stillpage/inbox-6-undone.svg" width="190" alt="inbox-6-undone">

### The updates control (every page)

| State | What the person sees | Picture |
|---|---|---|
| a reading changes only what is off the screen | Nothing moves. The new rows are there when the person scrolls to them. | — |
| a reading would change what is on the screen | Nothing moves. The foot notice reads "Updates" with a "Show" button, is announced politely once, and stays while the change waits. Pages that wait at once add their rows. It is the same fixed box as every notice, so it moves nothing (`noticefixedoverwindow`), and it is near the thumb. An act's notice ("Done: … · Undo") takes the place while it lasts, and the updates line comes back after it. | [updates-1-waiting](stillpage/updates-1-waiting.svg) |
| the person presses Show | The page takes the newest reading. The first row in the window that still exists keeps its place. The line goes. | [updates-2-applied](stillpage/updates-2-applied.svg) |
| the person leaves and opens the page again | The page opens on the newest reading. No line. | — |

<img src="stillpage/updates-1-waiting.svg" width="190" alt="updates-1-waiting">
<img src="stillpage/updates-2-applied.svg" width="190" alt="updates-2-applied">

Built: `toast.ts` draws the line from the runtime's count (`updates(rows, show, within)`), and the person's own steps are never held, so only readings wait. The line carries no number: a count of rows or readings would not be what changes for the person, and every page says the same word. A reading that only changes rows above or below the
window never shows it. I first drew it as a pill in the header bar. The bar is 30 px high, so the
pill could not be a 48 px target, and it was moved to the foot.

### A mistaken tap

| Case | What happens |
|---|---|
| A fast double tap on Done | The first tap takes the item. The second tap, 40 to 300 ms later, lands on the next row's Done, which moved under the finger less than 500 ms before. The host drops it. The next item is not touched. |
| A tap aimed at a button that a reading moved | A reading never moves what is on the screen (rule 3), so this cannot happen. Rule 5 covers the person's own move. |
| Done on the wrong item | Undo in the notice for 8 s, then Reopen from the pile for the rest of the day. |
| A double tap on a card's Confirm | The first press opens the question, and its "yes" button appears where the finger is. It appeared less than 500 ms before the second tap, so the host drops that tap, and the question waits. |
| Confirm on the wrong card | Undo for 10 s, during which nothing has left the device. |
| Dismiss pressed for Confirm | The two are at opposite ends of the act row, at least 48 px tall, with a gap of at least 16 px between them. Dismiss still asks "Why not?" first. |

![The guard against a double tap: a timeline](stillpage/guard.svg)

## The hold, act by act

The journal (`writepath.md` W1, `web/src/stores/decisions.ts`) keeps a decision before any store is
read. The hold adds one field to the row: `after`, the instant before which `settle` does not spell
it. Undo inside the hold drops the row, as "Let it go" already does. Nothing reached a replica, so
nothing needs taking back.

| Act | Can it be undone after it lands? | Does it reach another person? | Hold |
|---|---|---|---|
| Inbox: confirm a mail to someone | No | Yes | **10 s** |
| Inbox: one-press answer, Always, Endorse a device, a secret, a coding task | No | No, but it acts outside the device | 5 s |
| Inbox: Dismiss with a reason, Drop a coding session | No | No | 5 s |
| Inbox: Fix (goes on to the fix's place) | It opens a place only | No | none: the person goes to the place at once |
| Todos: Done, Cancel, Reopen | Yes, with an inverse event | No | none: Undo appends the inverse |
| Todos: Did it | No (the box refuses) | No | 5 s, from stage 3 |
| Todos: Confirm (an agent's todo) | No (it trades actors) | No | none: it is offered only on the todo's own page, after reading |

**Why 5 s and 10 s.** Gmail's undo-send defaults to 5 s and offers up to 30 s ([Gmail help][gmail]).
Five seconds is long enough to see the notice and short enough that a person who walks away does not
leave much waiting. A message to another person is the act nobody can take back, so it gets twice
that. The pile row shows Undo exactly while it can work: as long as the hold. The foot notice lasts as long as the hold, so its Undo never outlives it (`AppEffect::Undoable` carries the length). The tab-bar badge is counted on the box (`refreshWaiting`), so it does not fall at the tap; the page's own sentence does. A hold ends when its instant comes, or when the page is hidden.

**A closed app.** The journal is IndexedDB, so the decision survives a closed tab, a killed portal and
a reload. The hold ends at its instant **or when the page is hidden** (`visibilitychange`), whichever
comes first. A person who has left can no longer see an Undo, so nothing would be gained by waiting,
and a mail would only reach its recipient later. If the device cannot hand it over before the
browser freezes the tab, the decision goes at the next load, as every kept decision does today.

## Why 500 ms, and 48 px

- **500 ms after a move, a press does nothing.** Chromium uses the same window for the same problem.
  It drops input to a cross-origin frame that moved recently, with a first threshold of 500 ms
  ([blink-dev intent][iframes], [the 2023 PSA][iframes2]). The Layout Instability API counts a shift
  within 500 ms of an input as caused by that input (`hadRecentInput`, [MDN][hadrecent],
  [web.dev CLS][cls]).
- **A double tap falls inside it.** Android's `ViewConfiguration` takes two taps as a double tap
  when they are 40 to 300 ms apart (`DOUBLE_TAP_MIN_TIME`, `DOUBLE_TAP_TIMEOUT`). A second tap
  therefore always lands within 500 ms of the move that the first tap caused.
- **500 ms does not stop a deliberate next tap.** A person who sees the list close up and then aims
  at the next row needs a visual reaction and a movement. That is above 500 ms for anything but a
  repeat at the same spot, which is exactly the case to stop.
- **The move happens at once, with no slide.** An animated close-up would extend the time in which
  the rows move under the finger. `--motion-fold` stays for folds, which the person asks for.
- **100 ms for the tap.** Nielsen's limit for a response that feels instant ([NN/g][nng]).
- **48 px.** Material's minimum touch target is 48 × 48 dp ([Material][material]). WCAG 2.5.5 asks
  for 44 CSS px. `--m-tap` is the token every control's height reads, so the rule is one value.

**How the guard knows what moved.** After each patch, the host records one line per scroll box: the
viewport top of the first node whose layout the patch changed, and the time. A press whose control
stands below that line, within 500 ms, is dropped before it becomes a `Msg`. This is one register per
box, not a set per control. It over-approximates: a control below the line that did not really move
is also guarded for half a second. That costs at most one press that has to be made again, and the
person sees why, because something above it just changed. Keys are never guarded: focus does not
move under a finger.

## Keeping the reading place

Rule 3 has two halves.

**Off the screen: the browser's anchoring, made safe by the gate.** The measurement shows Chromium
keeping the visible rows within 1 px when a row above the window leaves. Chromium anchors on a node
in the window, and it fails only when that node is replaced or removed. The gate takes a reading only
when it leaves every node of the window as it was, so the anchor always survives. No second anchor
is added: it would be a second owner of the same fact. The shared check (below) measures this on
every page, so a regression of the browser's anchoring shows as a red scene.

Safari has no anchoring, so there a change above the window still moves the reading place. The phone
this app is built for is the Android portal (`androidportal`). If a Safari client matters, the fix is an
explicit anchor in `scroll.ts` around the patches of a reading (record the first window node's top,
patch, scroll by the difference, `overflow-anchor: none` on page boxes). It needs no other change,
because the gate already keeps that node.

**On the screen: the gate.** The host reports the window, the keys of the visible nodes in order, as
a local reading of the page (as `Local::Scroll` is now). The runtime diffs the window of the new view
against the window of the old view. This is a pure function over two view trees and a list of keys,
so it is tested in Rust without a browser. The window is read again on each scroll, at the frame
rate `scroll.ts` already uses.

**Which changes are a reading.** Anything that reaches `update` as `Msg::Host(..)`: a source's
value, an effect's answer, a clock tick. A step from a press, a key or a field is the person's own
change and is never held. The person's own act does not wait for its answer. Rule 1 moves the item at
the tap, and the answer later changes only the pile, in place, at a fixed height. So the answer
passes the gate.

## What this deletes, by file

The count of states a person must understand per write falls from 6 (Todos Done, `action-states.md`
§4.1 row 5) and 6 (Inbox answers, C2 to C7) to **3**: the item in the list, the item in the pile, and,
rarely, the item back with words. "Undone" is the first state again.

| File | Deleted |
|---|---|
| `app/pages/src/todos.rs` | The `owed` set and its upkeep (`owed_todos`, `members`' `owed` argument, the `owed.retain` and `owed.extend` in `kept_read`); the card forced open while owed (in `shown_folds`); `said(Unsent, Entry)` and its five chips: "done · sending", "cancelled · sending", "sending", "waits for this device to be trusted", "refused: open it"; the classes `pending act-Sending`, `act-AwaitingTrust` and `act-Refused`. |
| `app/pages/src/todoparts.rs` | In `said`, the `Toast` of an act that offers no Undo ("done again"): every act says one notice, "<Verb>: <title>", with Undo while one works. The notice names the item, because the item has left the screen; #428's words for an undo ("undid completion") become "Undid: <title>" for the same reason. |
| `app/pages/src/inbox.rs` | `settled_section`, replaced by `Pile`. |
| `app/pages/src/card.rs` | The act row's own busy spinner for an answer (C2 to C6, C15, C21): the card leaves, so nothing is busy. Fix keeps the host's busy mark. |
| `web/src/stores/written.ts` | For a todo act and a card answer, the refusal said once in the left-out line (`told`, through `telling`): the item comes back with the words, where the person acted. The left-out line keeps the refusals of writes that have no item on a page (topic writes, lines). A refusal by the device's own keep ("This phone did not keep your answer. Tap again.") stays, because then nothing moved and the person must act. |
| `web/static/style.css` | `.queuedmark`, `.row.pending` and the `act-*` row classes. |
| Every page | One kept, see Stage 4: `todos.rs` `mine`. `regrow` is not a wait for a reading: it asks the worker for the tree and keeps the last tree drawn until the answer comes, which the model must do whatever the gate does. The gate holds the reading before `regrow` runs. |

What stays: the shell's outbox mark ("1 not sent yet", `outbox.rs`), because it is one fact about the
device and not about an item; the foot notice, which is already fixed over the window; and the
existing confirm for mail.

### Found in stage 4: a keyed node is a row

The gate's window is made of keyed nodes, each with its whole subtree, so a keyed node that wraps
changing content (a page's body) is a row that differs at every reading and nothing is ever taken.
`chrome.rs` therefore keys no slot: each slot is always drawn and hidden when empty, so one that
comes and goes moves nothing. A page that keys its container must key what a person can tell apart,
the rows, and nothing around them.

A reading that the person's own act causes, a refusal or an Undo's return, must show at once, and a
fresh page's first readings must apply at once. The framework at the pinned revision cannot tell
them from any other reading (see the pull request's "Framework needs"), so the scenes for them
fail until it can. They are kept failing on purpose; no scene presses Show for them.

## The shared e2e check

One file, `web/e2e/still.test.ts`, with one helper in `harness.ts`, `stillAround(page, act)`. It
records the viewport top of every element in the window that holds text (`.row`, `.card`,
`.settledbatch`, headings), runs `act`, waits two frames, and records again. Every element in both
records must have the same top to the pixel, and none may have left the window, except the elements
that the scene's own tap removed. A `PerformanceObserver` for `layout-shift` also runs, and every
entry without `hadRecentInput` fails the scene with its sources. The positions are measured in the
viewport. Each scene first scrolls to a place with at least one screen of content below it, so a
scroll clamp at the end of the page cannot pass as a move (`noticefixedoverwindow` records that
trap).

The scenes, at `PHONE` (390 × 844), over `WRITE_BASE` and `PROPOSED_BASE`:

| Scene | Tap | Scroll | Answer | Must hold |
|---|---|---|---|---|
| late answer, Todos | Done on a row in the window | 400 px down | `holdRequests(["/objects"])`, released 3 s later | No visible line moved when the answer lands. The row left within 100 ms of the press (the first frame after it). |
| refused answer, Todos | the same | the same | `refuseObjects(["/objects"], …)` | The item is back in the list with its words. If its place is in the window, "Updates" shows and nothing moved until it is pressed. |
| late answer, Inbox | Confirm on a card | 400 px down | held, then released after the hold | The same, and the post is made only after the hold. |
| refused answer, Inbox | the same | the same | `refuseObjects` | The same as Todos. |
| fast double tap, Todos | `Input.dispatchTouchEvent` twice at the same point, 120 ms apart | none | held, then (second run) refused | Exactly one act is kept (the journal and the replica hold one), and the next row is still open. |
| fast double tap, Inbox | the same, on Confirm's second press | none | held, then refused | One answer is kept, and the next card is unanswered. |
| the hold survives a reload | Confirm, then reload at 2 s | none | — | After the load the answer is handed over without a second tap, and the Undo is gone. |
| Undo within the hold | Confirm, then Undo at 2 s | none | — | No request to `/objects` names the card, and the card is back. |
| the updates control, once per page: the Todos list, a todo's page, the Inbox, a conversation, the mail list | none | to the middle | the scene changes what the page shows at the terminal (a todo update, a proposal, a remembered fact); the mail list has no such change and stays quiet | Nothing moved. The foot notice reads "Updates" and the window keeps its old words and top. Pressing Show applies the reading, the same top, the line gone. The mail list shows no line and moves nothing for three seconds. |

Each tap scene runs twice, once with the answer held and once with it refused, as the brief asks;
the two hold scenes need no answer from the box. The double tap uses touch events, not `click`, because the guard is measured on a pointer press.

## Two simplicities

**Behavior: simpler.** A person learns one rule, "a tap takes, and what I took is in the pile". Today
they meet up to six states per write, a chip in five wordings, a refusal named away from the item,
and a row that moves twice. After this design they meet three states, and the same tap gives the same result on every
page. Two things are new: the "Updates" line, which replaces surprise motion and appears only when
a change would move something on screen, and the hold on Inbox answers, which shows as one Undo
where today there is none.

**Code: simpler in shape, a little larger at first.** New: `pile.rs` (about 120 lines, used twice),
the gate (about 150 lines of Rust in Prosopon, with its laws), the guard (about 40 lines in the host),
and one field on the journal row. Deleted: the `owed` set, the forced-open card, the chips, the
`said` table for `Unsent`, the Inbox's own settled section, the "done again" toast, the left-out line's
word for a refused item, and each page's own wait for a reading. The largest gain is that no page decides about motion any more.

## Where each piece belongs

- `still` (the gate), the window report and the moved-control guard name no
  Suzatary type. They belong in Prosopon: `viewtree` (the window diff, beside `presses.rs`, which is
  already a law over drawn trees), the runtime crate `prosopon` (the gate), and `web/src/prosopon/`
  `scroll.ts` and `host.ts` (the window and the guard). Stage 4 is a Prosopon pull request and a
  revision bump here.
- The hold (`after` on a journal row) is schema-free and goes with `journal.ts` to the Prodrome's
  replica module (`writepath.md`, "Where each piece belongs").
- `Pile`, `Way`, the words and the hold lengths per act are Suzatary's.

## The types

```rust
/// Where an item a person settled on this device stands, as the pile draws it.
pub(crate) enum Way {
    /// The device holds the decision until `until`; Undo drops it.
    Held { until: Instant },
    /// Kept, spelled, signed or sent: the box has not taken it.
    Going,
    /// The box took it, at `at`.
    Done { at: Instant },
}

/// Where the item is drawn: in the pile with its way, or back in the open list with why.
pub(crate) enum Placed {
    Pile(Way),
    Back(Why),
}

pub(crate) enum Why {
    /// The box's door said no, in its words.
    Refused(String),
    /// The device could not make the object (`writepath.md`'s `Unmade`), with "Let it go".
    Unmade(String),
}
```

`Placed::of(standing)` is total over the journal's `Standing` (`Kept`, `Unmade`, `Sending`,
`AwaitingTrust` and `Refused`, plus `Taken`) and over the chain's `held::Standing`. It is the one
place where a store's standing becomes what a person sees. `Undone` has no constructor: an item that
was undone is simply in the list again.

```rust
/// What the runtime does with a page's newest reading.
pub enum Still {
    Taken,
    /// The reading changes `rows` keyed nodes of the window; it waits.
    Waiting { rows: u32 },
}
```

## The stages

Stage 1 is this note.

**Stage 2. Todos Done goes to the pile at the tap.** Moves: add `app/pages/src/pile.rs` (`Pile`,
`Way`, `Placed::of`), and draw it at the end of the Todos list. Done, Cancel, Reopen and Did it move
the item at the tap in `update`. The list is the open todos minus today's pile. Delete the `owed`
set, the forced-open card and the `Unsent` chips. The foot notice gets one wording,
"<Verb>: <title> · Undo". The act row's two kinds are spaced (`--tap`, a 16 px gap). Draw the Inbox's
"Settled today" through `Pile`, with no change in what it shows. Proof: a law in
`app/pages/tests/laws/todos.rs`, that after any act the item is in exactly one of list and pile, and
the scenes "late answer, Todos", "refused answer, Todos" and "fast double tap, Todos" in
`web/e2e/still.test.ts`. The double tap needs the guard, so this stage adds the guard's host half
for a page box, in `web/src/prosopon/host.ts` as a patch to the vendored file, upstreamed in stage 4.
Files: `app/pages/src/pile.rs` (new), `app/pages/src/todos.rs`, `app/pages/src/todoparts.rs`,
`app/pages/src/inbox.rs` (the settled section only), `app/pages/src/lib.rs`,
`app/pages/tests/laws/todos.rs`, `web/static/style.css`, `web/e2e/still.test.ts` (new),
`web/e2e/harness.ts`, `web/e2e/shots.test.ts` (the `todos-sending` and `todos-refused` shots become
pile shots). It builds on #428 (merged): its `todoparts::acts` draws the act row and its `press` is where the item moves to the pile.

**Stage 3. The Inbox, with the hold.** Moves: `after` on the journal row, read by `settle` (`Wait`
until `after`) and ended by `visibilitychange`. `decisions.answer` takes the hold from the act (the
table above, one function `hold(act) -> Duration` in `app/pages/src/card.rs`). Undo inside the hold
is "let go". The card's answer puts the item in the pile as `Held`. The notice shows Undo for the
hold. Did it joins the hold when the chain acts join the journal (`writepath.md` W5). Proof: the
journal law gains the hold (a held row is never spelled before `after`, and a dropped one never is),
run at 20,000 cases once; the scenes "late answer, Inbox", "refused answer, Inbox", "fast double tap,
Inbox", "the hold survives a reload" and "Undo within the hold". Files:
`web/src/prodrome/journal.ts`, `web/src/stores/decisions.ts`, `app/wasm/src/decision.rs` (the reading
gains `Held`), `app/pages/src/card.rs`, `app/pages/src/waiting.rs`, `app/pages/src/inbox.rs`,
`web/e2e/still.test.ts`. It runs after the session that holds the card and Inbox drawing now.

**Stage 4. The updates control on every page (built).** Moves, in Prosopon (PR 48, revision
`6a6176a`): the window diff in `viewtree`, the `Still` gate in the runtime (a queue of held readings,
folded in order, and `look`, `show`, `waiting` on each page), the window report in `scroll.ts`, the
guard in `host.ts`, and a standing kind of notice. Here: the revision bump in `app/Cargo.toml`,
`flake.nix`, `flake.lock` and `context.toml`; `Clone` on the pages' models, which the gate needs to
fold a copy; and the updates line's words in `toast.ts`, in the same fixed foot notice as every
notice, passed to the host as `updates`. The one deletion asked for, `todos.rs` `regrow`'s old-tree
hold, is not a wait for a reading: the model must draw some tree until the worker answers, so
`regrow`, `grown` and `wants` stay. One wait stays in `todos.rs`, `mine`: while the person's own tree ask is out, a reading that moves the question does not ask again, because the gate cannot tell that second ask from a reading and would hold its answer behind the line, which the person's own step must not wait for. The gate holds nothing before that ask is made, so the page keeps it. The gate holds the reading before `regrow` runs, and the
worker's answer after Show is the answer to an ask the page made, not a reading to hold again.
Proof: Prosopon's laws 1 to 4 above; here the scenes "the updates control: <page>", and the scenes of
`still.test.ts`. Files here: `app/Cargo.toml`, `flake.nix`, `flake.lock`, `web/src/view/toast.ts`,
`web/src/pages/program.ts`, `web/e2e/still.test.ts`.

[caniuse]: https://caniuse.com/css-overflow-anchor
[webkit]: https://bugs.webkit.org/show_bug.cgi?id=171099
[iframes]: https://groups.google.com/a/chromium.org/d/msg/blink-dev/MzXscv7fT0w/ygq7qc6sBQAJ
[iframes2]: https://groups.google.com/a/chromium.org/g/blink-dev/c/58JoaBbCao0
[hadrecent]: https://developer.mozilla.org/en-US/docs/Web/API/LayoutShift/hadRecentInput
[cls]: https://web.dev/articles/cls
[gmail]: https://support.google.com/mail/answer/2819488
[nng]: https://www.nngroup.com/articles/response-times-3-important-limits/
[material]: https://m3.material.io/foundations/designing/structure
