# A page moves only when its reader acts

Task `stillpage`. This design guides the work that is still open: the box's changes wait while a
person reads. A tap already moves its item once, at the tap.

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
| The device holds an Inbox answer for 5 s, and a mail to someone for longer, before it leaves. Undo drops it. | `hold` in `app/pages/src/card.rs`, `Hold` in `web/src/prodrome/journal.ts` |
| A press on a control that moved in the last 500 ms does nothing. A double tap falls inside that time, and a deliberate next tap does not. | Prosopon's `web/src/prosopon/stay.ts` |

## The updates line

| State | What the person sees |
|---|---|
| A reading changes only what is off the screen. | Nothing moves. The new rows are there when the person scrolls to them. |
| A reading would change what is on the screen. | Nothing moves. The foot notice reads "2 updates" with "Show", and stays while the change waits. An act's notice takes its place while that notice lasts. |
| The person presses Show. | The page takes the newest reading. The first row in the window that still exists keeps its place. |
| The person leaves the page and opens it again. | The page opens on the newest reading, with no line. |

| Waiting | Applied |
|---|---|
| <img src="stillpage/updates-1-waiting.svg" width="190" alt="A list with the notice: 2 updates, Show"> | <img src="stillpage/updates-2-applied.svg" width="190" alt="The same list after Show"> |

The line counts the rows that differ between the shown view and the newest one, and not the
readings: ten readings that change one row are "1 update". It stands in the foot notice because that
box is fixed over the window, so it moves nothing, and it is near the thumb.

## The gate

```rust
/// What the runtime does with a page's newest reading.
pub enum Still {
    Taken,
    /// The reading changes `rows` keyed nodes of the window; it waits.
    Waiting { rows: u32 },
}

fn still(shown: &View, newest: &View, window: &[Key]) -> Still
```

The window is the keys of the visible nodes, in order. The host reports it on each scroll. `still`
compares two view trees over those keys, so Rust tests it without a browser.

Its laws, over sequences of readings, presses and scrolls:

1. **Stillness.** A reading that is `Taken` leaves every node of the window as it was.
2. **Idempotence.** The same reading twice gives what it gives once.
3. **Catch-up.** After Show, or a fresh open, the page is the view of the newest reading.
4. **Order.** Readings that wait and are then shown give the view that the last of them gives alone.

## Keeping the place for changes off the screen

Chromium anchors the scroll to a visible node, and the anchor fails only when that node is replaced
or removed. The gate never lets a reading do that, so no second anchor is needed there. Safari has no
scroll anchoring. If a Safari client matters, `scroll.ts` needs an explicit anchor around the patches
of a reading: note the first window node's top, patch, scroll by the difference, and set
`overflow-anchor: none` on the page's boxes.

## Where each piece belongs

The gate, the window report and the anchor name no Suzatary type. They belong in Prosopon: the
comparison in `viewtree`, the gate in the runtime crate `prosopon`, the window report in `scroll.ts`
and `host.ts`. The words of the line are this repository's, in `web/src/view/toast.ts`.

## What is open

1. The gate and the updates line on every page. Each page's own wait goes with it, such as the old
   tree that `todos.rs` keeps drawn until the worker answers.
2. The check `stillAround(page, act)` in `web/e2e/harness.ts`. It notes the top of every visible
   element that holds text, runs `act`, waits two frames, and requires the same tops, except for what
   the scene's own tap removed. Each scene starts with a screen of content below the window, so that
   a scroll clamped at the end of the page is not read as a move. It runs on the Todos page, the
   Inbox and a conversation.
3. The hold for "Did it", which has no Undo. It needs the chains' acts in the journal
   ([`writepath.md`](writepath.md)).
