# One strip says where Back goes, what runs elsewhere, and where the Secretary is

Task `herestrip`. The form at the top is built (`app/pages/src/strip.rs`); the form at the bottom is not. Each
picture is a drawing of an invented store, made from the app's own pages, tokens and fonts. Sheets 1 to
5 are at 412 × 892 and show, from left to right, today's page, the strip at the top shut and open, and
the strip at the bottom shut and open. Sheets 6 to 9 show only today's page and the top form: a refused
change, a phone of 360 px, and a wide window. Open a picture to see it at full size.

**The left slot is gone since.** The way back stands above each pane, as the names of the pages a person came
through, and "Close" at a pane's head takes the place of "Hide". What this page says of the left slot, of the
crumb row and of "Hide" is the design before that.

**The right slot is gone too.** "Ask the secretary" stands in the line at the bottom (`app/pages/src/bar.rs`) and opens
the talk about the page in front in a window of its own. What this page says of "Secretary" in the strip, and of a
talk that stands beside a page, is the design before that.

## The strip

The strip is one row, 48 px high. It has three slots, and each slot has one meaning on every page.

| Slot | What it says | What a press does |
|---|---|---|
| Left | The page before this one: "‹ Inbox". Where there is none, the page this one belongs to: "‹ Briefings". Else it is empty. | Goes to that page. |
| Middle | What runs or waits outside this page, on one line: "Writing an answer". With nothing to say it is only the small circle, with no words. | Opens the strip. It never does anything else. |
| Right | "Secretary", where the header has it today. On a phone, that is a page about one thing. | Opens the talk about this page. |

**On a quiet day the middle has no words**, so words there always mean something. A press on the circle still
opens the strip, which says "Up to date. This device has everything the box has." A screen reader hears
"Up to date".

The open strip is a panel over the page, and the page does not move. It lists each thing that runs or
waits elsewhere in full words, with a link to its place and the acts it has today. A second press, a
press outside it, or Android's Back closes it. A press on the left slot goes to its page, and every move
closes the panel.

**The form is the one at the top.**

- It takes the place of the header and of the crumb row, so the phone gains no new row.
- It stays where it is when the keyboard opens.
- Back at the top left is where a phone's reader looks for it.

**What is worse about the top form:**

- It is the farthest place from the thumb. Android's Back gesture goes to the same page, but the middle
  and the right slot have no such second way.
- It is about 15 px higher than today's header. The Inbox and the Todos list have no crumb row, so
  their content starts about 15 px lower than today. In a talk and in a todo it starts about 40 px higher.

**The bottom form is refused.** The thumb reaches it, and the page gets the header's height back. But the
strip then stands on the tabs, so a press that misses one hits the other. The composer has to rise
48 px. With the keyboard open, the strip stands between the composer and the keys, and it moves each
time the keyboard does. Its open panel covers the composer. The foot notice needs a new place too.

## When the words do not fit

The middle never cuts a word with "…". Each thing it can say has fixed forms, each of them true, and the
middle shows the longest one that fits. The space around the middle comes first, also when the shorter words
follow from it: 16 px after Back, or after "More" in a wide window, and 8 px before the right slot. At 412 px
that leaves room for 115 px of words, and at 360 px for 63 px. The border of a failure takes 2 px of it.

| What it says | Its width | Where that does not fit | Its width |
|---|---|---|---|
| "1 change refused" | 94 px | **"1 refused"** | 51 px |
| "2 changes refused" | 102 px | **"2 refused"** | 51 px |
| "1 change left out" | 90 px | "1 left out" | 46 px |
| "Cannot sign" | 66 px | "Can't sign" | 54 px |
| "1 asks for you" | 75 px | "1 asks" | 34 px |
| "2 not sent" | 55 px | the same words | |
| "Offline" | 37 px | the same words | |
| "Writing an answer" | 100 px | "Answering" | 58 px |
| "Connecting…" | 76 px | "Connecting" | 63 px |
| "Syncing" | 44 px | the same words | |
| "New version" | 68 px | "Update" | 40 px |

A change this device could not write is "1 not saved" (61 px), at every width. With more than one, only the
number and the "s" change, and each short form still fits. The middle names the most urgent thing and does
not say that there are more. "1 refused · 1 more" would read as two refusals. The panel lists them all.

**Offline is the one thing that also shows beside another.** With a refused change and no connection, the
words and the colour of the slot say "1 change refused", and the small circle says offline: it is grey, with
a stroke through it. It has the stroke whenever the device is offline, whatever the words are. The stroke is
there because a grey circle in a red slot is easy to take for a red one, and because some people do not see
the two colours apart. A screen reader hears "1 change refused, offline", and the panel has a row for each.

*Refused* is a change that the box answered no to, an answer to a card or a change to a todo. *Left out* is
a change that this device itself did not put in its copy.

**When even the short forms do not fit**, on a narrower phone or with larger text, the middle takes a
second row of the strip, over its full width. The phone's width and its text size decide this, not the
message, so the strip never changes its height when something happens. This is not drawn.

## A refused change stands in full until the person opens it

Three words in a small slot are easy to miss. So the whole sentence also stands directly under the strip,
over the page, with "Show" at its end.

| Moment | What the person sees |
|---|---|
| The box refuses a change | The middle says "1 change refused", and the sentence stands under the strip. It is never cut: it takes as many lines as it needs. |
| The person goes to another page, or closes the app and opens it again | The sentence still stands. |
| The person presses the sentence, or the middle | The panel opens and lists every failure in its full sentence, with its acts. They all count as read. |
| The panel closes | The sentence is gone. The middle still says "1 change refused" until the change is dealt with. |
| A second change is refused | Its sentence stands, and the middle says "2 changes refused". |
| One is refused while the panel is open | It joins the panel as a row, in its full sentence. It counts as read. |

**A refused change is dealt with** when the card is answered again or ends, or when the person lets the
change go. A todo's change has that act today, "Let go of it", and its row says how many unsent changes it
drops. A refused answer to a card has no such act today. It needs one, and the pictures do not show it.

- **It moves nothing.** The page gets the same extra room at its top and is scrolled by the same amount,
  so each word stays where it was. A page too short to scroll gets the missing room at its end. The person
  can scroll up to what the sentence covers. A page opened later starts below the sentence. The room goes
  when the panel opens: a page scrolled up into it moves up by the part in view, behind the panel.
- **Only the newest failure has its sentence there**, because more would cover the page. The panel has
  the others.
- **It takes no press meant for the page.** A press on it in the first 500 ms does nothing.
- **It is for every failure:** a change that was refused, left out or not saved, and a browser that
  cannot sign. Nothing else gets a sentence.

I refused three other ways. A notice at the foot leaves by itself, and the next Undo takes its place. A
dialog stops a person who is writing. Today's bar pushes the page down under the finger.

## The pictures

The files are not in the tree. Each link goes to the last commit that has them.

**1. The Inbox.** Nothing runs elsewhere and there is no page to go back to, so the strip is only the small
circle. Open, it says "Up to date".

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/1-inbox-light.svg" width="900" alt="The Inbox, light: today, then the strip at the top and at the bottom, shut and open">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/1-inbox-dark.svg" width="900" alt="The Inbox, dark">

**2. A talk about a card, opened from the Inbox.** Today the crumb "Inbox" and the button "Hide" both
leave the talk. The left slot is the one way that remains.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/2-talk-light.svg" width="900" alt="A talk about a card, light: Back says Inbox">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/2-talk-dark.svg" width="900" alt="A talk about a card, dark">

**3. A todo, opened from the briefing.** All three slots have words. Done and Cancel stay on the page.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/3-todo-light.svg" width="900" alt="A todo opened from the briefing, light: Back says Briefing, and Secretary stands at the right">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/3-todo-dark.svg" width="900" alt="A todo opened from the briefing, dark">

**4. The whole conversation, with the keyboard open.** Today the crumb has scrolled off the screen
with the page. The strip keeps Back in view.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/4-keyboard-light.svg" width="900" alt="The conversation with the keyboard open, light">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/4-keyboard-dark.svg" width="900" alt="The conversation with the keyboard open, dark">

**5. The Todos list, while the secretary writes an answer in a conversation.** Today no page but the
conversation itself says so.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/5-list-light.svg" width="900" alt="The Todos list, light: the strip says Writing an answer">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/5-list-dark.svg" width="900" alt="The Todos list, dark">

**6. The Inbox, with an answer the box refused.** Today a bar pushes the page down. The strip says it in
its slot, the sentence stands under it until the person opens it, and the card still says it too.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/6-unsent-light.svg" width="900" alt="The Inbox at 412 px, light: today, refused with the full sentence, open, read with only 1 change refused left, and a second one refused">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/6-unsent-dark.svg" width="900" alt="The same five moments, dark">

**7. The same on a phone of 360 px.** The middle says "1 refused", and the sentence takes two lines.
The last picture has a refused change to a todo, with today's "Let go of it".

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/7-unsent-360-light.svg" width="900" alt="The Inbox at 360 px, light: the strip says 1 refused">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/7-unsent-360-dark.svg" width="900" alt="The Inbox at 360 px, dark">

**8. All three slots at 360 px.** "‹ Conversations" is the longest way back. It takes 103 of the slot's
116 px, so 29 px stay clear between it and the middle. The fifth picture is the smallest room there is,
with the keyboard open. In the last one the device is also offline: the circle has its stroke.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/8-places-360-light.svg" width="900" alt="A todo and a conversation at 360 px, light: only the circle, Answering, 1 refused, the longest way back, a refusal while the person writes, and a refused change with no connection">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/8-places-360-dark.svg" width="900" alt="A todo and a conversation at 360 px, dark">

**9. A wide window**, at 1280 px and at 992 px, the narrowest one the app draws as wide. There Back is
"‹" alone.

<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/9-wide-light.svg" width="900" alt="A wide window, light: today, refused, open, a todo beside the briefing, the talk beside a todo, and the narrowest wide window, where Back is an arrow alone">
<img src="https://raw.githubusercontent.com/fulfilium/suzatary-core/75c2cbd1fd951e09ac2273c5ab3455605c1c4f54/docs/design/herestrip/9-wide-dark.svg" width="900" alt="A wide window, dark">

## A wide window

The header becomes the strip, so there is no new row, and the row of crumbs over the pages goes. From left
to right it holds Back, the tabs, the middle and "Secretary". Back stands where the name "Suzatary" was.

- **Back is one for the window.** It goes to the nearest page left of the ones that are drawn. Where there
  is none, it goes to the page that the leftmost one belongs to. Where the list already stands beside its
  conversation, the slot is empty.
- **The middle is a box of 240 px** next to "Secretary", so it has the full words, and a new count on the
  Inbox tab does not move it. In a window narrower than about 1173 px it takes what the tabs leave.
- **Under 1060 px Back is "‹" alone**, in a slot of 44 px. The tabs take 677 px, so with the full slot no
  words would fit in the middle at 992 px. A screen reader still hears "Back to Briefings". The middle then
  has at least 131 px, which is room for every short form with 16 px after "More". The cost is that the
  place Back goes to is not on the screen, and that the tabs start 72 px more to the left than in a wider
  window. Only the window's width decides this, so nothing moves while the person works.
- **The sentence stands under the header**, over all the pages, on one line unless its reason is long.
  Each page gets the same room at its top.
- **The panel is 480 px wide** and opens under the middle, at the right.
- **"Secretary" stands on pages of many things too**, as it does today. While the talk stands beside the
  page the slot is empty, also as today. A talk can come to stand there by itself, and the slot then
  empties by itself too. It keeps its room, so nothing beside it moves.
- **"Hide" stays on a talk that stands beside a page.** It closes that one page, and Back does not.

## What it means

At a place `w`, a page is what it shows and the set of moves and actions a person has there. The set
depends on the place, so its type does too. Niu and Spivak
([Polynomial Functors](https://arxiv.org/pdf/2312.00990)) write this as a polynomial: a sum over
**positions** (here the places), each with its set of **directions** (here its moves and actions).

```text
app              = Σ over places w of y^(moves(w) + actions(w))
Here             = (Shown, Said, Elsewhere)              what the desk and the stores hold

back(shown)      = the nearest crumb before the drawn pages; else the parent of the leftmost of them; else nothing
door(said)       = said.door                             None, or Header
says(elsewhere)  = the forms of the most urgent thing in it, longest first; or no words, when it is empty
circle(elsewhere)= offline, when the link is off; else the look of the most urgent thing; else quiet
unread(elsewhere)= the newest failure the person has not opened, if there is one

strip(here)      = (back(shown), (circle(elsewhere), says(elsewhere)), door(said))
sentence(here)   = unread(elsewhere), in full
panel(here)      = every thing in elsewhere, most urgent first; or "Up to date", when it is empty
```

The strip is a **lens** from the app to a smaller interface. Forward, it reads three slots from the
place and from what runs elsewhere. Backward, it takes each press to a move or an action. **The law:**
every press on the strip is a move or an action the app already has. Opening the strip is the one
exception. The strip's state is `Shut` or `Open(rows)`, where `rows` is the order the panel opened with.
Each failure also has `Unread` or `Read`. The device keeps it with the failure, so it survives a reload and
ends with it. Opening the panel makes every failure `Read`.
Each part that is taken over keeps the state it has today: `needsyou` keeps what the person put off with
Later, and the left-out list keeps its question before a reset.

- **The page draws the actions, and the strip draws the ways out.** A todo's Done acts on the
  whole page, so it may stand in the strip. It stays on the page, because it needs the reason field
  beside it.
- **What runs in this page is left out.** An answer being written in the conversation in view is not in
  `elsewhere`; the page shows it. A failure is never left out, because its card can be off the screen.
  So a failure is the one thing that is said more than once.
- **"Asks for you" is what the popup would show**: a card that began to wait after the app opened and
  is not on the screen. The Inbox's count still says how many wait in all.
- **The order is fixed:** failed, then asks for you, then not sent, then offline, then running, then a new
  version. *Failed* is a change the box refused, one this device could not write or left out, and a browser
  that cannot sign, in the order refused, not saved, left out, cannot sign. *Not sent* is every other
  change the device holds, once `outbox` calls it late. *Running* is an answer being written, a sync, a
  copy that is not whole yet, and "Connecting…".
- **No page tells the strip anything new by hand.** The crumb's word comes from
  `destination::word`. One thing is told by hand today, and the strip inherits it: a message's page
  names what it is about (`Named`), because its address may use another id than its row does. Four pages
  give their parent today: a briefing, a mail thread, a message and the secretary's memory. It is the same
  for every page of a kind, so it becomes one function of the place.

## The five rules

1. **The tabs do not change.** They keep their shape, words, mark and count, and their place on every page.
   In a wide window their place depends on the window's width, and on nothing else.
2. **Nothing moves under a finger.** The window's width fixes the width of the three slots. When something
   happens elsewhere, words come, change or go in the middle, with their colours, inside the same box. The
   whole box takes the press, also when only the circle is in it, and a press there still opens the strip.
   A failure also brings its sentence, over the page: no word or control moves, and a press in its first
   500 ms does nothing. The left slot changes only when the person moves. So does the right one, except in
   a wide window, where it empties when a talk comes to stand beside the page by itself. A press there
   then does nothing.
   While the panel is open, a new thing joins at its end, and a row whose thing is refused or finished
   keeps its place and says so. The order above applies at the next opening.
3. **One slot has one meaning.** Back is at the left end, also when that slot is empty.
4. **An action stands in the strip only where it acts on the whole page.** The one action in the shut
   strip is "Secretary", which is about the whole page. Confirm, Dismiss and Reply stay on their card.
5. **The strip is never the only sign of a failure.** A refused answer stays on its card and a change
   that was left out stays on its todo. An act with no row of its own, such as a new topic, has only the
   bar today. So Settings, under this device, lists the same rows as the panel, with their acts and the
   connection. A screen reader hears the middle slot when it changes: at once for a card that asks and
   for a failure, which it hears as the full sentence, and after its own sentence for the rest, as the
   popup and the bars do today. When the words go, it hears "Up to date".

## What it takes over, and what stays

| On a phone today | With the strip | Why |
|---|---|---|
| The crumb row at the top of a page | Taken over: left | It is the way back. A crumb for the page after this one goes: the row that opened that page still does. |
| A page's own back button: "Briefings" on a briefing, "Mail" on a thread and on a message, "Secretary" on its memory | Taken over: left | It is the way back where no page stands before this one. |
| "Hide" on a talk | Taken over: left | It leaves the talk, as Back does. In a wide window it stays. |
| The header's "Secretary" button | Taken over: right | It is the same `Door`. |
| The header's name, "Suzatary" | Goes | It names no place, and the tabs lead to every page it could. |
| The header's dot | Taken over: middle | It becomes the small circle. New are the stroke when the device is offline, the word "Offline" beside it, and a press that says in words what the circle means. |
| The bar "Offline…" | Taken over: middle | It is about the whole device. The panel holds the sentence. |
| The sync line | Taken over: middle | It runs outside the page. The panel holds its numbers. |
| The bar of changes not sent | Taken over: middle | The panel holds its rows and their acts. A refused one also has its sentence. |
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

Thirteen parts go. A person who meets the app today has to learn each of them; with the strip they
learn three slots, one panel, and the sentence for a failure. In a wide window the same parts go, except
"Hide". One thing is new: a page says when an answer is being written elsewhere.

## What Prosopon needs first

These hold for any app, so they belong in the library, and they come before anything here. They are
Prosopon's own work, in this order. I looked at the revision `app/Cargo.toml` pins.

1. **The panel that opens from the top.** Today `Sheet` (`crates/components/src/sheet.rs`) opens only from
   the foot.
   - It takes an edge, head or foot. At the head it starts under the bar (part 2), and its scrim leaves
     the bar free, so a second press on the middle closes it.
   - The bar's middle is what opens and closes it, so it has no header row of its own.
   - It has no grabber, and none is drawn. A press on the middle, on the scrim or on a tab closes it, and
     the tab also goes to its page. It leaves no room for the keyboard, which is at the other end.
   - In a wide window it has a greatest width and stands at one side.
   - Escape and the way it leaves stay as they are in `Sheet`. It is not modal, because the bar and the tabs
     can still be pressed. The focus goes to its first row, and from there Shift+Tab reaches the middle,
     which says to a screen reader whether the panel is open. The focus returns to the middle at the end.
2. **The bar with a middle slot.** Today `Bar` (`crates/components/src/shell.rs`) is a way back and one act
   at the other end.
   - It takes three slots. The two ends have fixed widths, and an empty end keeps its room. Today only the
     ends that exist are drawn, and with neither there is no bar.
   - The middle is one button. It takes a mark, here the circle, and its words as a list of forms, and shows
     the longest that fits. The list can be empty. The button then keeps its width, and the name it takes
     for a screen reader is all that says what it is.
   - The way back takes its words as forms too, with "‹" alone as the shortest.
   - The shell mounts it once, and it stays at the top. Today only `page` can draw it, inside the page. It
     scrolls away with the page, except on a page to write on (`Body::Writing`), where it stays in view.
   - In a wide window it has a place for the tabs, between Back and the middle.
3. **A line that comes by itself over a page.** The sentence needs it, and it is small.
   - The page gets the line's height as room at its top and is scrolled by the same amount.
   - A press on the line in its first 500 ms does nothing. `web/src/prosopon/stay.ts` has this guard for a
     control that moved after a press, and not for one that appears.

## The program it needs here

1. **`Elsewhere`**, an ordered sum over readings that exist: `Mark` (not sent), `BarLine` (a sync, or a
   copy that is not whole), `Link` (the connection), the list of `needsyou`, the left-out list, the
   signing state and the new version. One function gives its words, or none when it is empty.
   One gives the circle, from `Link` and the most urgent thing. One gives its rows, and one the sentence of
   its newest unread failure. `Mark`'s `Entry` has only words today, so it has to keep the `Standing`
   that tells a refused change from one that waits. Each failure has to keep `Unread` or `Read`.
2. **One new reading.** `ConversationRow` carries no state, so no other page can know that an
   answer is being written. The row gains one, read off the same claims as `Transcript::state`: a round
   is open, or a request waits. The outline a row is read from (`Rounds`) keeps no claim today, so it
   has to keep this. `GET /api/stores/events` already tells each tab when the lines' store
   moves, so there is no new route. This is the one change of the wire. A question this
   device has not sent yet is "not sent", not an answer being written.
3. **The strip's program**, in `app/pages/src`, from `(Shown, Said, Elsewhere)`. The shell mounts it where
   the header stands.
4. **Settings** draws the same rows (rule 5).
5. **An act that lets a refused answer go.** `outbox::lets_go` has none for it today.
6. **The deletions, in the same change:** the header, the crumb row, the pages' own back button (its word
   moves to the function of the place), "Hide" on a phone, the bars except "Stale since…", the popup and
   the new-version line, with their styles. Four places give that button its word (`reading.rs` for the
   briefing and the thread, `message.rs`, `memory.rs`), and `chrome.rs` draws it.

## The strongest reason not to do it

**A thing that is not a failure becomes easier to miss.** A card that asks, or a change that is late, is a few
words and a colour in the middle, where today it is a popup or a bar. The words help more than they did,
because on a quiet day none stand there. But they come in a small slot at the top edge, away from
the thumb and from what the person reads. For a failure the sentence answers this. For the rest nothing does.

The sentence has a cost too. It covers the top of the page it comes on, often its title, until the person
opens it or scrolls up. And once it is read, a refused change that nobody deals with is only three words
again, on the strip and on its card.

There are smaller reasons.

- **The circle alone does not look like a button.** A new person may not find that it opens. On a quiet day
  they lose little, because the panel then says only "Up to date".
- **Two things share one line.** With a refused change and no connection the words are about the refusal, and
  only the stroke through the circle says offline. The words are one press away, and today they are a bar.
- **The panel takes the focus.** A phone may close its keyboard when the panel opens, so the fourth
  picture shows the best case.
- **The middle is narrow.** At 360 px, and in a wide window of 992 px, it says less than it could,
  and in that window Back does not name its page. With larger text the strip needs its second row, which
  takes height from the page.
- **The middle changes by itself.** Every other part of the screen now waits for its reader
  (`stillpage`). A line that changes at the edge of sight draws the eye.
- **The two best parts do not need the strip.** Back can stay in view with one line of style, and the
  bars can become one line without a new shape.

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
