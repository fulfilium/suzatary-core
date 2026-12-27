# One strip says where Back goes, what runs elsewhere, and where the Secretary is

Task `herestrip`. This is a design, and none of it is built. Each picture is a drawing of an invented
store at 412 × 892, made from the app's own pages, tokens and fonts. From left to right it shows
today's page, the strip at the top shut and open, and the strip at the bottom shut and open. Open a
picture to see it at full size.

## The strip

The strip is one row, 48 px high. It has three slots, and each slot has one meaning on every page.

| Slot | What it says | What a press does |
|---|---|---|
| Left | The page before this one: "‹ Inbox". It is empty where there is none. | Goes to that page. |
| Middle | What runs or waits outside this page, on one line: "Writing an answer". With nothing to say it is "Up to date". | Opens the strip. It never does anything else. |
| Right | "Secretary", on a page about one thing. It is empty on every other page. | Opens the talk about this page. |

The open strip is a panel over the page, and the page does not move. It lists each thing that runs or
waits elsewhere in full words, with a link to its place and the acts it has today. A second press, a
press outside it, or Android's Back closes it. A press on the left slot goes to its page, and every move
closes the panel.

**I would build the top form.**

- It takes the place of the header and of the crumb row, so the phone gains no new row.
- It stays where it is when the keyboard opens.
- Back at the top left is where a phone's reader looks for it.

**What is worse about the top form:**

- It is the farthest place from the thumb. Android's Back gesture goes to the same page, but the middle
  and the right slot have no such second way.
- It is about 15 px higher than today's header. The Inbox and the Todos list have no crumb row, so
  their content starts about 15 px lower than today. A talk and a todo gain about 40 px.

**Why not the bottom form.** The thumb reaches it, and the page gets the header's height back. But the
strip then stands on the tabs, so a press that misses one hits the other. The composer has to rise
48 px. With the keyboard open, the strip stands between the composer and the keys, and it moves each
time the keyboard does. Its open panel covers the composer. The foot notice needs a new place too.

## The six situations

**1. The Inbox.** Nothing runs elsewhere and there is no page to go back to.

<img src="herestrip/1-inbox-light.svg" width="900" alt="The Inbox, light: today, then the strip at the top and at the bottom, shut and open">
<img src="herestrip/1-inbox-dark.svg" width="900" alt="The Inbox, dark">

**2. A talk about a card, opened from the Inbox.** Today the crumb "Inbox" and the button "Hide" both
leave the talk. The left slot is the one way that remains.

<img src="herestrip/2-talk-light.svg" width="900" alt="A talk about a card, light: Back says Inbox">
<img src="herestrip/2-talk-dark.svg" width="900" alt="A talk about a card, dark">

**3. A todo, opened from the briefing.** All three slots have words. Done and Cancel stay on the page.

<img src="herestrip/3-todo-light.svg" width="900" alt="A todo opened from the briefing, light: Back says Briefing, and Secretary stands at the right">
<img src="herestrip/3-todo-dark.svg" width="900" alt="A todo opened from the briefing, dark">

**4. The whole conversation, with the keyboard open.** Today the crumb has scrolled off the screen
with the page. The strip keeps Back in view.

<img src="herestrip/4-keyboard-light.svg" width="900" alt="The conversation with the keyboard open, light">
<img src="herestrip/4-keyboard-dark.svg" width="900" alt="The conversation with the keyboard open, dark">

**5. The Todos list, while the secretary writes an answer in a conversation.** Today no page but the
conversation itself says so.

<img src="herestrip/5-list-light.svg" width="900" alt="The Todos list, light: the strip says Writing an answer">
<img src="herestrip/5-list-dark.svg" width="900" alt="The Todos list, dark">

**6. The Inbox, with an answer the box refused.** Today a bar pushes the page down. The strip says it
in its slot, and the card still says it too.

<img src="herestrip/6-unsent-light.svg" width="900" alt="The Inbox, light: the strip says 1 change refused, and so does the card">
<img src="herestrip/6-unsent-dark.svg" width="900" alt="The Inbox, dark">

## What it means

At a place `w`, a page is what it shows and the set of moves and actions a person has there. The set
depends on the place, so its type does too. Niu and Spivak
([Polynomial Functors](https://arxiv.org/pdf/2312.00990)) write this as a polynomial: a sum over
**positions** (here the places), each with its set of **directions** (here its moves and actions).

```text
app              = Σ over places w of y^(moves(w) + actions(w))
Here             = (Shown, Said, Elsewhere)              what the desk, the dock and the stores hold

back(shown)      = the nearest crumb before the drawn page (Stands::Back or Stands::Before), if there is one
door(said)       = said.door                             None, or Header
says(elsewhere)  = the most urgent thing in it, and how many more there are; or "Up to date"

strip(here)      = (back(shown), says(elsewhere), door(said))
panel(here)      = every thing in elsewhere, most urgent first
```

The strip is a **lens** from the app to a smaller interface. Forward, it reads three slots from the
place and from what runs elsewhere. Backward, it takes each press to a move or an action. **The law:**
every press on the strip is a move or an action the app already has. Opening the strip is the one
exception. The strip's state is `Shut` or `Open(rows)`, where `rows` is the order the panel opened with.
Each part that is taken over keeps the state it has today: `needsyou` keeps what the person put off with
Later, and the left-out list keeps its question before a reset.

- **The page draws the actions, and the strip draws the ways out.** A todo's Done acts on the
  whole page, so it may stand in the strip. It stays on the page, because it needs the reason field
  beside it.
- **What runs in this page is left out.** An answer being written in the conversation in view is not in
  `elsewhere`; the page shows it. A failure is never left out, because its card can be off the screen.
  So a failure is the one thing that is said twice.
- **"Asks for you" is what the popup would show**: a card that began to wait after the app opened and
  is not on the screen. The Inbox's count still says how many wait in all.
- **The order is fixed:** failed, then asks for you, then not sent, then offline, then running, then a
  new version. *Failed* is a change the box refused, one this device could not write or left out, and a
  browser that cannot sign. *Not sent* is every other change the device holds, once `outbox` calls it
  late. *Running* is an answer being written, a sync, a copy that is not whole yet, and "Connecting…".
- **No page tells the strip anything new by hand.** The crumb's word comes from
  `destination::word`. One thing is told by hand today, and the strip inherits it: a message's page
  names what it is about (`Named`), because its address may use another id than its row does.

## The five rules

1. **The tabs do not change.** They keep their shape, place, words, mark and count.
2. **Nothing moves under a finger.** The three slots have fixed widths. When something happens
   elsewhere, only the middle's words and colours change, inside the same box, and a press there still
   opens the strip. The left and right slots change only when the person moves. While the panel is open,
   a new thing joins at its end, and a row whose thing is refused or finished keeps its place and says
   so. The order above applies at the next opening.
3. **One slot has one meaning.** Back is at the left end, also when that slot is empty.
4. **An action stands in the strip only where it acts on the whole page.** The one action in the shut
   strip is "Secretary", which is about the whole page. Confirm, Dismiss and Reply stay on their card.
5. **The strip is never the only sign of a failure.** A refused answer stays on its card and a change
   that was left out stays on its todo. An act with no row of its own, such as a new topic, has only the
   bar today. So Settings, under this device, lists the same rows as the panel, with their acts and the
   connection. A screen reader hears the middle slot when it changes: at once for a failure and for
   a card that asks, and after its own sentence for the rest, as the popup and the bars do today.

## What it takes over, and what stays

| On a phone today | With the strip | Why |
|---|---|---|
| The crumb row at the top of a page | Taken over: left | It is the way back. A crumb for the page after this one goes: the row that opened that page still does. |
| "Hide" on a talk | Taken over: left | It leaves the talk, as Back does. |
| The header's "Secretary" button | Taken over: right | It is the same `Door`. |
| The header's name, "Suzatary" | Goes | It names no place, and the tabs lead to every page it could. |
| The header's dot | Taken over: middle | A colour with no words becomes "Up to date" or "Offline". |
| The bar "Offline…" | Taken over: middle | It is about the whole device. The panel holds the sentence. |
| The sync line | Taken over: middle | It runs outside the page. The panel holds its numbers. |
| The bar of changes not sent | Taken over: middle | The panel holds its rows and their acts. |
| The bar of changes left out, and the one about signing | Taken over: middle | The panel holds their rows and acts. Settings has the acts of signing today, and only the names of what was left out. |
| The popup "Needs you" | Taken over: middle | The panel holds its Open and Later. It still leaves out what is on the screen. |
| The line "Suzatary … is ready" or "Updated to Suzatary …" | Taken over: middle | It is about the whole app. It ranks last. |
| The tabs, their mark and the Inbox's count | Stays | Rule 1. They say where the person is. |
| The bar "Stale since…" | Stays | It dates what this page shows, so it is not about elsewhere. |
| The page's title and legend | Stays | They name the page, and the strip names only what is outside it. |
| The talk's line with "whole conversation →" | Stays | It is about this page's content. |
| Done, Cancel and the reason, on a todo | Stays | They act with the field beside them. |
| A card's buttons | Stays | Rule 4. |
| The composer | Stays | It is where the person writes. |
| "Thinking", Stop and Regenerate | Stays | They are about the answer in view. |
| "↓ new answer" | Stays | It is about a part of this page. |
| "2 updates · Show" | Stays | It holds back a change of this page (`stillpage`). |
| Every notice, with or without Undo, and "Settled today" | Stays | They answer the act just made, near the thumb. |
| A refusal beside its control | Stays | Rule 5. |

Twelve parts go. A person who meets the app today has to learn each of them; with the strip they
learn three slots and one panel. One thing is new: a page says when an answer is being written elsewhere.

## The program it needs

Two parts are missing in Prosopon. Its `Bar` has the way back and one act at the other end, and it needs
a middle slot and fixed widths. Its `Sheet` opens from the foot, and the top form needs one that opens
from the head. Both hold for any app, so they belong there. `rows`, `Button` and `Label` draw the rest.

1. **`Elsewhere`**, an ordered sum over readings that exist: `Mark` (not sent), `BarLine` (a sync, or a
   copy that is not whole), `Link` (the connection), the list of `needsyou`, the left-out list, the
   signing state and the new version. One function gives its words, and one gives its rows. `Mark`'s
   `Entry` has only words today, so it has to keep the `Standing` that tells a refused change from one
   that waits.
2. **One new reading.** `ConversationRow` carries no state, so no other page can know that an
   answer is being written. The row gains one, read off the same claims as `Transcript::state`: a round
   is open, or a request waits. The outline a row is read from (`Rounds`) keeps no claim today, so it
   has to keep this. `GET /api/stores/events` already tells each tab when the lines' store
   moves, so there is no new route. This is the one change of the wire. A question this
   device has not sent yet is "not sent", not an answer being written.
3. **The strip's program**, in `app/pages/src`, from `(Shown, Said, Elsewhere)`. The shell mounts it where
   the header stands.
4. **Settings** draws the same rows (rule 5).
5. **The deletions, in the same change:** the phone's header, the crumb row, "Hide" on a phone, the
   bars except "Stale since…", the popup and the new-version line, with their styles.
   Back out of a talk must keep the record that `dock::hidden` makes, or the talk opens again on the
   next visit.

A phone of 360 px is not drawn here, and neither is a wide window. A wide window has room for a header
and a crumb row for each tile. The bars can go there too only if its header takes the middle slot.
Without that, their code stays for wide windows and the change deletes less than the table says.

## The strongest reason not to do it

**The strip makes a failure smaller.** Today a refused change pushes the page down by about 100 px, in
a full sentence. In the strip it is three words and a colour, in the slot that says "Up to date" on
every quiet day. A reader learns to skip words that are nearly always the same, and then skips the
three that matter. The bar is worse to read with and harder to miss.

Rule 5 lowers this cost and does not remove it: the card says it was refused, but the person has to go
to the card.

There are smaller reasons.

- **Two failures share one line.** With a refused change and no connection the slot says
  "1 change refused · 1 more". That the device is offline is one press away, and today it is a bar.
- **The panel takes the focus.** A phone may close its keyboard when the panel opens, so the fourth
  picture shows the best case.
- **The middle is narrow.** At 412 px it has about 120 px for words, and "Writing an answer" takes 100.
  At 360 px it has about 70, so both that and "1 change refused" are cut with "…". The panel has
  the whole words.
- **The middle changes by itself.** Every other part of the screen now waits for its reader
  (`stillpage`). A line that changes at the edge of sight draws the eye.
- **The two best parts do not need the strip.** Back can stay in view with one line of style, and the
  bars can become one line without a new shape.

If the owner does not want the strip, those two are what I would build in its place.

## Findlater and McGrenere

[Their study](https://www.cs.ubc.ca/labs/edapt/papers/findlater2004.pdf) (CHI 2004) gave 27 people three
menus. In the first the top four items were fixed, in the second the person chose them, and in the third
the system chose them from use. The third was slower than the first, and six people remarked that it was
not consistent.

It does not speak against the left and the right slot. Their words follow from the place, so the same
place gives the same strip, and a person can learn it. Nothing guesses from use.

It does warn about the middle, which changes without the person. Rule 2 is the answer: what changes is
what the slot says, never what a press there does. The study did not test a bar that follows the place,
so it does not support the strip either.
