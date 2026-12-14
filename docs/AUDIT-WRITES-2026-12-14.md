# The flows that write, at phone width — 2026-12-14

Roadmap task `writesaudit`. The earlier read-only audit looked at the pages that
only read; this one looks at the flows that write, as a careful person who uses
the app every day would. It reports and fixes nothing: each finding names a
change, and the owner chooses which to take. It changes no code.

The pictures are not in the repository. Each finding below describes what the
picture showed.

## The answer, in four sentences

**The writes work, and their confirmations do not yet keep their promises.**
There are 14 findings. The worst is that a change made while offline is
announced as "goes through once the connection is back", and in the test world
it did not go through until the page was reloaded. The next two are that Send's
question lands out of sight on a phone, and that the keyboard hides the button
that finishes a write (Add todo, and Send in a new conversation).

## How it was measured

- **Build.** origin/master at `e0acc33`, the fixture binary `suzatary-dev`
  (`scripts/app-build.sh --fixture`) and the production web bundle
  (`scripts/build-web.sh`).
- **Test world.** The e2e harness's own fixture servers (`scripts/web-e2e.sh`),
  the writer login (`E2E_BASE_WRITE`), the scripted model and the recorded
  transport: a tap sends nothing outside the container. The cast is the fixture's
  (Ada, `example.test`). Nothing was pointed at a live instance.
- **Driver.** Throwaway scene files run through the harness over CDP and removed
  afterwards (not committed). Each step was photographed and each picture read
  before the next step.
- **Widths.** 360 and 412 CSS px for every flow, 800 px tall. The composer also
  at 900 px. Chromium's `deviceScaleFactor` was 1.
- **Keyboard.** CDP has no on-screen keyboard. A phone with adjustResize (the
  Android manifest sets `windowSoftInputMode="adjustResize"`) shrinks the page's
  height when the keyboard opens, so the viewport was made short: 400 px and
  330 px tall: an 800 px phone with a very tall keyboard, or a 640 to 720 px phone
  with a usual one. After each
  shrink the focused field was scrolled into view with `scrollIntoView({block:
  "nearest"})`, as Chrome does for a caret. The native keyboard itself is in the
  last section.
- **Offline.** `Network.emulateNetworkConditions` with `offline: true`, applied
  to the page and to the core's worker (`attachWorkers`), since the worker makes
  the writes' requests. The network was restored with `offline: false`.
- **Streaming.** The scripted model answers in one piece; there are no partial
  words to watch. "While it streams" is therefore the "Thinking · N s" line with
  its Stop button (a `take your time` round that waits for a release), and "after
  it ends" is the answer, Stop and Regenerate.
- **Not covered.** The Todos page's row layout (title width, moves line, order,
  clipped marks) is in work in another session and is left out. Findings that
  repeat the earlier audit (ISO dates, microseconds on settled rows, text cut at
  200 percent) are not listed again; where a write's picture shows one, it is
  noted in passing.

## The findings, worst first

### 1. A change made offline is not sent when the connection comes back

- **Page, width.** Todos (Done) and a conversation (a question); 360 px. The
  same code path at 412 px; the question did not land there either.
- **Steps.**
  1. Open "Book the flight to Oslo" in place on Todos.
  2. Cut the network (page and worker). Tap Done.
  3. Wait about 7 s, then restore the network and wait.
  4. For the question: in an answered conversation, cut the network, type a
     second question and tap Send, then restore the network.
- **What is seen.** Done: the row is marked "done · sending" and a toast says
  "marked done" with Undo. About 7 s later the toast changes to "A change is
  still on its way. It goes through once the connection is back." After the
  network returns (`navigator.onLine` true, an `online` event dispatched, the
  tab visible) the box had not taken the change after 60 s. A reload of the
  page sent it within 3 s. The question: its turn shows "Sending…" and Stop; no
  answer arrived within 60 s of the network returning.
- **What a person expects.** The words on the toast are the promise: the change
  goes through by itself. They lock the phone, come out of the tunnel and
  expect the todo to be done on the other device.
- **How often.** Every dead spot a person crosses with an act in hand: a lift,
  a tunnel, a train. A person who never reloads leaves the act sealed on the
  phone while the box and every other device show the todo open.
- **Caveat.** Seen with CDP's offline emulation. The Android question list asks
  whether a real connectivity change behaves the same.

### 2. Send's question is out of sight after the first tap

- **Page, width.** A conversation holding a proposed email (the same card in
  the Inbox); 360 and 412 px.
- **Steps.** Open the conversation that holds a proposed-email card. Tap Send.
- **What is seen.** The card unfolds its Details ("Because of", From, To,
  Subject, the body) and the page scrolls a little. The question "Send to
  counsel@example.test?" with "Yes, send it", "No" and "Why, or what next" is
  below the unfolded details: its top edge stood at 883 px on an 800 px screen
  at 360, and at 688 px at 412, where the composer starts at 676 px and covers
  it. Nothing on the visible part says that a second tap is needed, or where.
- **What a person expects.** The tap on Send brings the question into view, or
  the screen says "now confirm below".
- **How often.** Every outbound email, and it is the one act the app asks to
  confirm.

### 3. With the keyboard up, the Add todo button is off the screen

- **Page, width.** Todos, the add sheet; 360 and 412 px, 400 px tall.
- **Steps.** Tap "Add a todo". The field takes focus. Type "Renew the lease".
  Open the keyboard (the viewport becomes 400 px tall).
- **What is seen.** The sheet scrolls inside itself (660 px of content in a
  380 px box). The typing field and its preview are in view; the group chips are
  half in view; the primary "Add todo" button stands at 618–662 px on a 400 px
  screen, below the edge. At 330 px tall it is further down. The tab bar
  (344–400 px) stands over the sheet's lower part. There is no hint that the
  sheet scrolls and no way to add from the keyboard.
- **What a person expects.** The button that ends the form stays in reach while
  they type, or the keyboard's own action key adds the todo.
- **How often.** Every todo added while the keyboard leaves the page under about
  660 px, the height of the sheet's content: that is every phone.

### 4. In a new conversation the keyboard puts the tab bar over Send

- **Page, width.** A conversation with no turns yet; 360 and 412 px, and the
  same at 900 px when the window is 330 px tall.
- **Steps.** Open a new conversation. Tap the composer and type a question of
  five lines. Open the keyboard (400 px, then 330 px tall). Tap where Send is.
- **What is seen.** The composer sits in the page's flow here, not at the foot
  (it sticks only after the first answer). At 400 px tall its Send button
  (355–399 px) lies under the tab bar (344–400 px). At 330 px tall Send is at
  286–330 px and the tab bar at 274–330 px; the element at Send's centre is the
  tab bar's "More" label. A finger tap there opened More, kept the text and sent
  nothing. At 900 × 330 the composer's last line and its Send are cut by the tab
  bar in the same way.
- **What a person expects.** Send answers the tap. In a conversation that
  already has an answer it does (checked: the composer then sticks above the tab
  bar, the six-line text fits, the tap sends).
- **How often.** The first question of every new conversation, on a phone whose
  keyboard leaves under about 450 px. Short phones and a phone held sideways meet
  it every time.

### 5. A device nobody trusts: Add todo does nothing, and Done is missing

- **Page, width.** Todos; 360 px.
- **Steps.** In a browser whose key is not trusted yet: open a row; tap "Add a
  todo", type "Renew the lease" and tap "Add todo".
- **What is seen.** The opened row offers Open and Ask; Done is not there and
  nothing says why. After "Add todo" the sheet stays open with the text in it.
  Three seconds later there is still no toast, no refusal under the field and no
  mark on Todos. The words that explain it ("This device is not trusted to write
  yet: trust it from Settings → This device …") are on the secretary's page and
  in Settings, and in an Inbox card once the device has asked; the page where the person first writes
  says nothing.
- **What a person expects.** The press says why it did nothing, or the page says
  once, at its head, that this device cannot write yet.
- **How often.** The first day of each new device, until it is trusted; every
  press fails in the same silence.

### 6. A question sent offline reads "Sending…" and says nothing else

- **Page, width.** A conversation; 360 px.
- **Steps.** In an answered conversation, cut the network, send a second
  question, and wait 17 s.
- **What is seen.** The turn says "Sending…" and a Stop button stands below it,
  at the start and 17 s later. There is no offline banner, no toast and no mark
  that this device is offline. The Done act, in the same state, says so after
  about 7 s (finding 1).
- **What a person expects.** The same words in both places: "waiting for the
  connection", and what happens next.
- **How often.** Every question sent without a connection.

### 7. The Copy chip is drawn over the first line of every answer

- **Page, width.** A conversation, the model's answer; 360 and 412 px.
- **Steps.** Read any answer whose first line reaches the right edge.
- **What is seen.** "Copy" stands at the answer's top right, on top of the text.
  At 360 px it covers "are" in "Tap it when you are happy with the wording" and
  the end of "for the wording"; at 412 px it covers the end of "happy" and of
  "stopped before it landed". The letters show through the chip.
- **What a person expects.** The first line wraps before the chip, or the chip
  stands outside the text.
- **How often.** Every answer whose first line reaches the right edge.

### 8. The toast and the add sheet are see-through, and the page shows through

- **Page, width.** Todos after Done, Settings after a wrong code, the add
  sheet; 360 px.
- **Steps.** Tap Done on a row; read the toast. Type a wrong pairing code. Open
  the add sheet over the list.
- **What is seen.** The toast's fill is `--sheet`, `#ffffffbf`: a quarter
  clear, with no blur behind it in these pictures. Under "marked done" the faint
  row stood out as "13%" and "File the permit renewal", and the Undo button's
  word sat on "renewal". The wrong-code toast lay on "A Proton Mail account".
  In the add sheet the list's rows ("Book the flight to Oslo", the Open and Ask
  buttons of an opened row) show through the typing preview and the group chips.
- **What a person expects.** Words that are read once (a refusal, an Undo) are
  legible; the rows behind do not compete with them.
- **How often.** Every toast and every opening of the add sheet.

### 9. The confirmation of an add names the slug, cut short; Done names nothing

- **Page, width.** Todos; 360 px.
- **Steps.** Add "Renew the lease and call the landlord about the long deposit
  paperwork that never ends". Tap Done on "Pack for the trip".
- **What is seen.** After the add the toast reads "added" followed by the
  generated id (the first words without spaces) cut in the middle of a word. After Done it reads "marked done" with no
  todo named, over an unrelated row (the group "Study", "Read the tenancy
  rules").
- **What a person expects.** "Added: Renew the lease and call the landlord…" and
  "Done: Pack for the trip".
- **How often.** Every add and every Done.

### 10. Sending an email is confirmed with the word "Tapped"

- **Page, width.** The conversation and the Inbox; 360 px.
- **Steps.** Tap Send, then "Yes, send it".
- **What is seen.** A toast says "Tapped". The card says "Tapped 08:35 on
  2026-12-14 · not at the box yet" (the ISO date is the known finding), then
  "Sent to counsel@example.test" when the box has it. The toast stays up after
  the person has gone to the Inbox: it was drawn over an unrelated setup card
  there.
- **What a person expects.** "Sent", or "Sending to counsel@example.test", on
  the toast; "tap" is the app's word for the act, not the person's for the
  result.
- **How often.** Every Send.

### 11. Trusting a device is not confirmed, and the refusal stays up

- **Page, width.** Settings, This device; 360 px.
- **Steps.** "Enter the code from the box". Type a wrong code, tap Trust this
  device. Clear it, type the right code, tap Trust this device.
- **What is seen.** The wrong code gives "That is not the code the box printed.
  4 tries left." over the page. After the right code the whole "This device"
  block disappears and the page jumps to its top ("Ask to add or change
  anything", Connect an account); the wrong-code toast was still on screen in
  the next picture. Nothing says "This device is trusted".
- **What a person expects.** A line that says it worked; a refusal that goes
  when the fault is mended.
- **How often.** Once per device. It is the last step of setup and the first
  thing a new owner does.

### 12. While it thinks: the clock restarts, and a stopped answer reads "You did / Ada stopped the answer"

- **Page, width.** A conversation; 360 and 412 px.
- **Steps.** Ask a question that takes time. Wait 3 s ("Thinking · 3 s"). Go to
  the Inbox and back. Later, tap Stop.
- **What is seen.** On return the line reads "Thinking · 0 s" after several
  seconds of real thinking. After Stop a turn reads "YOU DID" and "Ada stopped the
  answer": the person's own name, in the third person, under "You".
- **What a person expects.** The clock keeps counting; the turn reads "You
  stopped the answer".
- **How often.** The clock: whenever a person leaves while the model works.
  The wording: every Stop.

### 13. The "…" and Reply buttons under a turn are narrow

- **Page, width.** A conversation; 360 px.
- **What is seen.** The "…" button under each turn is 35 px wide and 44 px tall
  (the existing 44 px scene checks height only). It sits beside "Reply".
- **What a person expects.** A 44 px square for each.
- **How often.** Every turn the person opens the menu on.

### 14. The row just opened for Done can stand under the add bar

- **Page, width.** Todos; 360 px.
- **Steps.** Open the last visible row in place (here "File the permit
  renewal").
- **What is seen.** The row's Open, Done and Ask buttons start at the line
  where the "Add a todo" bar and the tab bar begin; Ask is half hidden. The page
  does not scroll the opened row into view. This is about the bar over the
  buttons; the rows' own layout is out of scope (see above).
- **What a person expects.** The acts of a row they opened are on the screen.
- **How often.** Whenever the opened row is within one screen of the foot,
  which is the lower third of the list.

## What only the Android wrapper can show

These are questions, not findings.

1. Does the native keyboard resize the WebView as adjustResize does in the
   emulation (findings 3, 4), or does it overlay the page? With edge-to-edge,
   does `env(safe-area-inset-bottom)` include the keyboard?
2. Does Chrome's WebView scroll the focused field into view when the keyboard
   opens, and does the tab bar then cover the field or its Send button?
3. Does the keyboard's action key (Go, Send, Enter) have a meaning in the
   composer and in the add sheet, and could it end the form (finding 3)?
4. Does a real connectivity change (airplane mode, a tunnel) fire `online` in
   the WebView, and does the sealed act go out without a reload (finding 1)?
   What does the app do when the process has been frozen in the background
   for minutes?
5. What does the system back button do with the add sheet open, with Send's
   question open, with a toast showing, and in a conversation that is
   "Sending…"? Does it lose the typed draft?
6. After the OS kills the WebView's process while an act is sealed but not
   sent, does the act survive and go out on the next start?
7. Does the paperclip open the system's picker with photos and PDFs, and is the
   chosen file named on the turn, as in the browser?
8. When a push notification's Open lands on a card, is its Send question in
   view (finding 2), given the status bar and the gesture bar?
9. Does long-press, text selection and the spell-check underline over the
   composer behave on the real keyboard, and does autofill offer anything on the
   pairing code field?
10. With the phone's text at its largest setting, do the toast and the add sheet
    still fit above the tab bar (finding 8)?
