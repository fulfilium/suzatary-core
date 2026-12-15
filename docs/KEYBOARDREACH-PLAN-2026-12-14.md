# The button that ends a write stays in reach with the keyboard up

Findings 3 and 4 of `docs/AUDIT-WRITES-2026-12-14.md`: in the add sheet, "Add todo" stood below a 400 px
window; in a conversation with no turns, Send stood under the tab bar and a tap on it opened More.

## What it means

While a text field has the focus on a phone, the keyboard is up. Then nothing fixed may stand over the
control that ends the write, and the control is in view without a scroll the person was not told of.
The rule reads the window and the focus: in a window under 36 rem tall (a keyboard that shrinks the window, as
Android's does by default with `adjustResize`, and the test world's `resize`), the bar hides while a text field or
the composer has the focus, or the add sheet is open. A window the keyboard only covers is not short, so the bar
stays and covers nothing there.

## The types and the one piece

There is one owner of what is fixed to a phone's foot, the tab bar and the docked add handle
(`web/static/style.css`). It was told "keyboard up" by a script (`data-keyboard`), which asked for a
sheet's field and an inset above zero. That left out the page's own fields and every window the keyboard
shrinks. The reading is now one CSS rule over the focus, in a window under 36 rem tall, (`html:has(<a text field>:focus)`): it hides the
two fixed things (`visibility`, so no layout moves under a press). Send keeps the focus in the composer when pressed, so the press cannot bring the bar back; the modal add sheet keeps it hidden while open. With nothing focused, even a sideways phone keeps its bar. The script, its three listeners and the `sources` import are deleted.
The add sheet's button is sticky at the sheet's foot, so the form scrolls under it.

The same rule sets `--covered` to zero on the conversation pages, so the sticky composer rests on the window's foot
while typing; `--tabbar` is left alone, since other rules read it. Send keeps the focus, so nothing moves under a press.
No cost remains: the first version left a bar-high gap under the composer, and this removes it.

Departure from the brief: the brief names the sheet, the composer or the tab bar's placement as the owner;
the tab bar's placement is the one, and neither the sheet's nor the composer's markup changed.

## What the person sees

- Before: the page, the tab bar at the foot, "Add a todo" docked above it.
- Keyboard up (a field focused): the bar and the handle are gone, and in an answered conversation the composer rests on the foot; the add sheet's "Add todo" stands at
  the sheet's foot with the form scrolling under it; Send stands under the text, in reach of a scroll.
- Tapped: the tap lands on "Add todo" or "Send", never on More; the todo is added or the question sent
  as before, with the words each already has.
- On its way, offline, refused, done, undone: unchanged; this change adds no state.
- Keyboard down (the field blurs): the bar and the handle return.

Simpler for the person: one fewer thing to know, since the controls that end a write are where they look.
Simpler in code: one CSS rule replaces a script of three listeners and a viewport source.

## The test

One scene in `web/e2e/keyboard.test.ts` shrinks the window to 360 x 400 for the add sheet and 360 x 330
for a new conversation, and asks that the button is in the window and is the element at its own centre.
It fails on master at Send ("tablabel" stands over it) and at Add todo (below the window).

## Pictures

The gallery's shots at 360 px wide, a short window standing in for the keyboard: `add-sheet-keyboard` (400 px
tall) and `new-conversation-keyboard` (330 px tall). They are read from the gate's shots artifact.
