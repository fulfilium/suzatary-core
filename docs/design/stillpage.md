# A page moves only when its reader acts

Task `stillpage`. The box's changes wait while a person reads, behind the updates line, and a tap
moves its item once, at the tap.

## The rule

A page moves for one of two reasons.

- **The reader's own step**: a press, a key or a field. It is drawn at once and never held.
- **A reading**: everything that reaches a page's `update` as `Msg::Host(..)`, which is a source's
  value, an effect's answer or a clock tick. A reading that would change what is on the screen waits
  behind one line, "2 updates", with a "Show" button.

The person's own act does not wait for its answer. The item leaves the list at the tap, and the
answer changes only the item's line in the pile, at a fixed height.

## What is built

| Part | Where |
|---|---|
| At the tap, a todo goes to the pile "Settled today", and a refused act brings it back with its reason. | `app/pages/src/pile.rs` (`Way`, `Why`, `Placed`) |
| The device holds an Inbox answer for 5 s, and a mail to someone for longer, before it leaves. "Did it" is held for 5 s too. Undo drops it. | `hold` in `app/pages/src/card.rs`, `Verb::back` in `app/pages/src/todoparts.rs`, `Hold` in `web/src/prodrome/journal.ts` |
| A press on a control that moved in the last 500 ms does nothing. A double tap falls inside that time, and a deliberate next tap does not. | Prosopon's `web/src/prosopon/stay.ts` |
| The updates line stands: a reading that would move what is on the screen waits behind "N updates" with Show. | The gate and its laws in Prosopon (`still` in `viewtree`, held by the runtime), `holds_input!` in `app/pages/src/runtime.rs`, the line in `web/src/view/toast.ts` |

## The updates line

| State | What the person sees |
|---|---|
| A reading changes only what is off the screen. | Nothing moves. The new rows are there when the person scrolls to them. |
| A reading would change what is on the screen. | Nothing moves. The foot notice reads "2 updates" with "Show", and stays while the change waits. An act's notice takes its place while that notice lasts. |
| The person presses Show. | The page takes the newest reading. The first row in the window that still exists keeps its place. |
| The person leaves the page and opens it again. | The page opens on the newest reading, with no line. |
| The person acts (a tap, a send). | The answer to the act is drawn at once. Every other reading waits. |
| The person answers a card in the Inbox. | The card leaves at the tap, and what comes back is drawn at once. No update line follows, also not when the record of the tap retires. |
| The person sends their own line to the Secretary. | The line and what comes back for it are drawn at once. No update line follows. |
| A card the person said yes to ends later, as a sign-in does when the provider calls back. | Its end is drawn at once. |
| A tap makes a card, and the page reads it after the tapped card's answer. | It is drawn at once. |

| Waiting | Applied |
|---|---|
| <img src="stillpage/updates-1-waiting.svg" width="190" alt="A list with the notice: 2 updates, Show"> | <img src="stillpage/updates-2-applied.svg" width="190" alt="The same list after Show"> |

The line counts the rows that differ between the shown view and the newest one, and not the
readings: ten readings that change one row are "1 update". It stands in the foot notice because that
box is fixed over the window, so it moves nothing, and it is near the thumb.

Whose a reading is follows from the writes its state holds, and not from when it arrives. Each
reading's `At` names the writes of this tab that its state holds: the box says so for every GET, and
the tab's own stores say theirs. A reading that takes in or refuses a write the page still waits on
is drawn at once, and any other reading is news, so an outside write that lands after an act is
held. So that retiring the record of a tap is not news, a card that no longer asks reads the same
with that record and without it (`secretary::decided::join`). A card the person
said yes to is also an own act until its try ends, so the reading that ends it is drawn at once.
A card that such a tap or a Fix makes, a calendar's Allow or a sign-in's code, names the tapped card
among its sources, and the reading that draws one more card naming it is drawn at once too.

For the box's readings, an own act's result has come with this: a write is not done with for a page
while a reading of that page which can carry its result has not come since the box performed it. So
a GET's `At` leaves waiting each write the box had not answered when the GET was asked
(`web/src/pages/program.ts`). And where the inbox does not read, as while what a pull landed is
not all here, no standing write of this device is seen to be done with (`app/wasm/src/secretary.rs`).

A page without keyed rows (a todo's page, a conversation) has no window to keep. It takes a reading
at once and shows no line. The Inbox is held where a row stands in the window. A new card above the
window is taken at once, and the browser's scroll anchoring keeps the rows where they were.

## Keeping the place for changes off the screen

Chromium anchors the scroll to a visible node, and the anchor fails only when that node is replaced
or removed. The gate never lets a reading do that, so no second anchor is needed there. Safari has no
scroll anchoring. If a Safari client matters, `scroll.ts` needs an explicit anchor around the patches
of a reading: note the first window node's top, patch, scroll by the difference, and set
`overflow-anchor: none` on the page's boxes.

## What is open

1. The Todos list still keeps its old tree drawn until the worker answers (`Todos::regrow` in
   `app/pages/src/todos.rs`), a wait of its own beside the line.
2. A conversation has no `stillAround` scene (`web/e2e/harness.ts`); Todos and the Inbox have one.
