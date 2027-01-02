# Changelog

All notable changes to Suzatary. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The version is a
reading of the project's own chain of releases (CLAUDE.md, "Versioning"):
MAJOR the last completed release's, MINOR the completed items of the next,
PATCH the releases since MINOR moved.

## [Unreleased]

## [2.2.69] - 2027-01-02

- Completes `owntapnotheld`: When you answer a card, the card itself says so at once

### Fixed
- A card you dismiss, or answer any other way, now shows what came of it by itself, without waiting behind "1 update".
- You can connect your Google calendar when your Google mail is connected already. It is a sign-in of its own, which asks to read calendars and nothing wider, and a pasted calendar link offers it too.
- A calendar, or any source, you connect while the box runs gets its sign-in card at once, with no restart.
- The calendar's Sign in button is drawn on the calendar's line in Settings, not on the mail's line of the same address.
- Connecting an account's mail no longer asks again for a calendar sign-in you dismissed, and the other way round.
- A sign-in card says whether it signs in the mail or the calendar of an address.
- A mail account connected while the box runs can be signed in and send, with no restart.
- The line at the foot of a narrow phone's page no longer cuts off its arrows and reasons.

## [2.2.68] - 2027-01-02

- Completes `endedcardsfold`: A card that is over takes one line in a conversation
- Completes `addednamed`: The notice after you add a todo always names it

### Changed
- In a conversation, a card that is over takes one line: what it was and how it ended. A press opens it whole.
- Cards beside each other that were taken back before you answered them share one line, which says how many and from when to when.
- A card that ends while you read it stays as it is until you open the conversation again.

### Removed
- "Reply" on a card that was taken back before you answered it.

### Fixed
- Settings draws an account or connection that the instance file gains or loses by itself, also when the box has no card to file for it.
- After you add a todo, the notice always names it, by its title. It used to say "added the todo" now and then, or show an id. The page of a todo shows its id only where it has no title.

## [2.2.67] - 2027-01-02

- Completes `calendaronly`: You can connect a Google calendar when your mail is somewhere else

### Added
- You can connect a Google calendar when your mail is somewhere else, by signing in with Google.

### Fixed
- A device that already has the Inbox no longer sends all of it back to the box each time it opens.

## [2.2.66] - 2027-01-02

### Changed
- Every page opens in a window. A page that is open already comes to the front instead of opening twice, and Back gives you the windows as they were. Back goes from page to page, not between the searches or the weeks you looked at inside one.
- Asking about a todo or a letter opens the talk in a window of its own.
- Home replaces the tabs and the More sheet. It lists the applications with the first of their things, and the windows that are open.
- The line at the bottom says what you can do with the page in front: ask the secretary about it, search, go up, turn to the next todo or conversation or the one before, take its window out.
- A window is called by the name of what is in it: the todo's headline, the letter's subject, the conversation's title.
- A letter a todo came from, what a card rests on and what you ask about are links that say, on a second line, what a press opens.
- Which list you see, where the box holds several, and the theme are chosen in Settings.

### Removed
- The check of whether a task helped its goal as much as it said (`todos replay --moves` and `--after`, and the measured source `store.moves_come_true`). An instance file that still names `store.moves_come_true` must drop that `[[measures]]` table.
- "Beside…", and the second Secretary in the bar: what you open stands beside what was there where the screen has room.
- The arrangement of pages a device kept from before this version: the app opens at Todos, once.

### Fixed
- An address written right after a stray at sign and a space is now read whole, also when a character such as `%` stands in the middle of it.
- The time beside a letter is the reader's, whatever time zone its sender wrote from.
- Load more no longer skips letters or shows them again because of a sender's time zone, also when several came in the same second.
- A card shows what became of it as soon as the box has done it. Until now a mail that had gone could still offer "Undo" for some seconds.

## [2.2.65] - 2027-01-01

- Completes `wordsontheway`: A message on its way never says that its words are lost

### Fixed
- A new message no longer says for a moment that its words are lost while the page is still taking it in.

## [2.2.64] - 2027-01-01

- Completes `offlinedateflake`: The check of the list without a connection passes every time

### Changed
- A page that is still reading shows nothing for a moment and then a turning ring; the grey bars and the filling pie are gone, and a button that waits says so in words.
- The conversations are the same rows as every other list, and the open one is marked. A row says in words what waits on you.

### Fixed
- A browser test of the offline list no longer fails by chance.

## [2.2.63] - 2027-01-01

- Completes `anyalphabet`: You can add a todo in any alphabet

### Changed
- What a key does is said once: the keys, the `?` sheet and the palette are read from one list, so they cannot disagree.
- The line above a list kept on the device says when the list is from, and shows only when the box is out of reach or did not answer.

### Fixed
- Opening the app shows your list in the order you left it, with its goal lines.
- A todo written in Greek, Arabic or any other script is added like any other. It was refused for want of an id, on a page that had no field for one.

## [2.2.62] - 2027-01-01

- Completes `conversationshowscene`: The check of new messages in a conversation passes every time

### Changed
- A list of todos waits only for the stores it reads, so the Inbox's first card no longer waits for a followed store that it shows nothing of.

### Fixed
- The browser scene of a conversation's updates line sees its own question before it starts, so it no longer fails on a question it never saw.

## [2.2.61] - 2027-01-01

- Completes `donebeforesent`: A todo you finished says it is on its way until it has arrived

### Changed
- The morning briefs, the mail, the watches and the memory are drawn as the same kind of list. A watch's button reads "Stop watching", and a remembered fact says where it was said without naming an id.
- The Inbox sorts its cards with less work: the time each was asked is read once for each card, not at every comparison.
- The Inbox's first card comes sooner, because the page no longer copies its store at each message before a card is drawn.

### Fixed
- A list no longer comes up empty, as not on this device, when another tab's change arrives just as the list is read.
- The browser check of the date on a list shown without a connection no longer fails by chance.
- A todo you mark done says "on its way" until your box has it. It could say "Done" with a time while the box had not answered.

## [2.2.60] - 2026-12-31

### Changed
- A conversation with the secretary looks like a talk between two people: your messages on one
  side, the secretary's on the other, with the time where an hour or more has passed. A message
  the box refused says why and offers Try again.
- A question stays the same message from the moment you send it, and the row for its answer is
  there at once, so the answer arrives in that row instead of as something new.
- A question kept on your device shows why at once, and Try again sends it without showing it a
  second time.
- While you read further up, one notice tells of each thing: "N new" of a question from
  elsewhere, and "↓ new answer" of the answer to a question you asked on this page.
- The live half of the merge gate, and so the nightly run, runs the core journeys over a copy of your stores, so a fault that only your own data shows is found before a release and not only at the end of a deploy.

### Fixed
- The journeys' copy of your stores no longer keeps the absolute paths of your instance file, through which the journeys could write their cards into the stores you use.

## [2.2.59] - 2026-12-31

### Changed
- The calendar shows one thing once: copies with the same time, title, place and status are one line, which names every calendar that carries it; untitled events are not matched. A line that joins events with different ids says how many, and copies of one occurrence that differ each say that the copies disagree.

### Fixed
- A feed that names a changed instance of a repeating event by its date alone, or by a time in an all-day series, is read as one instance.
- When you open the app with a long list, it no longer draws an older copy of the list first.

## [2.2.58] - 2026-12-31

- Completes `settingstellsnow`: Settings says how each connection is doing now, in plain words
- Completes `journeyten`: The check of Done and Undo after a release passes every time

### Changed
- A button in the bar opens an application where you left it: Mail opens on the message you were reading, not on its list. A second press on the application you are in does nothing.
- A link opens in the pane it stands in, and the way you came is written above the page: an item, its message, the talk about it. A press on a name there goes back to that page and closes nothing.
- Any two pages can stand side by side. "Beside…" opens an application in a pane of its own, where the window has room for one, and "Close" with the application's name takes a pane away. An application you closed opens again where you left it, also after a reload.
- The Secretary beside a page is an application like the others. It is about the last page you were on. A question you are writing there stays while you go to other pages.
- The Secretary no longer opens by itself beside a page you talked about with it. The "Secretary" button in the strip opens it.
- Settings names each connection by what it does for you, such as "Your Work calendar" or
  "Notifications on your phone", in words the plugin gives itself (`does` in its `plugin.toml`).
  A plugin that gives none is "Reading from …" or "Sending through …" and its name. A stored key
  is "the key of" those words.

### Fixed
- When you open the app, the list it draws first now holds what you did on this device: a todo
  you added is there and a todo you finished is not, without waiting for the server to answer.
- Settings says how each connection did the last time it was used the way it is used now. A
  plugin that only sends no longer shows a failure from a day it was loaded as a source: it says
  "Ready. No delivery is recorded yet." until the first delivery after this release, and then
  when it was last used.
- A mail account that syncs no longer says "Nothing has checked it yet." when its plugin's
  permissions differ from the ones its setup asks for.
- The record of how each connection is doing no longer keeps entries of plugins, links and
  devices that were removed: the timer that syncs the plugins deletes them.

## [2.2.57] - 2026-12-30

- Completes `inboxjumpsonce`: The Inbox doesn't jump when your answer arrives
- Completes `newkeypicture`: The pictures of making a new device key are taken every time

### Changed
- A line between two panes stays where you put it, and moving it changes only the two panes it
  stands between. A finger takes it from 22 px away, Escape during a drag puts it back, a tap on
  its handle or an arrow key moves it to the next quarter, third or half, and Home and End move
  it to its ends. A mouse now takes it only in the gap between the two.
- In the Inbox, the card that asks for a sign-in's code waits above what you are reading and is
  counted as new, also when you started the sign-in yourself.
- After a change to a todo, an open page downloads the text that changed, not the whole list again.

### Fixed
- The check that takes the pictures of making a new device key waits for the page to load
  again before it goes on, so it no longer fails there.
- An answer you gave in the Inbox no longer leaves the "Settled today" pile for a moment and comes back.
- The Inbox shows its first card sooner after opening: the page's store writes the letter it
  would send once, when it is read, and no longer at every step of taking the Inbox in.

## [2.2.56] - 2026-12-30

### Changed
- A pull request that changes only settings, documents or a workflow that is not the gate's skips
  the checks that never read them. Every tracked path has a place that says whose checks read it,
  and the checks that build no web run without the files outside `app/` they declare they do not
  read.

### Fixed
- Opening a page downloads each chain's list once. It used to download it up to four times on a new device and
  twice on one that already had everything.

## [2.2.55] - 2026-12-29

### Fixed
- On a box whose key is missing, the Inbox on a device that has no copy of it says so, in the box's words, where it used to wait for ever.
- The check of a deploy over a copy of the stores draws the Inbox again: the copy's server has keys of its own.

## [2.2.54] - 2026-12-29

- Completes `herestrip`: One strip says where you are, what you can do here, and what's still running elsewhere
- Completes `inboxshared`: The Inbox runs on Prosopon's shared state

### Added
- One strip at the top of every page says where Back goes, what needs you elsewhere, and opens the secretary's talk. A press
  on its middle opens a list of everything that failed, asks for you or still runs, the most urgent first, each with what
  you can do about it.
- A small mark in the strip's middle shows at any width, and without colour, that all is well, that something runs, needs
  you or failed, and that the box is out of reach.
- When the box refuses a change, the strip says so in full on whatever page you read, until you open the list.
- A refused answer to a card can be let go of.
- A page says when an answer is being written in another talk.

### Changed
- The strip replaces the header, the row of links under it, the pages' own back buttons, the bars for unsent and refused
  changes, the popup for cards, the line about a new version, and "Hide" on a talk that fills a phone's screen.
- Settings lists the changes that failed or wait on this device with the same words and the same buttons.
- The Inbox holds one history that the phone, the laptop and the box share. A tap is kept on the device before the page
  says so, it is sent when the box is in reach, and a card you answered is never drawn as waiting again unless the box
  said no.
- A coding session on this repository works longer before it sums up its context.

### Fixed
- One refused change is counted once, also where its signature was refused with it.
- "Let it go" on a refused change of a todo lets it go.
- No line of text shows between the top bar and the header of a talk.
- The first message of a conversation stays on the page from the tap. It no longer goes for a moment when the page's
  first reading of the conversation lands before the message is kept.

## [2.2.53] - 2026-12-28

### Fixed
- The guard of the public tree knows a public key by its value: a key that a `Signed` or a `KeyAdded` literal of a file names is admitted wherever that file holds it.

## [2.2.52] - 2026-12-28

- Completes `scrollonepixel`: Opening a todo never moves the page, not even by one pixel
- Completes `morescene`: The check of the More sheet passes every time

### Changed
- Rows of the Todos page stand apart by space alone, and the dashed rule under a page's title is gone. The facts under a row's
  name there stand a little to the right of it.
- A press that comes right after the page under it changed does nothing, on every page and in every sheet.
- The library of the pages is at a newer revision. The rule for a press after a change, the talk with the worker that draws
  Typst and the style of the tiles are now the library's.

### Fixed
- Opening one todo draws no line around the whole page.
- The handle between two pages in a wide window is a small bar under the pointer, not a filled square.
- A question you sent just before you closed a window is sent by the other open window.
- The page keeps its place when the italic of the text face arrives late. The lines moved, and the page moved with them.

## [2.2.51] - 2026-12-28

### Added
- The answers a device can hold today, one device for each state an answer can stop in, are kept as v2.2.47 stored them
  and read by a test. A build that stores an answer another way has these to move.

### Changed
- What the box says to an answer from a device is one function of the answer, the seat that signed it and the cards the
  box holds. It says what it said before.

## [2.2.50] - 2026-12-28

### Changed
- The Inbox opens sooner on a device with many todos: a chain's decisions are read again only when the box answered with
  a new reading of that chain, and no longer each time any todo store on the device moves. In a test on made-up data on a
  slow device (1,200 todos) the first card came after a median 9.5 s where it took 11.2 s, and on a second opening after
  8.4 s where it took 9.3 s.
- Each card the box draws names what it was drawn from, and `suzatary tap` signs over that: the operator's yes covers the
  card as it was read, also when the box wrote to the card in between.
- A device's report names the build of the page that sends it, and not the build the box serves. `suzatary device list`
  shows each device's last reported build and when it reported.
- The Inbox no longer waits for the todo stores before it orders its cards: each card comes from the box with its price.
  A card without a price stands last, the oldest first. A changed price does not move a card a person is reading: the
  new order waits behind the line's Show.
- Several requests that arrive at once while another page is open stack with the oldest first: they come without a price.

### Fixed
- The card that asks you to allow a calendar link's address comes at once after your tap. It could wait behind
  "1 update, Show". The cards for a calendar's address, a sign-in's code and a connected account now say which card they came from.
- One card answered on two devices at once is performed once, whatever it does. Before, that held only for a mail.
- A row that comes back because the box refused its write stays in the list. It could go and come back once more within
  a tenth of a second.
- A sync that begins or ends under an open page moves nothing on it. Its line stands in the header, where before it stood
  above the page and pushed every card down, with its buttons.
- With the box out of reach, a part of a page that could not load says so until an answer comes. Before, each new try took
  the words away for a moment. Try again still shows that the page asks.

## [2.2.49] - 2026-12-27

### Added
- Settings on the box says why a phone gets no notifications: the app is too old, notifications are blocked on
  the phone, Google gave it no address, or its address was never registered. A new Android app says its version too.

### Changed
- The app is built on a newer Prosopon and the Prodrome that goes with it. No feature is added, and no
  stored byte of an existing store changes.

### Fixed
- A mail you approved is not sent a second time when the box's stores come back from a backup: the box looks for it in
  Sent before every send, and sends only after a sync that began two minutes after the server started has read the whole
  account. In the first minutes after a start, an approved mail waits for that sync; an account read through a mail
  plugin waits for the first sync that brings nothing new.
- A card whose act ran is answered once and says so, also when a step after the act failed. Its outcome names that step.

## [2.2.48] - 2026-12-27

### Changed
- The Inbox asks the box for its cards in one request, where it sent one for each conversation, so it appears a little sooner. In a test on made-up data (40 conversations, 900 proposals) a second opening fell from a median 7.1 s to 6.0 s, and the first opening on a new device from 17.2 s to 16.2 s.
- The cold sync bench also times a second opening of the same device and counts its requests for cards.
- A browser test whose page stops answering says whether the page crashed, was running a script that has not ended, or
  was held by the browser.

### Fixed
- A conversation begun right after the page loaded now opens, where the page said the box did not answer although it
  had taken the line.
- A todo opened just after the page loads no longer says that a trusted device may not write. Until the device has
  read whom the box trusts, the page shows Done as it does on a writing device, and the box judges the change.
- The notice and the Done button change as soon as the device knows its standing. They could wait behind
  "1 update, Show" while a row was open. A new device sees the notice once its first sync is whole.

## [2.2.47] - 2026-12-27

- Completes `journalall1`: Everything you change on a device goes through one place before it's sent

### Changed
- The mark of a change that is not sent yet names the todo by its title.
- "Did it" on a recurring todo can be undone for five seconds, from the notice on every page and from its
  row in "Settled today". The box gets it after that.
- A message, a rename or a stop in a conversation waits on the device as every other change does: it survives a reload,
  and is sent once.

### Fixed
- After the tap that starts a sign-in, the card that takes its code is drawn as soon as the page has read it, in
  Settings, the Inbox and the conversation. It could wait behind "1 update, Show".
- A change the box refuses puts its row back in the list with the box's reason. The page could take the change for sent
  when it read the list while the change was being kept, and then the refusal showed only as an update to open.

## [2.2.46] - 2026-12-27

### Fixed
- The Android app gets its address for notifications on phones with a new Google Play services, which gave no answer to the way the app asked before. Update the app for it.
- When Google gives the phone no address, Settings says Google's own reason.
- The list of what is not sent yet stays open when you open it. It could close again at once.
- Reply on a card opens the talk about that card in the tab you are in, with the card and its buttons on top, and Back returns to the card where you left it. A link to a card reads as the card's title, and what you type about one thing stays with that thing.
- The Secretary tab opens where you left it, and Back returns to your place in a todo opened from another todo and near the end of a long page.
- After you send a question, "Thinking" no longer shows for a moment with the time since your last question. It shows once the page holds the new question, and counts from it.

## [2.2.45] - 2026-12-27

- Completes `livechaintest`: The check before a release closes a todo that its list really has

### Fixed
- The two web tests of appending run over the repository's own chain, so a deploy's live half no longer fails on a todo your chain does not hold.

## [2.2.44] - 2026-12-27

- Completes `tapbeforecopy`: A tap works before a new device has its own copy

### Fixed
- Something you do before this phone has its first copy of a list is kept and done once the copy arrives, so you do it once. This holds for "Done", an edit, a new todo, an undo and a device you vouch for.

## [2.2.43] - 2026-12-26

- Completes `reviewcorrects`: The daily review mends a card it found wrong, before you see it

### Changed
- When the secretary finds a mistake on one of the triage agent's cards that should stand, it now corrects the card and says what it corrected. Before, it could only describe the mistake in its summary, and the card stayed wrong. The corrected card waits for your tap like any other.

## [2.2.42] - 2026-12-26

- Completes `whereyouare`: A link opens inside the tab you're in, and Back takes you to where you were

### Changed
- The box refuses a letter whose sources name a mail thread and not the newest message of it. The refusal names that message.

### Fixed
- A link opens inside the tab you are in. The bar keeps its tabs, their words and the Inbox's count, and lights the tab you started from, whether you open a todo from the Inbox, a message from a todo or the secretary from a card.
- A press on another tab shows what you left open there, and a press on the lit tab shows that tab's own page and leaves the other tabs as they were.

## [2.2.41] - 2026-12-26

- Completes `onejoin`: Values that can be joined all join the same way

### Changed
- The browser tests of the gate's timed lanes start only the servers they use and share their scenes among idle runners, so a change is checked sooner.
- The digest's spend is added with `+`, a second store's calendar is appended, and one rule's owed cards come `then` another's. None of them is called a join, because each lacks a law of one. Nothing the app does changes.
- In the Inbox, the count of "Settled today" stands at the end of its line, as on Todos.
- A control reached with Tab scrolls clear of the foot of the page.

## [2.2.40] - 2026-12-26

- Completes `notifysays`: Settings tells you whether this phone gets notifications
- Completes `erasetakesmadefiles`: When you erase a message, the files made for it are gone too
- Completes `erasequestion`: Erasing a message asks you one short question
- Completes `seconddonesent`: A Done you give a second time after a refusal is sent
- Completes `eraselistrows`: A change that was right alone doesn't break the others

### Added
- Settings on your phone says in one line whether this phone gets notifications, and if not, what to do. A button opens the phone's notification settings when the phone does not allow them, and another registers a phone the box lost.

### Changed
- A row of the Mail list and of the Briefings list is a title and one line of facts under it, in one block with the other rows.
- "Load more", "Earlier", "Show older", "Retry", "Copy", "Dismiss" and the buttons under a held file look like the other quiet buttons of the app.
- "Load more" and "Earlier" say that they are loading, and "Keep it private" says that it is keeping the file.
- Erasing words asks one short question. Two lines say what is deleted now and that some copies stay for a time, and a tap opens the list of what goes and what stays. The erase card of the Inbox says the same two lines and opens the same list.

### Fixed
- The list of what an erasure deletes and what stays is drawn with the list every page shares. It still reads as short lines under each head.
- A new Linux box can start: `scripts/followed.sh first` pins the app your lock names, which the first run of `suzatary-roots` refused to do without.
- The install guide lets a Linux box other than NixOS download the app from the project's cache, and no longer stops at a secretspec prompt.
- Erasing the secretary's answer, or the messages it answered, now also removes the files that the
  secretary made or opened for it, such as an email saved as a PDF. A file that another message or
  answer still names stays. The next cleanup also removes such files of messages and answers you
  erased before this update.
- A Done you give again after a refusal, on the refused row or after letting it go, is sent, instead of standing as done or let go with nothing leaving the device.

## [2.2.39] - 2026-12-26

- Completes `signinshows`: An account you connect shows on the page by itself
- Completes `livejourneysix`: A new version goes live also when the one before it never did

### Fixed
- When a card you said yes to ends, such as a sign-in waiting for its provider, the page shows the result without your pressing "Show". This holds while the page you tapped it on stays open.
- `./suzatary init` on a new box finds the app's own `secretspec.toml` and `secretspec`; it stopped with "the secret store has no spec file".
- A deploy from 2.2.36 no longer goes back at journey 6, which now drives the old Todos list as well as the new one.
- **A notice fades with its words in it.** When a notice ended, or the line "N new" went, its box was emptied at once and the empty outline faded alone.

## [2.2.38] - 2026-12-26

- Completes `conversationaway`: A conversation that isn't on your device says so when you're offline
- Completes `livescenenonumber`: The check before a release opens any todo, also one with no number

### Changed
- The pages and the worker in the tab read each form of an answer, a time or a list of names in one place.
- "Tomorrow" on a todo's page is the day after today, also when the page stayed open past midnight.

### Fixed
- A conversation that this device does not hold now says so while the box is out of reach, in place of a loading picture that never ends. An open conversation that lacks the words of a line asks for them when the box is back.
- The browser tests of a deploy pass on a todo with no number, and against a previous release that draws the list as this one does.

## [2.2.37] - 2026-12-26

- Completes `askedbefore`: Triage doesn't ask again about something you already answered
- Completes `filesavesonphone`: You can save a file from a conversation on your phone
- Completes `redbuildnotkept`: A broken build is never reused by the tests
- Completes `noanswerisnotno`: A card that got no answer asks again when the box is back
- Completes `phonefindsbox`: The app tells you why your phone can't find your box
- Completes `failingsourcedeclared`: The box warns about a source only while you still have it
- Completes `todosfirst`: The Todos page starts with what to do next
- Completes `emailaspdf`: The secretary gives you an email as a page you can print
- Completes `questionafterrewrite`: A question you asked offline is still sent after the box rewrote its store
- Completes `onenumberstays`: A goal keeps one number while you read it
- Completes `pilebuttonwidth`: What you settled today reads like the rest of the list, and its button stays still

### Added
- The daily sweep puts away a card that a later mail says is over: a cancelled plan, a moved
  appointment, a call that already happened. Only a mail in the card's own thread,
  or from someone it wrote to, copied or invited, counts. The card says which mail closed it and
  keeps its text.
- The secretary can give you an email as a PDF on Letter paper. The conversation holds the file, and
  you open it with a tap to save or print it.

### Changed
- Triage does not offer to ignore a sender you have written to, and does not ask again about a sender you said no to.
- Triage asks about a repeated failure once for each run of failing: after a no, it asks again only when the thing was mended and fails again.
- The note on CI says how the public Android app is built and signed.
- A sign-in card, a mail connection and `suzatary plugin compare` find an account by its address in any letter case.
- The tests of the cards compile again.
- The note on the daily sweep says that it may end a standing card when a later mail says the thing is over, and what a card it files rests on.
- The app is built on Prosopon 05a68c83. Its colours, typefaces, corners and spacing come from the
  library's look, which the app writes once.
- A page tells a refused write from an answer that did not come, and says which it was.
- The More sheet slides away when it closes.
- Enter in a date field no longer sends the date: the button beside it does.
- A page that opens on the copy the device kept no longer says "N new" when its first current list lands.
- A key press shows what the key does at once, and lets in no change made elsewhere that waits.
- The types and the decoders of what the core answers in the tab are printed from their Rust declarations, as the routes' already were. No page changes.
- The web app writes eight of its small rules once each: bytes as hex, a digest, the device's key, when to ask again, whether two values are equal, a read kept until it fails, the channel between tabs, and a burst told once. No page changes.
- "Settled today" reads like the other lists, on Todos and the Inbox: the title first, then when it was done, with Undo at the end of the row where there is a way back.
- Todos shows what to do next. Its actions stand in one list, the most urgent first, and each says
  what it does for the goal it serves: "The kitchen works 55 → 80%". The checkbox at the left
  completes it.
- An action past its deadline stands in its own list above the others. It has no checkbox: open it
  and say what happened, with Done and its day, Not done, or New date.
- An action that waits on another open todo stands under "Waiting", and the todo it waits on says
  "Lets you: …".
- "How things stand", under the actions, shows each group, its situations and their level. You set a
  goal's own level there.
- The Edit sheet asks what a todo does for its goals: each goal's level once it is done and, with a
  deadline, its level if it is missed. The todo's own percent and the two sliders of a repeating todo
  are gone.
- Search on Todos opens from the magnifier and covers every todo. The groupings and the filter chips
  are gone.

### Fixed
- A reference in the secretary's answer is a link that reads as the name of the card, the todo or the mail, in the sentence itself. A todo or a mail that the device does not hold keeps its text form, still a link. The list of links under an answer is gone.
- The Android app asks your box at each launch which Firebase project sends its notifications. It asked only when it was paired, so a phone paired before `[notify] fcm_sender` was set got no notifications until it was paired again.
- An opened todo keeps every part as you folded it. The page kept three of them, and a fourth did not move.
- The Inbox, the conversations and an opened todo move to the next day at midnight. A page that stayed open kept yesterday's "today". A phone that slept over midnight moves as you open it again.
- The Mail page offers "Load more" only where there is older mail to ask for. After a mail without a date it loaded the newest mail again. A refusal stays drawn when the newest mail is read again.
- Enter in an empty pairing code does nothing, like the button beside it.
- A sign-in link that is past its time does not open. Another person who opens it does not change where your sign-in ends.
- After the box's store was rewritten, a device opens nothing with the keys of a line the box no longer holds, and shows none of its words.
- After the box's store was rewritten, a device no longer keeps the old form of what you wrote on it and the box took, nor says it was left out.
- The line above a page speaks only of what you can act on or must know, in plain words. The names of what a device left out are in Settings, under "This device".
- A file or a number that the secretary's answer names now opens with a tap. Before, the answer
  showed its raw name, and Copy gave it.
- A tap on a file that the box refuses to open now says why. Before, nothing happened.
- The warning about sources that keep failing, the rows kept for them and the settings page speak only of what the instance declares now. A removed account or a revoked device closes its row.
- In the Android app, a file from a conversation can be saved: the app opens the save dialog of the phone, and the page says "Saved." only after the app has written the file. An app installed before this needs an update, and the page says so. In a browser the page says that the file was handed to the browser.
- A goal keeps one number on its page while its whole percent holds: the top and "Why this number" agree, and the explanation is no longer called old because the list rounds.
- When the Android app cannot find your box, it now also says to check that Tailscale lets the app through, for a phone where only chosen apps use Tailscale.
- A question asked while the box was out of reach is sent and answered when the box comes back with its stores rewritten, instead of sometimes standing as "Not taken yet".
- A card dismissed just as the box's rewritten stores arrive is sent, instead of standing as "waiting for the box" for good.
- A conversation shows the newest answer after a rewrite, also when the box now counts fewer turns than the page did.
- A password, key or link typed into a card is forgotten by the tab once it is sent. Before, the tab kept it in memory until it was closed. The one value still kept is a plugin's, such as a calendar's link in Settings, while its card is open, so that allowing its address sends it again; it is forgotten when the card asks no more, or when the page goes off screen or is closed.
- That button no longer moves or changes its word when the box takes what you did. On the Inbox, a card that can no longer be taken back keeps the button's place empty.
- What you write in Setup reaches the secretary and is answered. Before, the box refused it once it had written many notes of its own there. If yours was refused, its words are back in the box you write in, or beside a Copy button when that box already holds something: send them again.
- When sixteen of your lines already wait for an answer in one conversation, the next one stays on your device and is sent by itself after they are answered. Before, it was refused for good.
- The secretary reads the newest of the box's notes before your question, and not every note ever written in the conversation.
- A device that is still getting its data no longer says that a list could not be read. The sync mark says what is still to come.
- On a phone a todo opens alone, never in half the screen under the list.
- A second press on Save in the Edit sheet no longer sends the change twice.

## [2.2.36] - 2026-12-25

- Completes `draftkeeps`: A new draft keeps what you asked for in the first message

### Added
- A card closes on its own once something later has settled it. An email or forward card closes
  when you have since written to one of its recipients in a thread the card names, and a calendar
  card when the calendar already holds a meeting with the same start and title. The card says which
  mail or meeting closed it, and its text stays readable.

### Fixed
- A later draft of a letter can keep the form you asked for. While a draft is open, each call in
  its conversation repeats your own words, from the request that filed its first version up to the
  newest one, after a long conversation has left them behind.
- The secretary can name a draft you refused as the one its corrected draft replaces.

## [2.2.35] - 2026-12-25

### Fixed
- The Inbox opens sooner on a device that holds nothing, where the todos are many. The Todos page,
  which stays open behind it, walked its whole list once for each of its rows, on each reading.
  A page asks for all the rendered text it places in one question, and no longer in one for each todo.

## [2.2.34] - 2026-12-25

- Completes `wantedorder`: The order in which a page asks for missing objects is written once
- Completes `admitbeforecut`: A release is not cut when one of your plugins will not load with it
- Completes `notyetpriced`: A todo never says unpriced while its price is still being read
- Completes `onelevelshown`: A goal shows the same number at the top and in its explanation

### Changed
- A release is not cut when a plugin that your instance pins will not load with it. The release asks
  the new app before it gives a version number, and it asks you to wait when the binary cache does not
  have that app yet.
- A deploy asks its quick questions first, so a refused store or plugin stops it as soon as the
  builds are fetched.
- The server orders a pull with the Prodrome's own `wanted_first`; the order of the pieces is unchanged.

### Fixed
- A todo you open no longer says "unpriced" for the second or two before its price is read. It says nothing until then, and a done todo shows no price at all. The links at the foot of the page follow the same rule.
- The number at the top of a goal is now the number that "Why this number" explains. If the number has changed since, the page shows the explanation's date and asks for a new one.

## [2.2.33] - 2026-12-25

- Completes `refusalgrowsold`: A refused card doesn't tell you trying again will fail when it won't
- Completes `draftsnotcounted`: The gate's numbers count only whole gates

### Added
- There is a public Android app, the same for everybody. It asks for your box when you first open
  it. The README's "On your phone" says how to get it and keep it new.

### Changed
- When the app cannot open your box for the first time, it says what to do next. It asks about
  notifications only after it has a box.
- A goal's page names its parts by their titles, each a link, in the order of how much they count. It says "counts less than" in words, and shows no weight, no strictness and no id.
- "Why this number" says that the lowest part pulls the hardest. It no longer names the revision of the spec, which History holds.
- The page of a todo says which goals it helps in plain words, and draws no "situation" or "todo" chip, because the look already says it.
- The cards that propose a change, the forms and the digests use the same plain words.
- The secretary, the triage agent and the coding sessions read one rule on how to write a new todo or goal.

### Fixed
- The measuring job counts whole gates alone. The short run of a draft pull request no longer counts as a fast green gate, and no longer turns a later red into one that no change made. Runs that started before the gate marked them are still counted, until they leave the measured window.
- An Android app with a package name of its own now names that package to receive push.
- A todo whose words are still being compiled shows them as they were written and says nothing about it. The sentence that they could not be drawn now stands for a real failure only.
- A refused card gives its reason and makes no forecast about another try, because a later version may have removed the cause.

## [2.2.32] - 2026-12-25

- Completes `decisionstrue`: The recorded decisions say what's true today
- Completes `erasedfilegone`: When you erase a message, the file you sent with it is gone too

### Added
- `suzatary secretary migrate-files` names the files whose every message was erased before this release, and deletes them with `--apply`. Run it once, right after the deploy: until then, erasing a message sent before this release keeps its file. It also names the erased files it keeps, because nothing shows that they were sent since they were last picked.
- When only a page behind your sign-in has the answer, the secretary looks in your mail, files and calendar first, and then asks once for a screenshot or a PDF of that page. It never asks for a password or a code, and it never gives a link to the page.

### Removed
- This repository no longer has a workflow that builds and signs an Android app. Your user
  repository does that, with your own key.

### Fixed
- `scripts/train.sh core-settings` leaves the check on Debian and Fedora on; it turned it off.
- Erasing a message now also deletes the file that was sent with it, and the copy that the secretary read, unless the secretary also read the same file from Drive. A file that another message or an earlier attempt still holds stays until that is erased too, and a file picked again after it was sent stays until it is sent and that message is erased. If two pages picked the same file, and one of them sent and erased it, the other asks for the file again. The question before an erasure now also names these files, a file kept private in Drive, and the answers and remembered facts that repeat the words.
- An email card whose attached file was erased sends nothing and says why.
- When the sign-in that reads a mail account ends, the Inbox now has a card to sign in again at the next
  sync, and Settings says that the sign-in ended. Before, the account failed with the provider's
  answer and, a week later, the only card offered to disconnect it.

## [2.2.31] - 2026-12-25

- Completes `newbuildlands`: Reload always brings you the new version

### Fixed
- After a release, a pull request with no changelog entry of its own no longer fails the merge gate because the changelog folder is gone.
- Reload brings the version the box serves when you press it. The browser could drop the new version's
  turn to take over when the page asked for something at the same moment, and the old one stayed in charge
  of the page. And when two versions came one after the other, Reload went looking for the first, which was
  gone, and opened the old one. A device gets this mend with the first reload after it is on this version.

## [2.2.30] - 2026-12-24

### Fixed
- An answered card in the Inbox no longer drops out of "Settled today" for a moment, or jumps back into the list, while the box's answer is still arriving.

## [2.2.29] - 2026-12-24

- Completes `foldonce`: The list is only worked out again when something in it changed

### Changed
- When you move the deadline of a todo, the app now reads the new one: after it passes, the todo is
  missed and stands at 100%, at the end of the list. Before, a todo whose deadline was moved was
  never missed and stayed near the top. If you can still do it, give it a new deadline. Percentages
  before the deadline can move a little too, because a plan looks at the days ahead.
- A missed todo that has no percentage of its own no longer raises the percentage of its goal.

### Fixed
- A page at rest reads the todos again only when a percentage changes. Before, in a list with goals
  it read all of them again and again while nothing moved.
- An answered item at the foot of Todos and Inbox keeps one height while it waits, while it is on its
  way and once taken, so the rows under it no longer move when Undo goes. Undo and Reopen stand on the
  head line.

## [2.2.28] - 2026-12-24

- Completes `joindraws`: Joining two copies of a store never stops its push
- Completes `stillpage`: The page never moves while you're reading it
- Completes `besidebuttonwait`: The picture check presses the Secretary button only once it is there

### Changed
- `scripts/train.sh` refuses a verb it does not have with its usage and status 64, before it builds
  the tool.
- `scripts/deploy.sh <rev>` takes a commit of this repository alone. It no longer looks for a
  commit that names the rev in a `Source:` trailer, so a rollback to a commit from before core was
  its own source names core's commit id.
- What a write descends from, the order of a log's records and the parts of its summaries are read
  with the Prodrome's own walks. The walks written here by hand are gone, and no page, command or
  stored byte changes.
- The documents say what is true today. The finished plans and audits are gone from `docs/`; what
  they decided and is still in force stands in the document that owns the subject.
- A draft pull request runs only the gate's `checks`, `guards` and `test` lanes. The whole gate
  runs when the pull request is marked ready for review.
- An answer that is kept in memory is kept by one piece of code, named by what it was computed
  from, so an old answer is never given for something new. Nothing you see or keep changes.
- A search of older mail no longer answers `too_large`.
  The number was always 0, so the secretary reads one field fewer.
- An act that a card holds is stored through one derived form, in place of four hand-written copies.
  Every stored line is the same as before, and a new act can no longer be written that does not read
  back.
- "If you do it" on a todo past its deadline is now the level that the goal would have if the todo
  was done at its deadline. "If you don't, by" a day shows only where a link states the level of a
  missed deadline; a todo whose deadline is in its function alone shows "Due" and the day.
- The price of a todo that goes on a loop of references later in the plan now reads that loop, and a
  todo whose checklist was taken away reads no value in place of the value of its first items.
- An error while a verb writes a chain says whether it was reading the chain or taking the
  chain's write lock.
- The code that runs a plugin, signs in for it and reads what it may reach is written once for the
  three kinds of plugin. Nothing that you see changes.
- A reading that would move what is on the screen waits behind one standing "N updates" line with Show, and the page stays still until it is pressed; a person's own steps are never held.
- `suzatary todos open` says what each todo does for the goals it serves, as `todo show` does:
  `The household papers are filed 45 → 90%`, with the todo's deadline and, where one is ahead,
  the level the goal reaches if it passes (`45 → 90%, 10% if missed`). It printed the gain as a
  number per thousand, which read `+0‰` for most rows. The order of the rows is the same, and
  `--json` still holds the price that a program sorts by.
- `GET …/prices` carries the same levels for each open todo.

### Removed
- `scripts/bench.sh`, a timing loop that nothing called.
- The workflows `quick.yml` and `gate-passes.yml`, and the gate's start on a push to a `gate/`
  branch. Nothing makes such a branch now: `gate-passes.yml` last kept a pass on 1 December, and
  `quick.yml` never ran here.
- `scripts/public-source.sh` and `scripts/public-changelog.md`, from the time when core was made
  from a private repository.
- `suzatary secretary owed --compare`. It compared two readings of the conversations before one
  deploy, and that deploy is done.
- The box's own IMAP pull, which no command ran.
  `mbsync` and the mail plugins bring the mail, as before.
- The box's own Google calendar listing and naming, which the calendar plugin replaced.

### Fixed
- `scripts/roadmap-push.sh` makes one commit when it joins origin's commits, with the pictures
  drawn from the joined store. Git could merge the two pictures as text and commit them, and the
  public scan then refused the push.
- The gate's leak check reads the changelog that core publishes. It read a template in its place.
- The gallery's scene of a notice beside the secretary waits for the header's Secretary button
  before it presses it, so a slow page no longer fails the browser tests.
- The secretary beside a todo no longer closes when a new line of the conversation reaches the device before its
  words do, as after a lost connection.
- The browser scene for a reload with a leftover refusal now reloads the page, and fails if a notice
  stands after it.
- What the box does with your own tap is drawn at once: a calendar link you store no longer leaves its line waiting behind "1 update".
- Inbox cards of equal price stand in the order they were asked, so a newer card never comes in above an older one.
- The leak guard takes a sealed slot as ciphertext only in the four fixture directories that hold
  sealed text. It used to take one in any file, so any bytes padded to the right length passed both
  checks wherever they stood. A public todo that quotes a slot is refused too.

## [2.2.27] - 2026-12-24

### Changed
- A lock on a file is taken and let go by one piece of code, and so is a store's hold between
  the threads of one process. Nothing you see or keep changes.
- The page of a todo names each goal that the todo serves by its title, with a link. It says where the goal is now, where it goes if you do the todo, and where it goes if you don't, with the day. When the last day is less than fifteen days ahead, a small curve shows both.

### Removed
- `suzatary todos migrate-work`. It ran once for each store in the release before.
- `suzatary prodrome readings`. It compared the readings of two versions of the Prodrome for
  one change of the pin, which has landed.
- The table of capabilities in `suzatary doctor`. It said that the binary has no `Whois`,
  `Notify` or `Render`, which it has.

### Fixed
- A deploy no longer stops at the leak check when the deployed program is older than a name that the check script passes to it.
- An "Always allow" rule for one part of a site no longer lets through an address that climbs out
  of that part, such as `site/path/../other`. The secretary asks you for such a page instead.
- A device now reads a chain under the policy of the last answer it heard. When the
  box believed an actor again, or named another root key, and nothing else in
  the chain had changed, the device kept the earlier policy until the chain's
  next object.

## [2.2.26] - 2026-12-24

- Completes `foldstays`: A todo's page keeps showing what doing it gains

### Changed
- A refused encoded file is told how it is admitted today: a line of
  `scripts/public-admitted.sha256`, committed, which the maintainer reads in the pull request.
  The words named a verb that no longer exists.
- A post to a chain and a post to a store are read, ordered and checked by the
  same code. The check that looks for faults in a post now reads the history
  that the box already holds, and no longer builds a second copy of it.
- The secretary's daily look at the open list now reads the whole list.
  When two todos ask for the same thing, one card closes one of them, names the other and moves
  over what only the closed one said.
  When the event a todo names is over, one card closes that todo.
  A card you say no to does not come back until one of its todos says something new.

### Removed
- `scripts/train.sh live` and `admit`, and `core-settings --queue`: the poller of a merge queue that
  core never turned on. The live half runs before a deploy and every night, as before.

### Fixed
- A night whose live half gives no verdict says so. It used to report the verdict of an earlier
  night on the same commit, even one judged when the owner's stores held other data.
- A question whose words are erased still opens its own round.
  The conversation about a thing keeps the round of an erased question that named it, and no longer
  joins that round to the one before.
  A brief ends where the next question begins, also when that question's words are erased.
- A topic the owner adds stays the owner's when the secretary suggested the same one at the same time
  on another device. It could show as only a suggestion.
- A card that asks for a plugin's sign-in reads back from the inbox.
  Its act was left out of the list of acts the inbox reads, so after a restart the card was gone
  and the inbox took no new card or answer.
- `suzatary mail idle` watches only the accounts whose plugin table has a grant for IMAP.
  A Gmail account was watched too: its session failed and was tried again for ever, and
  `suzatary doctor` listed it as watched.
- `suzatary secretary review` says how many cards stay open when an earlier review of the day
  held them all. It said that no card was open.
- A tap that changes `instance.toml` keeps the file's mode. It made a private file readable to
  every user of the box.
- A deleted secret is shown as missing at once. A page that asked for the secret just before the
  delete could keep the old answer, and the settings page then said that the secret was still set.
- A todo page keeps the box's newer rows while this device's older copy of the store catches up. The older copy used to replace them for a moment, so a todo the device had not heard of yet said "unpriced" until the copy arrived.
- The gallery draws the page of a todo that has only effects before its test store has a second goal at the top. With two such goals nothing is ranked, so the picture never came and every gate was red.

## [2.2.25] - 2026-12-23

- Completes `readingallstores`: The Inbox and your conversations know which of your changes they already have
- Completes `whylevel`: "Why this number" explains the number you see

### Changed
- A notice now stands above an open sheet, so a refusal can be read while the sheet is open.
  An open sheet is lower by the room of that notice, and the add sheet's button stays at its foot
  while the form scrolls.
  The bar, the docked handle, the composers and the notice at the foot of a page are placed by
  one rule of the page library.

### Fixed
- A reading of the Inbox or of a conversation now says which of your own writes it holds, as a
  todo reading does. An answer you give in the Inbox and a line you send to the Secretary are no
  longer taken for news from somewhere else.
- A todo that has no level of its own shows no "Fulfillment, 30 days" box. The box showed the loading picture and never ended.
- The page of such a todo no longer says that it is priced by a spec.
- A card that was read while the box was away, as during a deploy, is read again when the box is back, and has its buttons with no reload. Until then it says "the box could not be reached" and never the browser's own words.
- "Why this number" on a todo's page now states the number the page shows. Where the plan
  levels a todo, the section says what it was judged at and when, then each finished todo that
  moved the level since. It explained the todo's own term, so it could show 30% under a header
  that read 70%.

## [2.2.24] - 2026-12-23

- Completes `goalcurve`: The thirty-day curve of a goal shows the work finished since its last judgment

### Changed
- A pull request's gate runs the timed browser scenes in two lanes, and the gallery's browsers
  share its pictures scene by scene.
- The gate runs the browser scenes again when the server they drive changes.
- The secretary's web search runs through the box's own Claude command. It runs at once until something from outside is in the round, and asks for one tap after that. The settings page shows "Web search" with the reason while it fails.

### Removed
- The search plugin. A `[[plugins]]` table with no `schema` is refused by name: remove that whole table from the instance file.

### Fixed
- The thirty days' curve on a goal's page follows the same level as the number above it: the
  last judgment and the linked work finished after it. It drew the goal's own term, so a goal
  with finished work showed one value and a curve at another.
- A todo that lost its own price to a link can be shown and edited again. Its rationale is printed above its block.
- A list whose goals have no one top now says so above the rows and names the goals, on the
  Todos page and in `suzatary todos open`, which no longer says of those rows that they move no
  situation. The upkeep chain holds a row for such a store while it lasts.

## [2.2.23] - 2026-12-23

- Completes `nonnixosdeploy`: A deployment runs on a Linux that is not NixOS: one binary or a container image with its units, beside the NixOS module
- Completes `coldrounds`: On a new device the Secretary never draws old rounds as the newest, nor says that words are lost before the box has been asked for them
- Completes `linklevels`: Every link says what its goal would read with the todo done, and what it would read if the todo is missed

### Added
- On a Linux that is not NixOS, `nix run <app>#box -- install --system` puts the root parts
  under `/etc`: the certificate's service and weekly timer, port 443's sysctl and the units'
  resource settings. A person there serves on 443 with a certificate that renews itself.
- `./suzatary doctor` says what a box lacks for the units to serve: lingering is off, the port
  the web unit binds is one only root may give, or Tailscale does not answer. Each line says
  what to run.
- The box "What it does for goals…" on a todo's page states what the todo does for its goals: pick a goal, type its level once the todo is done, and with a date also its level if the date is missed.
- `suzatary todo add` takes `--moves` and `--due`, as `todo update` does.
- `suzatary todos migrate-work --chain NAME [--levels FILE]` moves the links that a goal's spec holds to the todos. Run it once for each store. The next release removes it.

### Changed
- A held chain is read once for each version of its store: the todo list and the set of chains
  take the reading that the store already keeps, so the first card of a page takes less work.
- The journeys a deploy runs take less time: a card offering the same acts as one already
  pressed is not pressed again, and one run files both cards over the copy of the stores.
- `suzatary measure` reads GitHub's public API with no token and no reviewer's log. It gets two
  new readings, the share of pull request gates that end within 20 minutes and the number of green
  nights. `reviewer.launch_to_merge` is now `github.first_commit_to_merge` and
  `reviewer.no_send_back` is `github.no_send_back`, which reads the marked comments and the commits
  after them. A rerun that cured a red gate now counts as a flake. The secret
  `SUZATARY_MEASURE_TOKEN` is gone.
- The app is built on the newer Prosopon. The notice at the foot of the screen takes the library's shape and stays above the composer as the composer grows.
- Undo on a finished todo or a sent mail still works after you leave the page, for as long as its notice stands.
- A look at the web, or at a file on Drive, ends with its one tap. The card says "Opened …", "Could not open …" with the reason, or "This site moved to …", and leaves the Inbox.
- The secretary can replace an older request to look with a newer one.
- A todo's link to a goal is stored with the todo, as the part of the goal's shortfall that the todo closes. A person states and reads levels: `--moves +goal=0.7` is the goal's level once the todo is done, and `+goal=0.7/0.4` also its level if the deadline is missed. `suzatary todo show`, the cards and the page print `60 → 70%, 40% if missed`.
- Completing or cancelling a todo writes nothing on its goals. The plan reads the completion, and a group above the goal follows it.
- An edit that sets one goal twice is refused.
- A todo that moves nothing has no price, and its page says "moves no situation".
- `suzatary todos replay --moves` and the measure of what came true compare the level a completion claimed with the next judgment of the goal.
- A page built before this release must reload before it can write.

### Removed
- `suzatary todos migrate-links` and `suzatary todos trial`.
- The likelihood and the cap of a move.
- The moves box on a todo's page. The new form follows in the same release.

### Fixed
- `nix run <app>#box -- install --system` works with a Nix from the distribution's own
  packages, as on Debian and Fedora.
- `uninstall` removes the units' garbage collection roots, so a collection can take the
  application.
- `box` needs the `nix` command alone. On Fedora, whose `nix-daemon` package brings no `nix-env` and no `nix-instantiate`, `install` wrote a broken settings file and stopped.
- On a system with SELinux, as Fedora, `install --system` labels what systemd reads and runs from
  the Nix store. Before, systemd was denied the units, the drop-ins and the sysctl setting.
- `AGENT.md` section 1 gives the install commands for Debian and Fedora.
- The certificate's job no longer changes, as root, the owner or mode of a path inside a
  directory the person owns. Root mints into its own directory and the person's account writes
  the two files.
- A deploy that refuses names the command for the system the box runs: `nixos-rebuild switch`
  on NixOS, `box -- install` on another Linux.
- The setup text covers NixOS and another Linux with Nix. It says to set `web.tlsDomain` in
  `box.nix`, to give git a name before the first commit, and how to check that flakes are on.
- On a device that holds nothing yet, the Secretary no longer draws old rounds as the newest, and
  no longer says that words are lost while they are still on the way. It keeps the skeleton until it
  can show the newest rounds.
- Editing the words of a todo or a goal no longer changes its number. A level set by itself used to
  go back to an older one, and a goal could lose its links, when a paragraph was added after it.
- Confirming a todo keeps the number it has, and judges it again only where the agent wrote that
  number.
- A todo's history shows a changed priority only where the priority changed.
- A new subtodo joins its group as one more member. The group used to be replaced by a mean of its
  old self and the new todo, so its members lost their offsets and the groups under it their parent.
- A web page that redirects within its own site is opened. A redirect to another site names the new address, and the owner is asked for it.

## [2.2.22] - 2026-12-23

### Added
- On a Linux that is not NixOS, `nix run <app>#box -- install` installs and updates the user
  units, `rollback` returns to the units before and `uninstall` removes them. It prints the
  `sudo` lines that only the person may run.

### Changed
- Opening a page again does a little less work: holding fetched text no longer compares the whole
  store before and after, and a store is asked once, not twice, for what it lacks.

## [2.2.21] - 2026-12-23

- Completes `pinone`: One command moves the pin of a library, and core keeps no list of a library's exports
- Completes `pinchecksnapshot`: The live gate reads one consistent snapshot of each store for its pin check
- Completes `tabletters`: The tab bar shows its words whole: the feet of y and g are not cut

### Changed
- The box's user units are written once, as data (`nix/units.nix`). The NixOS module prints them,
  and `lib.<system>.units` in the flake builds them for a Linux that is not NixOS.
- A `services.suzatary` user, path or checkout may no longer hold `%`, a quote, a backslash, a
  control character or an outer space, which a unit file reads as syntax.
- To override a Suzatary unit, set `services.suzatary.units`, not `systemd.user.services`.
- Before you deploy this version, point the NixOS configuration's `suzatary` input at it (or a
  later one) and run `nixos-rebuild switch`. A deploy before the rebuild leaves the web app
  refusing to start, because the unit's PATH has no `tailscale` yet.
- The journeys print each step's name and time, and journey 2 no longer waits for the last card's
  notice to leave before it dismisses the next card.
- `scripts/pin.sh <library> <rev>` moves a library's pin: every file that holds the revision, what
  `flake.lock` says of it, and `app/Cargo.lock`. It works where Nix cannot download the source.
- The repository keeps no list of a library's exports: `docs/libraries.md` and its gate step are
  gone, and AGENTS.md names the command that prints a library's catalogue.

### Fixed
- `suzatary verify --pins` and `suzatary prodrome record --pins` take the heads, the pin claims and
  the priced count from one reading of each chain, so a write that lands during the check no longer
  fails it with a head "that is no object it reads".
- The bar at the foot of the page shows its words whole: the feet of "y" and "g" in Secretary and Briefing are no longer cut.

## [2.2.20] - 2026-12-22

- Completes `mergescan`: The pull request scan reads a merge of master as what the merge adds
- Completes `journeyfolded`: The scenes' open accepts a Todos page whose groups are all folded, so a deploy is not refused for it

### Fixed
- A deploy no longer fails when every group of the Todos list is folded: the check that opens the page accepts a folded group as drawn.
- The check of a pull request before a merge no longer refuses a file that the branch only took from master when it merged master in.

## [2.2.19] - 2026-12-22

### Changed
- The About page is a page of reads: its two readings are questions and its view is a function of their answers. Its loading, behind and refused standings are drawn by one shared frame, and the title and claims stand from the start.
- A sheet's header has a cross, and its title is in ink; the phone's column is 2px wider.
- The library's colour tokens are linked before the app's own, so its fields keep their sans face, background and border, and its switch its thumb.

## [2.2.18] - 2026-12-22

- Completes `proposalfoldflake`: The Inbox scene "shots: phone, light" passes every time: find why the proposal details fold does not answer its tap within 4 s on some runs and fix the cause, without a longer timeout

### Changed
- Every answer of the box to a read now says which of the tab's own writes it already contains, so a page can tell the answer to what you just did from news made elsewhere. Nothing looks different yet: the change that keeps a page still while you read it uses this next.

### Fixed
- The screenshot run of the Inbox's send card closes the card it opened, so the
  phone lanes of the gate no longer fail on some runs.

## [2.2.17] - 2026-12-22

### Changed
- A stalled mail account or device files its row at once; no card asks first.

### Fixed
- A row the box opens about its own state (a red nightly gate, a stalled mail account or device, a level it could not set, a sent event the calendar does not hold, a refused public push) now closes when that state is mended, and the same row reopens if it breaks again. A calendar row that was closed stays closed.
- Setting the level of a goal keeps the todos linked to it. The page, `suzatary situation set`, the secretary and the daily measuring job change only the judged level.
- A goal that is a mean of other goals or of subtodos, with no judged level, refuses a level and names its parts.

## [2.2.16] - 2026-12-21

### Changed
- The interface libraries move to their latest revisions; the pages' buttons, toggles, choices and fields are drawn by the library's new functions.

## [2.2.15] - 2026-12-21

### Fixed
- A fold you close on the Inbox, a conversation or a todo right after it opens is no longer opened again by the saved places arriving late.

## [2.2.14] - 2026-12-21

### Fixed
- A store with no effects in force, such as one migrated by `todos migrate-links`, prices every open todo in the app, in `todos open`, `todos replay` and on every page, as the Prodrome's own list does. A linked todo no longer reads "Moves no situation"; a store that still holds effects reads as before.

## [2.2.13] - 2026-12-21

### Added
- `suzatary todo update <id> --percent N --rationale "…"` writes a todo's own percent in one signed write, so a migrated chain that holds a signing key can price a todo. A todo with a deadline keeps it. Its links do not change.

### Fixed
- A long token, such as a 64-character digest, now wraps inside a proposed-change card on the Inbox instead of running past its right edge.

## [2.2.12] - 2026-12-21

- Completes `layerhosts`: Prosopon gets browser hosts for layers, settled marks, focus, stay and toast, and core deletes its copies

### Changed
- The app's sheets, page layers, settled pie marks, stay, focus and notices now run on Prosopon's browser hosts, and the six copies of that machinery are gone. Nothing the person sees changes.

## [2.2.11] - 2026-12-21

### Added
- `suzatary todos migrate-links --drop-costs` removes the cost moves (`AtMost`) of the chain in the same signed write and prints how many, so a chain that holds one can be migrated.

## [2.2.10] - 2026-12-21

### Added
- `suzatary todos migrate-links --chain <name>` replaces the effects of a chain by links in one signed write, so a chain whose actors hold keys takes the migration. It prints counts only and refuses a chain with a cost move.

## [2.2.9] - 2026-12-21

### Changed
- The app builds against one copy of the Prodrome: the Prosopon pin moves to 55818fb, which pins the same Prodrome revision, and the stopgap patch is gone. Nothing a person sees changes.
- `suzatary todo show` prints a todo as text a person reads: its name, state and price, the body and detail of each candidate, what it waits on and its moves. `--json` prints the object it printed before.

## [2.2.8] - 2026-12-21

- Completes `gatereports`: The gate says why a step is red, and a passing fetch failure does not make one
- Completes `formrefusal`: One place for a form's refusal, under its field and cleared on the next edit; Enter submits a one-line field with one action; the conversation's rename gets Cancel
- Completes `tileshost`: Prosopon gets a browser host for its tiles crate, and core deletes its copy (web/src/shell/tiles.ts, placing.ts and the generic drawing in app/pages/src/desk.rs)

### Changed
- A form's refusal is drawn in one place, under its field, and the next edit clears it: the Add sheet, Defer, Save, Level and Moves. A wrong pairing code now shows under the code field instead of in a toast that fades.
- Enter in a one-line field with one action now does it: the reason on a card, a note, the pairing code, the level, the defer date and the new todo's why. Escape still says the words again.
- Renaming a conversation has a Cancel button.
- A red gate job on GitHub names each failed step and its failing lines in the check's annotation and in the job summary, so a reviewer no longer searches the job log. Nothing the person sees in the app changes.
- The desk of pages is drawn by the framework's tiles host instead of the application's own copy. A page drawn alone now stands 6 px in from each side of the window, as it does beside another page, so on a phone a long title may wrap a word earlier.

## [2.2.7] - 2026-12-21

### Changed
- A todo's moves are links, written through the Prodrome's link writer: a move names the situation the todo feeds and carries no level, and dropping the last link leaves the todo's deadline in force and shown. A store that still holds moves with levels is refused a write of moves until it is migrated.

## [2.2.6] - 2026-12-21

- Completes `watchrowswitchflake`: The doneasks scene "a refusal in the watch row moves the account switch" passes every time on gate (e2e-2): find why the account switch top reads 330.7 instead of 400.7 on some runs and fix the cause, without loosening the check

### Fixed
- README and web/README state what master holds: the page framework, the layout, and the painter's path.
- The gate scene for a refused watch cancel no longer fails on some runs: it read the switch before the sync bar and the "asking the box again" line had settled. Nothing the person sees changes.
- An opened row on a device that cannot write now says why it has no Done, with the same line the Add sheet shows, instead of quietly offering fewer buttons.

## [2.2.5] - 2026-12-21

- Completes `gatetime`: The gate's gallery is dealt across runners: scripts/e2e-part.sh deals a finer unit (the gallery's width and theme scenes) by measured seconds, so no e2e lane is bounded by one file

### Changed
- The pull-request gate deals the screenshot gallery across three runners by scene (`phone-light`, `phone-dark`, `middle-wide`) instead of running it whole on one. The numbered e2e parts drop from four to three. Every scene and picture is kept.

## [2.2.4] - 2026-12-21

- Completes `keptreadings`: A chain's kept readings are one immutable value with lazy stretches (docs/design/keptreadings.md): one door hold(&Readings), and Remembered, hold_remembered, the per-chain mutex and the event scan in next are gone

### Changed
- The calendar reads one stored schema, the one with a name for each calendar. Nothing the person sees changes.
- The set of chains reads its next change from each chain's stretch, not from a scan of every event. Nothing the person sees changes.

## [2.2.3] - 2026-12-21

### Changed
- Prosopon is pinned at the revision that derives a reading's cause from the state it was read at. No page names a cause any more; each page's re-read carries an ask, and a prices reading names the heads it read.
- A todo write names the change it sealed, so the page can tell when a reading includes it. A write into another store names nothing yet and is left unrecorded, which reads as not yet answered.

## [2.2.2] - 2026-12-21

### Changed
- The tab keeps each chain's readings as one value made when the chain is held, and no longer copies a chain for every ask. Nothing the person sees changes.

## [2.2.1] - 2026-12-20

### Changed
- The box keeps each chain's readings as one value that does not change, and finds the reading of an instant by the dates of the chain's events. Nothing the person sees changes.

## [2.2.0] - 2026-12-20

### Changed
- The Typst source fields (the add sheet, a todo's edit box and the Typst page) are Prosopon's source field, and the application's own copy of the editor is deleted. A problem's column now counts characters, a source that cannot be read refuses the whole answer, a completion offers only a label and a detail, the hover line begins with the word at the caret, and the notes sit under the preview so typing moves nothing.
- Prosopon is pinned at the revision that holds the source field.

## [2.1.546] - 2026-12-20

### Fixed
- The Inbox no longer reorders its cards just after it is first drawn: a chain the tab has not yet pulled is asked once, for up to a second and a half, before the prices are read, so a card under a press stays where it is.
- The offline reload scene waits until the device holds every line of the conversation before the box goes away, so a reload reads the transcript whole and the kept turn has somewhere to be drawn.

## [2.1.545] - 2026-12-20

- Completes `calendarname`: Each calendar row on the calendar page names its calendar by the name its provider gives, not by a credential's tail and a digest.

### Changed
- A calendar row names its calendar by the provider's name for it, not by the account's folder and a code. A calendar whose name is not stored yet reads as before until its next sync.
- Stored format: the calendar schema gains a `name` field and register, so its content hash moves. Each plugin store at the old schema is emptied and read again by the next sync; no migration runs. Before the deploy, take the counts-only readings of the calendar stores on a scratch copy.
- A bundle that still pins the old schema keeps its own store at that schema and writes no name, so its calendars read as before until the bundle moves its pin.

## [2.1.544] - 2026-12-20

### Changed
- A store with no effects in force is now read as a tree of todos, each priced by its own course, and a store is read with fewer copies, because the Prodrome moved to its own-fulfillment reading.

## [2.1.543] - 2026-12-19

- Completes `testserverstops`: A test's server is a value its test holds: when it drops it stops its listener and its conversation workers and waits out a running round, so nothing writes into a test's directory after the test ended.

### Fixed
- A test's server runs on a runtime its test holds, so the listener and the conversation workers stop and a running round finishes before the test's directory goes, and nothing writes into it afterwards.

## [2.1.542] - 2026-12-19

### Changed
- The secretary's web search asks the plugin that declares a `lookup`, and says web search is not set up when none does. The built-in DuckDuckGo reader is gone.

## [2.1.541] - 2026-12-19

### Changed
- The box no longer keeps each row's next change between folds; measured over rows rewritten 20 and 60 times, it saved under 10 ms on a cold opening of any route.

### Fixed
- The e2e scene that checks the boot pulls no lines starts from a forgotten device, so a late write of the scene before it can no longer land a row it then reads as the boot's own.

## [2.1.540] - 2026-12-19

### Added
- Plugin contract 0.8.1 adds the `lookup` world: a plugin that answers one question with a list of hits, and `plugin check` holds it to a tape. The change only adds, so a plugin built at 0.8.0 loads as before.

## [2.1.539] - 2026-12-19

- Completes `openedrowinview`: A row opened in place brings its Open, Done and Ask buttons fully above the add bar and the tab bar

### Added
- `docs/libraries.md` lists what each pinned Prosopon and Prodrome crate exports, one line per module, and the gate refuses it stale after a pin moves. The gate's summary ends with the source lines without tests, before and after. A law in the pages' tests refuses a raw button or text field where `components` has the piece.

### Fixed
- A row opened in place near the foot of the Todos page at phone width scrolls just far enough that its Open, Done and Ask buttons stand above the add bar and the tab bar; a row already in sight does not move the page.

## [2.1.538] - 2026-12-19

### Fixed
- On the Secretary page at phone width, a message kept while the box is out of reach is no longer drawn under the Offline bar. The bar now sits inside the header, so the page keeps the newest turn clear of both.

## [2.1.537] - 2026-12-19

### Fixed
- The bigstore scene counts a slice frame only when the slice is the task's one step, so a store move heard in the same frame no longer pushes it over the bound.
- A reload while the box is out of reach no longer says the box did not name the login. The device keeps the box's last answer about its login, so the composer stays and writes are kept on the device; a first open with no reach says the box is out of reach.

## [2.1.536] - 2026-12-18

### Changed
- "Reset this copy from the box" is now one name on the todo page and on the left-out line. Both ask first and say how many unsent changes the reset drops. While a reset runs its button is busy, and a second press does nothing. If a reset fails, the page says so. "Use a new key on this device…" also asks first, and its button is busy while the new key is made.

## [2.1.535] - 2026-12-18

### Removed
- The `migrate-stores` command, and the readers of the old stored forms it migrated: the retired inbox acts and their card, the old line shapes, the unkinded opening and the session-file holder. The erase card now names six holders.

## [2.1.534] - 2026-12-18

### Fixed
- The writes scene for Done waits for the page to take the box's answer before it checks that nothing is still on its way.
- The Todos list says "Could not load" with a Retry when the box refuses its first fold, and Retry fetches the fold again and shows the busy state while it waits.

## [2.1.533] - 2026-12-18

### Fixed
- The todo's action line and detail fields in the Edit form, and the add sheet's body field, are now labelled groups, so a screen reader names them. Nothing else on the page is drawn differently.

## [2.1.532] - 2026-12-18

### Changed
- An answer to an Inbox card leaves the open list at your tap and goes into "Settled today". A card is held on your device first: 10 seconds for a mail to someone, 5 seconds for any other answer, and none for Fix. Undo in the pile brings the card back. Nothing has reached the box before the hold ends.
- The hold ends early when you leave the page, so nothing waits where you cannot see it. A held answer survives a reload.
- The two controls in a card's act row are 16 px apart.

## [2.1.531] - 2026-12-18

### Fixed
- `suzatary migrate-stores` keeps one fact of each settled card of an old form: the inbox records that the card was removed. A conversation line that names one now reads as removed. Before, after the run, verify reported each such line as a lost card. The Inbox shows the same cards before and after the run.

## [2.1.530] - 2026-12-18

### Changed
- Done, Cancel and Did it on the Todos list move the row into "Settled today" at the end of the page at your tap. The box's answer later moves nothing you can see. The notice names the todo ("Done: Return the library books · Undo").
- A refused Done brings the row back with the box's words under its title, and is no longer said in a notice. A todo that waits for this device to be trusted shows "on its way" in the pile.
- A press on a control within half a second after a row left the list above it does nothing, so a fast double tap cannot reach the next row.

## [2.1.529] - 2026-12-18

- Completes `toastsolid`: A toast is as opaque as the sheets, and the … and Reply buttons under a turn are each at least 44 px wide and tall

### Fixed
- A notice at the foot of the page is as solid as the sheets, so a row no longer shows through a Done notice.
- The "…" and Reply buttons under a conversation turn are each at least 44 px wide as well as tall.
- A refusal written in a watch row on the Mail page now takes the place of the row's words, so the account switch and the inbox below it stay where they were.

## [2.1.528] - 2026-12-17

- Completes `heldquestionreload`: A question typed offline survives a reload before the phone meets a rewritten store

### Fixed
- A question typed offline is still sent after the tab is reloaded and the box has rewritten its store in between: the device keeps the question beside its record in the own-lines row, as it keeps the answers.

## [2.1.527] - 2026-12-17

### Fixed
- The "Thinking" count of a conversation turn runs from the instant the question was sent, so it keeps its place when the person leaves the page and comes back.
- A stopped answer reads "You stopped the answer" under "You" for the person who stopped it, and names the other person otherwise.

## [2.1.526] - 2026-12-17

### Changed
- The device answers a repeated `List` of one chain version from the reading it already made, so the open chain's rows, notes and next changes are made once per version and not again at each ask.

### Fixed
- A tab first opened on the home page or the mail page now hears the box's answer to an ask it sent, such as a watch's Cancel: it showed "Cancelling…" and "1 not sent yet" after the box had acted.

## [2.1.525] - 2026-12-17

### Changed
- A consent an account gives the box is one `Slot`: a stored lack, the fix card, the vocabulary of stored acts and the settings grants all read it, with no second list of the same consents. Every stored and sent word stays the same.

### Fixed
- A turn you erased no longer stays on "Erasing…" after the box has taken the erase. The page now reads the conversation again when the box answers one of this device's lines, not only when a line comes or goes.

## [2.1.524] - 2026-12-17

### Changed
- A watch, a fact or a summary the box has dealt with no longer draws its Cancel, Forget or Wrong button again while the page catches up. The conversation's "Remembered" receipt reads again at once and shows "forgotten".

## [2.1.523] - 2026-12-17

### Fixed
- After the box rewrites its stores in place, a phone's held writes are written again over the new reading instead of waiting for ever: the answer to a card that stands is sent, a question typed offline is sealed again and performed, and the answer to a card that went is refused on the phone with the box's sentence, once.

## [2.1.522] - 2026-12-17

### Changed
- A fold's `next` stage is cheaper for a todo that was rewritten many times, because the Prodrome now cuts a term to the instants from now on before it looks for the next change.

## [2.1.521] - 2026-12-17

### Fixed
- The todo page draws a todo you edited on this device as the edit. It no longer says "Typst could not draw it" while the box has not drawn the new text yet, and a field you changed in the editor is marked. The parts the page reads from the box (Why this number, What doing it moves, History) say "As of" the time the box's page was read while this device holds a newer change.

## [2.1.520] - 2026-12-17

### Changed
- A group's first rule line, in the todo's detail and the plan, reads in the Prodrome's words, for example `all of flights, hotel (weight 2)`, where it read `all of: flights, hotel ×2`. The notes under a group's heading on the Todos page keep their words. The core no longer keeps a second reading of a group's term: it reads groups, their root and their members from the Prodrome.

### Fixed
- The Inbox and the other pages draw faster when a todo has a long history: the box keeps, for each row, when it next changes, so a page that asks for the same fold again no longer works that out again.

## [2.1.519] - 2026-12-17

### Changed
- A card you answered leaves the Inbox at once, and no toast follows. Only a refusal or a loss speaks, on the card: the box's words, or "Not sent yet" with a button, "Let it go". The mark at the top counts an answer this phone could not write.
- The conversation page and Settings draw a card you answered without its buttons, and "Tapped … at the box" is gone.

## [2.1.518] - 2026-12-17

### Fixed
- A card you dismiss no longer draws an "Ask again" turn when the model has nothing to say about it. You asked nothing, so the page now shows no new turn; when the model does answer, its words show as before.
- Add a subtodo keeps the words already typed in the new-todo sheet, and removing a draft's parent with `×` is kept across a reload.
- Two checklist lines ticked in quick succession both stay ticked.

## [2.1.517] - 2026-12-16

### Added
- `suzatary migrate-stores` moves the inbox and the conversations' lines off their old stored forms. It counts and writes nothing until `--apply`, and it refuses while a retired card stands. `suzatary secretary readings` also prints the settled cards by phase and the trust of the inbox and of the lines, as counts and digests.

### Changed
- An object the box's root attests but no key signs now reads "attested by the box's root", whether it was written before signatures or written again by a migration.

### Fixed
- The left-out line stays open once you open it. A page drawn again before the browser had reported the tap drew the line shut; the line now copies its open state from the drawn line at each draw.
- The tiles scene that hides the secretary no longer fails under load: after a Back it waits for the Hide button to be drawn before it taps it.

## [2.1.516] - 2026-12-16

- Completes `undocard`: An undo card offers only what can work: a restore is filed only when its changes still build, a replaced card is not an undo question, and a permanent refusal offers no Try again

### Added
- A deploy that ends live appends one `<time> live <number>` line to `deploy.log`, beside the roots directory in the state directory, for each pull request merged since the app the lock named before. A rollback and a second deploy of the same release write nothing. A `[[measures]]` entry with `source = "deploy.merge_to_live"` names that file in `deploy_log`.

### Changed
- When the box refuses a Stop, a Regenerate or an Erase for good, the conversation now says so: "The box did not take your Stop: …. Nothing changed at the box." with Dismiss, and the control is offered again. A refused Erase no longer leaves the turn reading "Erasing…" or erased while the box keeps the words.
- On the conversation page, Escape and ↑ in the box do something only where there is a round to stop or a question to edit.
- On the secretary stream page, a question you send says "Sending…" on its round until the box has it, and one the box refuses for good comes back into the box, as it does in a conversation.
- An "Undo a withdrawal" card now shows the changes it would apply, in the same rows as every change card, and one plain sentence on why the triage card was withdrawn. The brief offers one only while those changes still build against the chain, and never for a triage card the secretary withdrew because a later card asks the same. When a standing undo card's changes stop building, it shows why and offers only Dismiss and Reply.
- A tap the box refuses because of what the card holds (a change that no longer builds, a message the corpus no longer holds, a held value that cannot be filled) now reads "Trying again would be refused the same way" and offers no Try again. Try again stays for a failure of the box's own.

## [2.1.515] - 2026-12-16

### Added
- `suzatary todos trial` gains three read-only readings, for the planning model's registered predictions. `--jitter <spread> --draws <n> --seed <u64>` moves each situation's level by a uniform draw and prints, for today's reading and the links reading, in how many draws the first row stays first and how many of the top ten stay in it. `--against <file>` prints how many pairs of a reader's ten ids each reading, and the order by date filed, puts in the reader's order. The counts line now ends with the numbers a person types to write the open todos under each model. Nothing prints a title or an id.

### Changed
- The box keeps a todo chain's rows and the words its todos hold for every instant between two events of the chain, as it keeps the reading, and prices the kept rows again at the instant asked. On a store of 2000 todos with 20 rewrites each, the home page draws in 2.9 s instead of 4.2 s, and with 60 rewrites each in 4.9 s instead of 9.7 s; the box's fold spends 0.1 s in rows instead of 1.5 s.

### Fixed
- The browser gallery's phone scene no longer waits out toasts and tap holds to take its pictures, so it runs in about 100 s instead of 176 s, and a scene that runs past its time stops between two pictures instead of running on beside the next scene.

## [2.1.514] - 2026-12-16

### Changed
- The box answers a todo chain's fold without reading the chain again: a reading is kept for every instant between two events of the chain, so a request at the time now reuses it. On a store of 2000 todos with 20 rewrites each, the Inbox draws in 1.1 s instead of 15.8 s.

## [2.1.513] - 2026-12-16

### Added
- `suzatary todos trial --chain <name>` reads one store twice, by today's prices and by the links of the chores plan, and prints counts of how the two lists differ. It writes nothing and prints no title or id.

### Changed
- A plugin tape that states a lost answer now passes the trial law `replays`; only a request the tape does not hold breaks it.

## [2.1.512] - 2026-12-16

### Changed
- A todo offers the same acts on every page: the list's panel, the todo's page, a message's card and the Typst list all draw Done (Did it, for a todo that repeats), Cancel, Reopen and Confirm by one rule, and a todo that no longer takes an act says so when you press it. The list's panel gained Cancel. An Undo or a Redo now says what it undid, such as "undid completion".

### Fixed
- An act taken while the box is out of reach, on a chain that still lacks some of its content, is refused in words that say nothing was recorded.

## [2.1.511] - 2026-12-16

### Changed
- On a conversation, Stop now reads "Stopping…" at once and takes no second press. Regenerate, Edit question and Stop leave while a line of yours is still on its way to the box, and the question says "Sending…" meanwhile. An answer you erase reads "Erasing…" from the press until it reads erased, and also while the box has not heard the erase yet, instead of reading as erased. A refused Stop or Erase brings the control back with the toast.
- The deploy's core journeys now wait 480 s instead of 300 s, and a run the bound cuts says `journeys-live: out of time after <n>s, <k> journeys green, 0 failed` instead of a red line. The journey that presses every act of every card takes half the time, since each press after a card's first is watched until the page settles.
- A plugin tape can say the network lost one answer, with `lost = true` in place of a `status` and a `body`. The plugin then sees the `lost` refusal, as it does for an answer past the host's size cap.

### Fixed
- The add sheet and the other sheets of the app hide the page under them, so the list no longer shows through the field, the hint and the chips.

## [2.1.510] - 2026-12-16

### Changed
- The Inbox loads faster on a large store: a device's standing in a chain is read from the chain's one shared reading, built once for each move of the chain, instead of a new one for every question.

## [2.1.509] - 2026-12-16

### Changed
- A card answer or a request to the box is now kept on the device before any store is read, and spelled into its store afterwards. A store that does not read no longer loses your tap: the answer waits on the device and goes by itself once the store reads again. The "kept unsigned" notices of taps and requests are gone.
- A card that asks for a value fetches its one-time key when the card is drawn, so the tap needs no network. A phone that never reached the box since the card came says so on the card and keeps nothing.
- The device report counts the answers it holds, and the oldest that could not be made, instead of zeros.

## [2.1.508] - 2026-12-16

### Changed
- Mail: the rows "Load more" brought stay when the first page is read again.
- The More sheet has a "Search and commands" row, so a phone can open the palette, whose "Keyboard shortcuts" row opens the shortcuts.
- A palette row and a `g` key move the way a bar tab does: one new history entry only when a new page comes into view.
- A divider steps the same way by tap and by arrow key: round the ends.
- A copy the device refuses says "This device would not copy that…" in place of the browser's own message.
- The shortcut sheet reads on a phone: each key alternative is its own box beside its words, a long list of them wraps between boxes, and the duplicate heading is gone.

### Fixed
- A tall composer no longer sends the page back to the top when it is measured, so a person scrolling toward Send with the keyboard up stays there.

## [2.1.507] - 2026-12-16

### Fixed
- A deploy that carries an instance file now runs the core journeys over the instance it committed, instead of reverting for a copy it had already removed.

## [2.1.506] - 2026-12-16

### Changed
- A group's note on the Todos page, and the history line of a changed weight or offset, name the member by its title instead of its id.
- A control you press for an action is now busy until the action is answered: it takes no second press, and it shows a spinner after 300 ms. The pages no longer keep a list of their own presses in flight, so the buttons of a todo, the todo list, a message, the Settings page and the Inbox cards all wait the same way. A checklist line of a todo now flips when its write is kept, not at the press.

## [2.1.505] - 2026-12-16

### Fixed
- The Prodrome pin moves to 856985e. A device's first write now builds on the prints it was sent and not on their reprint, so one stored object that this build reads differently no longer stops every write from that device. No price and no stored byte changes.

## [2.1.504] - 2026-12-16

### Changed
- A deploy's live journeys also run over a copy of the served stores. A journey files two cards of its own in the copy, taps them, and requires the box to take both. A stored object that reads differently than it did turns the deploy red, which the scratch store of the other journeys could not.
- A card that holds an act the box no longer performs now says so in one plain line, "The box no longer makes this kind of change. Dismiss it.", and offers only Dismiss. It no longer draws as a problem. A card refused for any other reason still draws as a problem.

## [2.1.503] - 2026-12-16

### Changed
- One standing mark in the shell, "3 not sent yet", shows whenever this device holds a write the box has not taken or has refused, in any of its stores: todo changes, card answers, lines, requests to the box and topics. Tapping it lists each item with Open. It replaces the toast about changes on their way.

## [2.1.502] - 2026-12-16

### Added
- A trusted device tells the box what it holds unsent or could not make: on load, two seconds after its counts change, and every fifteen minutes while it holds something. Settings shows a line for each device that holds answers it could not hand over, and the upkeep chain gets a todo when it holds them past a bound (10 minutes for an answer it could not make, 30 for one kept and unsent, none for one the core could not spell).

## [2.1.501] - 2026-12-16

### Fixed
- A tap on an Inbox card reaches the box again. Since the deploy of 14 December, a card the box stored with a todo's old flat or deadline price read back as another object, so a device refused every write to its Inbox. Such an act now reads as a retired act, which prints exactly as stored; a tap on a card that still waits with one is refused in the box's words.
- An older coding line ("fired" before links) keeps its session, link address and time when read, so it prints as stored.
- `suzatary verify` reads every object of every store, prints it again and names each that prints as another object; it prints a count per store. The deploy's preflight runs it with the new build.

## [2.1.500] - 2026-12-16

### Fixed
- In a text such as `a@ 0.b@c.test`, the address `0.b@c.test` was not found, because `0.b` was read as the domain of the spaced `a@ 0.b`. It is found now.

## [2.1.499] - 2026-12-15

### Fixed
- On a phone, the Copy button of each answer block was drawn over the right end of the block's words. It now stands in a row of its own under the block.

## [2.1.498] - 2026-12-15

### Changed
- Every press on a page now answers: Stop, Regenerate, Edit question, Earlier…, a draft's Cancel and the mail list's Load more are drawn only while they can act; Send is disabled while there is nothing to send; both Earlier buttons are dimmed while the older lines are read; Add todo is disabled on a device that may not write.
- A checklist line of a todo is drawn `aria-disabled` while its own tick is on its way.
- The pages scene prints a timeline per route: the wait, the turns and the run of its slowest page question in the worker, the time the box answered requests, the worker thread's late time and the box's load. The worker times each question it answers as `question:<lane>`.

## [2.1.497] - 2026-12-15

### Fixed
- A press on a card's Details, or on a group of the Inbox, now carries the fold it asks for, so a press delivered twice no longer opens the fold and shuts it again.

## [2.1.496] - 2026-12-15

### Fixed
- A question sent in a conversation the device was still pulling left the page empty until the pull ended, so the person saw only the box's short "Thinking" line come and go. The page now draws the sent question at once, marked "Sending…", until the conversation's own window holds it.

## [2.1.495] - 2026-12-15

### Fixed
- A mail-health card in the Inbox is withdrawn at the next briefing once its account syncs again, so the Inbox no longer asks about a failure that has ended.
- A repository of an organisation the token's user belongs to, declared under `[[secretary.repos]]`, is now listed and no longer refused as unknown.

## [2.1.494] - 2026-12-15

- Completes `dismissflake`: The secretary scene "dismissing a proposal drops it from the Inbox and shows the reason" passes every time on gate (e2e-timed): find why its dismiss button does not appear for 32 to 38 s on some runs and fix the cause, without a longer timeout

### Changed
- The e2e fixture generates todos on any chain it serves (`--todos <chain>=<count>`), and `scripts/web-e2e.sh` takes `SUZATARY_E2E_TODOS_UPKEEP`, so the first-load bench can read an Inbox over a second chain of the live size.

### Fixed
- A conversation opened again after another page could keep showing only the person's first turn: a reading that moves to another source now tells its hearers when that source already holds an answer.

## [2.1.493] - 2026-12-15

### Added
- Journey 7, an offline tap that lands once, joins the core journeys that each deploy runs against the new build: a confirm tapped while the box takes no tap is held and moves nothing, lands once when the box answers, and a reload does not send it again.

### Changed
- The e2e scenes that tap a control and then wait for an end state now press through `answered` first, so a press the page answers late fails the scene at the press.

### Fixed
- Closing a todo that moves a situation no longer fails on a store of legacy objects: the reason of each level names the todo by the chain's home genesis, the one `todo show` names it by, and not by a genesis found among the nodes, where a legacy store has none.

## [2.1.492] - 2026-12-15

- Completes `foldkeyheads`: A cold Inbox load asks the box for each chain's fold once: the box's fold names the heads it read, and the tab keys the kept fold by them

### Changed
- A fold answer holds the heads it read in one place, `read`; the separate `heads` field of the folded chain is gone.
- The box now logs each refused post of objects to a chain or a store, once, with its status and its sentence, and each post that had objects refused in its receipt, with their kinds and sentences; no object is logged.

## [2.1.491] - 2026-12-15

- Completes `tilesnoticeflake`: The tiles scene "the notice of a write made from a scrolled list stands in view above the tab bar, with its Undo, and moves no row" passes every time on gate (e2e-timed): find why the row defermewhileaway is gone when the notice appears and fix the cause, without a longer timeout or a retry
- Completes `donelevelname`: Closing a todo in a public store writes the levels it moves: the level's reason names the todo in the public form, so the door takes it

### Added
- Journey 2, a card's every act, joins the core journeys that each deploy runs against the new build: it takes a dismissal and a confirm the box accepts, and presses every act of every card kind while the box takes no tap, so a deploy taps cards for real.

### Changed
- A page that links many mails and conversations asks the box once for their subjects (`GET /api/mail/subjects?of=…`), read from the mail rows, instead of loading each message in full; the Secretary memory page draws its link labels sooner.

### Fixed
- Closing a todo in a public store writes the levels it moves: the reason of each level names the todo by its store's genesis, which a public store takes, and not by the deployment's own name for the store, which its door refused after the close had been written.
- The tiles scene for the notice of a write from a scrolled list waits for the list to drop the done todo, and compares only rows in other groups; it no longer fails when that list is drawn before the notice is read.

## [2.1.490] - 2026-12-15

### Changed
- The refusal box on a todo, the "refused: open it" mark on a list row and the "A change was refused" toast are gone. The line that says what was left out says it instead.

### Fixed
- A write the box refuses now comes back at once: the row is open again, the card is unanswered, the fact is as it was. The left-out line names each refusal once, in the box's words, and offers to let go of it.

## [2.1.489] - 2026-12-15

- Completes `heavylockflake`: The script-guards test merge_gate_two_worktrees_share_the_heavy_lock passes every time: find why a gate sometimes does not run every step ("each gate ran every step") and fix the cause, without a retry

### Added
- The first-load bench (`scripts/web-e2e.sh coldsync`) measures a cold Inbox load with `SUZATARY_COLDSYNC_PAGE=inbox`: its content asks, keeps and the worker time spent keeping content.

### Fixed
- On a phone, with a text field focused, the tab bar and the docked add handle are hidden, so the button that ends a write is never under them: Send in a conversation with no turns yet no longer lands on More. The add sheet's "Add todo" button stays at the sheet's foot while the form scrolls under it, so it is in view with the keyboard up.
- The test of two gates sharing the heavy lock no longer fails now and then: the second gate keeps its passes apart from the first's, so a step of its own is not read as kept.
- The offline browser scene "holding the objects, the same reload folds them here instead" no longer fails by chance: it goes offline once the device holds the content of every object, not only the objects.
- While a reply streams on the Secretary page, a reply the box asks the model again for is no longer drawn. The page drops what it drew of the first reply when the box asks again, so the second reply does not stand after it.

## [2.1.488] - 2026-12-15

### Added
- The push of a public store also carries the objects of a `claims/` store beside it, through the same door-2 scan. Its lock, heads cache and every other file stay on the box.

### Fixed
- The Inbox browser scene "every act of every card kind" no longer fails by chance: it presses a card once the card offers an act, and a question is sent before the page is left.

## [2.1.487] - 2026-12-15

- Completes `livejourneys`: After each deploy, the core journeys run against the deployed binary over a scratch store the run creates and deletes, and a red one rolls back to the previous live revision

### Added
- `suzatary todos gaps [--chain NAME]` lists the situations of each store's objective that may need actions nobody wrote down. Each line is `chain situation pull cover`. The largest pull stands first and, at one pull, the lowest cover. The pull is how much the plan's value rises when the situation rises by 0.2. The cover is the share of that rise that the open actions already claim. A gap has no price and never stands among the actions of `todos open`: it is a prompt to write two or three actions that move the situation.
- A deploy runs the core journeys once the units run the new app: the pinned revision's fixture server, over a scratch store on a loopback port, serves the bundle the units serve, and a phone-sized browser takes each journey. A red journey reverts the deploy and restarts the units onto the previous app; a green run writes `journeys-live: green <n> journeys <s>s`. `SUZATARY_DEPLOY_JOURNEYS` sets the bound (300 seconds) or turns the step off for a rehearsal.

### Changed
- The Inbox asks the box for each chain's fold once on a cold load. The box's answer now names the heads it read, and the tab keeps the fold under those.
- The Prodrome pin moves to 89723a2 (release 0.13.0). Since the old pin the library changes only the gaps reading and its own release notes. No price and no stored byte changes.

## [2.1.486] - 2026-12-15

### Removed
- `suzatary plugin share-client`, the one-time respelling of an auth-code table's client names into its bundle's namespace. The deployment that needed it has run it.

## [2.1.485] - 2026-12-15

### Added
- `suzatary todos replay --moves [--chain <name>] [--after <days>]` checks the moves of each action closed done against the levels its situations held later. A gain (a situation at or above a level) came true when the level written within `--after` days of the close (default 7) is at least that level less 0.05, and a cost (at or below) when it is at most the level plus 0.05. It prints, for each situation and overall, the moves known, came true and unknown, the share that came true, and the mean gap between realized and predicted level, plain and weighted by likelihood, and a Brier number beside the Brier number of always guessing the share. A move whose situation was written no level after the close is unknown, and only an action whose `--after` days have passed by `--at` is read. It prints counts and situation ids only, and writes nothing.
- The measuring job reads a new source, `store.moves_come_true`: the share of the moves read in the declared `window_days` that came true. Its declaration names no repository and no log.

### Fixed
- A tab whose chain still waited for objects could throw "null pointer passed to rust" on its next reading: the cached reading was freed before its successor was made, and freed again when that failed. A reading is now freed only once its successor exists.

## [2.1.484] - 2026-12-15

### Fixed
- On the Todos page, a todo that moves a situation stands under that situation even when the box sends no price for it. Before, it stood under "Moves no situation".

## [2.1.483] - 2026-12-15

- Completes `rawcalltext`: The secretary page never draws a model's tool call as raw text

### Added
- The user repository template builds its owner's Android app. With `profile/apk.toml` committed, its flake has the output `packages.<system>.apk`, and `.github/workflows/apk.yml` builds it on a `v*` tag, signs it with the repository's own Actions secrets `ANDROID_KEYSTORE_B64` and `ANDROID_KEYSTORE_PASSWORD`, and attaches it to the tag's release. The app's flake gains the signing app `apk-sign-secrets` for that workflow.

### Changed
- A page load asks the box for a chain's fold once for each state of the heads the tab has heard, not once for each reader of it; the Inbox no longer sends a second full request while the first is on its way.
- The secretary's system text lists each verb as the item of `calls` that runs it (`verb`, `description`, `args`), no longer in the shape of a native tool definition, and says that the model has no tools.

### Fixed
- `suzatary plugin share-client` no longer fails with "the secret store refused PLUGIN_GMAIL_CLIENT_ID". It declared only the tables' old client names, so the bundle's names read as unset. It now declares the instance's own names and the old ones together.
- The secretary's page no longer shows a model reply written as call markup (`<invoke>`, `<parameter name="…">`) as the answer. The box reads such a reply as unreadable and asks the model again; if the second reply is markup too, the round ends on the usual "could not be read" line.

## [2.1.482] - 2026-12-14

### Added
- Settings offers "the Firebase sender the Android app registers with" under Notifications while an `fcm` plugin table is declared. Its tap writes `[notify] fcm_sender` into the instance file, and removing it deletes the key.

### Changed
- `GET /api/portal` reads `[notify] fcm_sender` from the instance file as it stands, so a sender set from Settings reaches a phone that pairs next, with no restart.

## [2.1.481] - 2026-12-14

### Changed
- The fold route's "next" stage asks a row that the exact fragment does not cover once at the horizon, not at every doubling step before it.

## [2.1.480] - 2026-12-14

### Changed
- Every table of a bundle that signs in by an authorization code uses the bundle's one OAuth client. A second Gmail account is no longer asked for the client again, and the client's two secret cards carry the bundle's words for every table. The client's names are now `PLUGIN_<BUNDLE>_…` whatever the table is called. Run `suzatary plugin share-client` once on each deployment: it respells those names in a table named otherwise than its bundle and copies each client secret to the bundle's name where that name is unset, printing names and counts only. The command and its function are deleted afterwards. The grant itself (the refresh token) stays per table.

### Fixed
- A change made offline (a Done, a question, any write) is sent again by itself when the connection returns. A hand-over the box did not answer is tried again at a growing pace, from a second to a minute, until it goes; before, only a reload sent it.
- A question that cannot reach the box ends with the toast's words: "It goes through once the connection is back."
- On the Todos page, a group that holds a todo you just added stays open, so the new row stays in view after the box has taken it. Before, a todo with no price moved into a folded group as soon as the box held it.

## [2.1.479] - 2026-12-14

### Fixed
- A card in the Inbox no longer goes back to its buttons after a tap the box has not taken yet. The box draws each card, and it knows only the taps it holds, so a tap this device kept and had not handed over looked like no tap at all. The tab now adds what only it knows: the card says "Tapped … · not at the box yet", or the box's refusal. A dismissal with no reason now asks for one.

## [2.1.478] - 2026-12-14

### Changed
- The Inbox overview no longer decrypts every stored secret each time it runs. The box keeps what `secretspec check` said about a `pass` store until one of the store's files or the spec file changes, so the "secrets" part of the overview falls from about one second per fifteen stored names to a stat of the store's files. A store of another provider is read each time, as before.

### Fixed
- Tapping Send on a phone brings the question "Send to …?" and its Yes and No into the middle of the window, clear of the composer, instead of leaving them below the opened details. The same holds for every card's confirming step, in a conversation and in the Inbox.
- After a tap, the toast says what the tap set going ("Sending to …", "Forwarding to …") and no longer "Tapped".

## [2.1.477] - 2026-12-14

### Added
- The flake exports `lib.<system>.apk { profile; }`, the unsigned APK of a profile a user repository holds, and an APK profile may name `package`, `icon` and `label`. A profile that names none of them builds the same APK as before.
- A `journeys` lane runs on every pull request: five whole workflows tapped by a finger at phone width on the optimised build (add a todo and mark it done, ask the secretary, edit a todo's text and date, set a situation's level and a todo's move, and a tap on a page of the release before after a deploy). Each result is read back from the box, and each tap must show its answer within about a second.

### Removed
- `suzatary plugin drop-calendar-health`, the one-shot migration that removed the retired `google-calendar:<account>` keys from the source-health register. It ran on the deployment and is deleted with its function.

### Fixed
- A browser scene that opens a card's Details no longer presses the fold twice while the page is still drawing the first press, which shut the fold again and left the pairing scene waiting for a key inside it.

## [2.1.476] - 2026-12-14

- Completes `layoutlaws`: A broken row layout at phone width fails the gate on every list page: no title cut beside a wider element, no text clipped by its row, rows in the fold's order

### Added
- Settings shows a QR code of `suzatary://box/<host>` in its device section, for a box reached by a DNS name. The generic APK opens that link from a phone's camera and puts the name in its pairing field; the person still taps Connect, and a box link does nothing in an APK that already has a box.
- A browser scene measures every list page of the test world at phone width and fails when a row's title is cut beside something wider than itself, when a row cuts a line of its text in part or lets it stand outside the row, or when a row is printed before the row the page drew ahead of it.

### Fixed
- The fold route's "next" stage stops its search for a row at the earliest answer already held, so a chain with many loose-term rows answers faster.

## [2.1.475] - 2026-12-14

### Changed
- The source-health register no longer parses `google-calendar:<account>` keys. Run `suzatary plugin drop-calendar-health` once on each deployment, to remove them; the command and its function are deleted afterwards.

### Removed
- The core's own Google calendar reader, and every name it read. A `googlecalendar` table reads each Google account's calendars, so `suzatary plugin sync` no longer prints a line for each account naming its reader, no longer removes an account's old calendar store, and the `google-calendar:<account>` health key, `suzatary plugin compare-calendars`, `FixThen::Leave`, and the settable secrets `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` and `GOOGLE_GRANT_<ACCOUNT>` are gone. The stored grants, client secrets and token files stay in the owner's store, and nothing reads them. The sweep that offered the removal of a pasted Google calendar link once an account's Google grant read its calendars is gone with them; a link pasted now is still refused when it is stored.

### Fixed
- The fold route no longer asks every row for its next change once the earliest possible answer stands: a row the exact fragment does not cover cannot improve it, so a chain with many such rows answers faster.

## [2.1.474] - 2026-12-14

- Completes `todospagefix`: The Todos page's rows read right on a phone: the title has the row's width, what it moves is a second line of situation titles, the order is the fold's, an action with no move sorts last, and no clipped text shows

### Removed
- `suzatary todo regroup`, the one-shot that wrote each open `Conj` parent as the `Mean` that reads the same. Every store has run it and the deployed release found none left.

### Fixed
- On the Todos page of a store that prices, a row's title takes the whole width and wraps to two lines; what the row moves stands on a small line under it, in the situations' titles rather than their ids. The todo page says its moves the same way.
- The page orders a priced store's rows by their exact price, the order of `suzatary todos open`, where it ordered by a whole percent and so swapped rows whose gains differ by a few thousandths.
- An action that moves no situation shows "—" and "moves no situation" and stands below every priced row, where it showed its own fulfillment and stood among them. A missed action says "missed".
- A row's title no longer shows the tops of a third line under it.
- A zone's offset change is now found to the exact minute. Before, an instant in the seconds after a change could read at the old offset, so the stale banner could name the wrong hour.

## [2.1.473] - 2026-12-14

### Added
- `suzatary todo update --members` takes `todo:<chain>/<id>` and `todo:+<genesis>/<id>` beside a bare id, to attach or detach a todo of another store. The group stores `RefIn(<whole genesis>, <id>)`: the chain's name or the genesis prefix is read once, here, and never stored. A todo with a price of its own still takes members of its own store alone.

### Changed
- A failed browser scene's trace lists the conversation windows that reached the page, with their sizes.
- Door 1 judges each `RefIn` of a write to a public store as it judges a mention: it refuses one whose store is a private chain's genesis, and one that names its store by a name, which a public store's readers do not hold.

### Fixed
- A group whose last member is removed now reads as a fulfilled action (`Flat(1.0)`), and dropping it from its parent leaves the store one root. A todo written again with no term keeps the group term it had, and `todos open` and the plan both read that term.

## [2.1.472] - 2026-12-14

- Completes `lookcmd`: A session that changes a page draws it at phone width in under a minute with one command (scripts/look.sh), and the gate keeps the pictures of every pass

### Added
- `suzatary todo regroup [--dry-run]`, a one-shot that writes each open `Conj` parent of a chain as a `Mean`, prints how many it found, rewrote and left, and refuses a store the rewrite would leave with a second root.
- `scripts/look.sh <page> [phone|wide] [light|dark]` draws one page of the test world and prints the PNG's path, in about ten seconds on a built tree, so a session can read what a page draws as it changes it. A gate run now uploads the gallery's phone pictures, as `gallery-<lane>`.

### Changed
- A parent of subtodos is always stored as a `Mean`, with its own price as a member of weight 1. A parent still stored as a `Conj` is no longer read as a group: run `suzatary todo regroup` on each store to write it again as the `Mean` that reads the same.

### Fixed
- A server started with `--no-noticing` now files no card of its own by any path. Before, only the hourly filing was skipped, so the patch sweep, a tap, a sign-in and an instance-file change still filed cards on the copy, and the live smoke's page check read one of them half filed. The patch sweep also closes no card on such a server.

## [2.1.471] - 2026-12-14

### Fixed
- Two writers to one secret store, in different processes (the server, a CLI command, a terminal), no longer lose a write: every call takes a lock file beside the store's spec file, shared for a read and exclusive for a write, and waits for it at most the call's timeout.

## [2.1.470] - 2026-12-14

### Changed
- The request log splits a route's `perform` stage into the parts the handler names: `read`, `set`, `rows`, `noted`, `next`, `entries`, `render`, `inbox`, `proposals` and `json`, with the time no part took left as `perform`. The live half's `box requests` line for `/api/life/fold`, `/api/waiting` and `/api/overview` now says where each spent its time. `route_cost` prints the same parts.

### Removed
- The plugin host links only contract 0.8. A component built against 0.4, 0.5, 0.6 or 0.7 is refused at load, and `app/wit/v0.4` to `app/wit/v0.7` are deleted.

### Fixed
- The editor no longer steps its machine after it is freed: a blur, an animation frame or an answer that arrives after the field left the page reaches nothing.

## [2.1.469] - 2026-12-14

### Removed
- The web client's IndexedDB upgrade steps for database versions before 15. A database an older build left is emptied and made again, and the box fills it by a cold sync.

## [2.1.468] - 2026-12-14

### Removed
- The JSON form of an inbox act, the `Provider` default for an act stored before the field existed, `Repriced::Retired` and its refusal, the `performed_kind` fallback that performed a card of a former kind as a todo, the `GoogleClient` and `GoogleSignIn` act variants and `Unfixable`. A card stored in one of those shapes still reads and prints back as stored, as a `Retired` act that a tap refuses.

## [2.1.467] - 2026-12-14

### Added
- `suzatary todos open --objective <ref>` prices the actions of every store the deployment reads under one todo, `todo:<chain>/<id>` or `todo:+<genesis>/<id>`. Each row also shows its price under the root of its own store, `(own root 63.05%)`, and `--json` carries both as `reading` and `own_root`. A row whose store the objective does not reach reads "outside this objective" and stands last.
- `suzatary measure` writes the level of each situation that `[[measures]]` in the instance file declares, as the actor `measure`. It reads the source the declaration names (GitHub's merged pull requests and workflow runs, the reviewer's log or the deploy log), turns the reading into a level with the anchors in the reason now in force, and writes a reason that keeps those anchors. A key that is not a situation of the store, a reason with no anchors line or a reading a source cannot give writes nothing and files a todo on the upkeep chain. The actor `measure` stands on the roster of each declared store, and among the writers of a public store's door 1. A daily timer runs it at the lowest priority, and its GitHub token is the declared secret `SUZATARY_MEASURE_TOKEN`. The Todos page marks such a level "measured".

### Changed
- The nightly gate's tree half runs on GitHub: `gate.yml` has a daily `schedule` (03:27 UTC) and a `workflow_dispatch`, and runs every lane full on master. The box's `scripts/train.sh nightly` runs the live half alone, and a red live half still files a todo on the upkeep chain. The record of a red tree half is the scheduled run (`gh run list --workflow gate.yml --event schedule`).
- The price of a store's actions is one function over the set of stores and an objective; the list without `--objective` calls it with each store's own root.

### Removed
- The retired kinds of a conversation line (the memory seen, a session, an unheard turn, a coding session fired before links) no longer read as kinds of their own: every one reads as one retired line that holds only its instant, and the digest labels and words that told them apart are gone. The stored lines still parse, since later lines rest on them.
- The `gate/nightly-*` branch case of `gate.yml`, and the train's wait of one half for a step of the other (`Step.after`), which no plan used any more.

## [2.1.466] - 2026-12-14

- Completes `livehalfcheap`: The live half of a deploy is cheap: it runs against the live box only what the runner has not already proved, and it does not go red on the box's load.

### Added
- `app/api/tests/route_cost.rs`: a printed measurement of the read routes' times over a store of the live shape, with the plan's prices, the one list and the fold side by side.
- A situation's page has a "Set the level…" box: a whole percent and the reason. A todo's page has a "Moves…" box: the situations it moves, a done level for each, a date, and a missed level for each once there is a date. Both write through the same builders as `situation set` and `todo update --moves`, so a situation with a measured term is refused as before.
- `suzatary todos replay --from <day> --every <step>` reads a store's history, one instant at a time up to `--at` (default now). Each instant prints the value of the root and of each group, and the open rows by price, as `todos open` reads them at that instant. With `--json` it prints one record per instant. It only reads.

### Changed
- The live half's pages scene is its own step, `pages-live`, in the quiet lane: it runs after every other step of the half and alone, so its waits are judged at the box's own load and not beside a compile. Before, it ran inside `web-live`, beside three cargo lanes, and three releases went red on its timeouts. No timeout changed.
- The live half no longer runs the three guards a runner has already run on the same commit: the public tree is its own fixpoint, the gate's private-history key, and the list of box-only guards. The guards that read the box's term lists, shell or git configuration stay.
- The Prodrome pin moves to its change that reads a plan from the set of situations alone. The plan's prices do not change: core already priced against the plan.
- The public-store push carries a store that is a directory of a branch other than `master`. `suzatary instance public` prints each public chain's clone, branch and directory, tab-separated, and `scripts/roadmap-push.sh` takes them: it joins the clone's `origin/<branch>`, carries the store's directory and pushes to that branch. `scripts/public-scan.sh` takes `--store <directory>` so door 2 reads a store under a directory as a store. The roadmap is the branch `master` and the directory `.`.
- The Prodrome pin moves to 099331d2, and the price of each open todo reads the plan through `Plan::read_with` over the store and its one root, with the store's environment as its member. No price moves.
- The Todos page, the tab's tree, `/api/<chain>/tree` and `todos open` list the open todos by the situations they move: a situation stands once, with the todos that move it beneath it, and a todo that moves two situations stands under each. The todos that move none stand in the last section, "Moves no situation". A price prints as the gain of doing the todo, in thousandths of the root's value (`+195‰`), not as a percent. The flat grouping leaves out the situations as it leaves out the groups.
- `GET /api/<chain>/prices` sends each priced todo's price as `Open` or `Missed`, so a todo past its deadline keeps its moves in the tab.

### Removed
- The three one-shot migration verbs `suzatary device migrate-push`, `suzatary mail move-grants` and `suzatary migrate-ignores`, and the code only they ran. The deploy's `migrate-ignores --check` step goes too, and the old token directory path with the verb that read it. The data push still refuses a store whose `.gitignore` lacks `/.writes`, and now says the line to add.
- The box no longer answers 426 to a request for the `conversations` store, which the lines replaced. A tab no longer reads a draft kept as a plain string, a rendered-block row that records no sealed words, the acts an earlier build kept in a chain's row, or an earlier build's copy of a store or chain; a browser that still holds one ignores it, and the box gives the store again. The settings page no longer lists such copies.
- `todos open --grouped`: the list is grouped by default.

### Fixed
- An act sealed just after another tab landed the box's answer fetches the objects it lacks before it is sealed, where it was refused with "waits for 1 objects not on this device yet".

## [2.1.465] - 2026-12-13

### Changed
- `prodrome pages` and the tab list a todo by the price of the situations it moves, with the todos that move none last, as `todos open` does. The mail-health, token-expiry and calendar read-back todos are filed with no term, and the last two carry their date as the todo's due date.

### Removed
- A todo has no price term of its own, and nothing writes one. `todo add` and `todo update` lose `--priority`, `--deadline` (with `--deadline-start`, `--deadline-end` and `--lead-up-days`) and `--parent`; a new todo's term is absent, a todo is attached by `--moves` and dated by `--due`, and `--rationale` explains a cycle (`--recur-days`, `--periodic-days`) or nothing. The agents' `todo_add` and `propose_changes` lose `priority` and `deadline_*`; a `reprice` sets a situation's level, as `level`. The add and edit sheets offer no cycle, a cycle after a pass, or a cycle on the calendar. A todo's date can be written by the CLI and by a card, not yet by the sheet.

## [2.1.464] - 2026-12-13

### Fixed
- The tooling test of a dry poll stubs its leak guard with a script of its own, so it needs no `true` on the PATH of the nightly gate.
- The tiles scene of a divider dragged with the secretary pinned judges the page's heaviest task by its processor time, so a browser running beside it no longer fails it with a long frame.
- The card that offers to remove a quiet calendar link is offered only for a link of the calendar group. A link of another plugin, such as the weather forecast, fills no calendar, so it always looked quiet and a tap on the card disconnected a working link.

## [2.1.463] - 2026-12-13

### Changed
- Every price is now the price of the situations a todo moves. A todo is priced against the plan as it is: the value of the store's objective now, over its expected value with the todo done now (the todo's own priority no longer prices it). A todo that moves no situation has no price, and `todos open` says "moves no situation". `todos open` and the prices route read the Prodrome's plan directly, and the todo page names the situations a todo moves. Completing a todo (`todo done`, a tapped complete card, a tab) now writes, with the completion, the level of each situation its moves change; ending a todo past its deadline, by completing or cancelling it, writes the missed level where it is lower than the level in force.

### Removed
- `suzatary migrate-objectives` and `suzatary migrate-plan-value`, whose only reader of a store's objectives is gone.

### Fixed
- The live half's pages scene prints the box's time per route. The server logged only signed requests, and a page's reads are not signed, so no "box requests" line came out. With `suzatary::requests` at debug it now logs every request, read or signed.

## [2.1.462] - 2026-12-13

### Added
- `suzatary decision brief --todo <chain>/<id>` starts the brief with the notes, decisions and rules recorded on that todo and on the groups above it, nearest first. They share the brief's token budget. Without `--todo` the brief is as before.

### Changed
- The topic sheet's name field is a `Field` like the other text inputs: Enter adds or renames, Escape closes the sheet, and the field shows the same focus and error style as the rest.

### Fixed
- The tooling tests stub the leak guard and the matcher by program name (`true`, `false`) and no longer need `/bin/true` or `/bin/false`, so they pass on the NixOS host of the nightly gate.

## [2.1.461] - 2026-12-13

### Changed
- The dismiss reason, the note beside an act, the secret value, the conversation name and the pairing code are drawn by the one text-field component. A secret that is left empty is refused under its field, and Enter in it taps the card; Enter in the name saves it and Escape keeps the old one.
- A refused deadline day in the edit form is said under its day field, as it is on the add sheet, and no longer in the form's bottom line.

### Fixed
- A remembered fact's receipt no longer stays "unread" when the box's move arrives after the answer: an open conversation reads again when the box moves.

## [2.1.460] - 2026-12-13

### Added
- A todo's page shows the notes, decisions and rules recorded on it and on the groups and situations above it, nearest first, each with the group that holds it; a conflicting entry shows each candidate marked. The Todos list shows a group's own entries under its heading.
- The secretary can declare a situation, set its level and give a todo its moves through cards the owner taps: a `situation` act, a `moves` act, and a `reprice` of a situation, which writes its level. A new todo's card can carry its moves (`todo_add` takes `moves` and `due`), which the triage agent may attach over situations that exist; it declares none and sets no level. `context` lists each component's situations with their level and last reason, `list_open_todos` prints each todo's moves, and the daily sweep proposes a new level for a situation when the mail since its last write shows it. No price reads the moves yet.

## [2.1.459] - 2026-12-13

### Changed
- The add sheet, the command palette, the topic sheet and the More sheet are sheets of one stack. Escape and a tap on the scrim shut the one on top, and focus goes back to the control that opened it. An open sheet stands above the keyboard, and the tab bar goes while a field of a sheet has the keyboard, so the Add button is no longer under the bar.

## [2.1.458] - 2026-12-13

### Added
- A todo can carry moves: the level each situation it affects holds once the todo is done, as a floor (`+s=0.9`) or a cap (`+s<=0.4`), with a likelihood (`@0.8`) and, for a todo with a deadline, the level if the deadline passes (`/0.5`). `suzatary todo update <id> --moves +s=0.9@0.8,-t --due 2027-01-20` writes the whole map again; `--due none` removes the deadline. A move onto a situation whose term is a measure is refused. `todo show` and the todo page print the moves, and `verify` names a move whose situation was later given a measured term. No price reads the moves yet, so every price stays as it was.

### Changed
- The live half's pages scene prints, for each page, the box's signed requests grouped by route: count, total ms, slowest request and stage totals. It only measures; no assertion or timeout changed.

## [2.1.457] - 2026-12-13

### Added
- A todo store can hold a situation: a fact with a level from 0 to 1 and no price. `suzatary situation add` declares one, in a component if `--component` names it, and `suzatary situation set` sets its level with a reason. The open list, the tree and the Todos page draw it as a row with its level and the mark "situation". No price reads a situation yet: a component that names one reads `∅` for it, and every price stays as it was.

### Changed
- The note, waiting, priority-reason and mail and conversation search boxes are drawn by the one text-field component, so each has a label for a screen reader and its prompt inside the box. The composer and the todo finder show their prompt the same way.

## [2.1.456] - 2026-12-13

### Added
- A group carries context: `todo note <todo> --note|--decision|--rule <words>` records an entry on a todo, `--entry <id>` revises one and `--retire` retires it, and the secretary's `propose_changes` has a `note` act. `todo show` and the agents' `todo_show` list the entries in force of the todo and of each group above it, nearest first. The Prodrome pin moves to the merge of its entries.

### Changed
- A failed browser scene writes the page's own timeline into its trace: whether a frame still comes, which Web Locks are held or awaited, and the last moves the page heard.

## [2.1.455] - 2026-12-13

### Changed
- `release items` writes a release's spec as the mean of one completion reading per item: each item reads 0 until it is completed and 1 after, whatever its own price says. A release is an action and no longer a group. A release written before this change reads no items until `release items` is run on it again.
- The Todos list keeps its folds in Prosopon's `Folds`, reading the saved places back with `set_ones`, and draws a group's head through `Disclosure`. The page no longer holds its own map of places or the todo opened in place.

## [2.1.454] - 2026-12-13

### Changed
- The composer's box, the todo finder's search and the two date inputs are Prosopon's `Field`: the box grows with its words, the search and the dates are thumb height, and a refusal under a field is said once, to the eye and to a screen reader. A sheet or form refusal no longer repeats as a toast, and each toast says whether it is information or an error.
- The Prodrome pin moves to the merge of its stage P3. The plan reads situations and actions, and the app prices every todo as before, against every other todo done. The new stored kind `EffectsRevised` is read, and nothing writes it yet.
- The core's worker measures each store's restore, pull and verify (`<store>:restore`, `<store>:pull`, `<store>:verify`), and the pages scene prints the worker's measures for each page beside the page's own, so every deploy shows where a slow read of the lines spends its time.

## [2.1.453] - 2026-12-13

### Changed
- The pages scene prints, for each page, where the page's thread spent its time (the page's own performance measures, largest first) and its long tasks over 200 ms, so every deploy shows which phase holds a slow page.
- A failed browser scene's trace now lists the core worker's pulls of the lines (the skeleton by frontier and each content fetch) beside the Inbox and card reads, with how many nodes or objects each held. Before, the journal saw only the page's own requests, so the trace of a conversation that drew no answer could not say whether its lines were pulled.
- The pages keep their folds in Prosopon's `Folds`, and the application's own copy of it is gone. The Todos page keeps the places a viewer folded as the map it saves, and the todo opened in place on its own, because `Folds` cannot list the folds it holds.
- The "…" menu of a turn is drawn through Prosopon's `Disclosure`, with a drawn header.
- A restored page opens the folds the shelf names and holds no other fold it had set.

### Fixed
- An inbox card written before the second todo kind was removed can be approved again: its add is performed as a `todo`.

## [2.1.452] - 2026-12-12

### Changed
- A new todo holds no category: the writers store `""` where an old record stores one, and the block of a todo no longer prints `category:`. The kind `ekaTodo` is no longer offered; a record of that kind still reads and draws.
- The instance file has no `[categories]` table, and `suzatary init` has no `--category`. A deployment's file must lose its `[categories]` table in the deploy that carries this release, because the file refuses a field it does not know.
- `/api/me` carries no `categories`, and the page's setting and the tab's app state keep none.
- The agent's and the secretary's `todo_show` prints no `category`, and a card's changes list none.
- The folds of the app are drawn through Prosopon's `Disclosure` where their header is words: the Inbox's Setup group, Settled today and a card's details, a turn's text, a round's trace and earlier attempt, a thread's messages, the Written by, History, Edit and Defer boxes of a todo, a briefing's source, a mail's headers and the secretary's prompts. Each page keeps what the reader opened by what it is about, so a fold that appears above another no longer changes which one a restored page opens.
- The restore shelf keeps the folds a page has open as their printed keys, and the page, not the browser, writes them.

### Removed
- The roadmap's package column and its check against `context.toml`'s units went with the category in the list's rewrite (`todos open` prints each row's groups in its place). A task's unit is named in its body.

## [2.1.451] - 2026-12-12

### Changed
- The weather plugin is the only writer of the weather: `suzatary plugin sync` no longer fetches wttr.in, and the outbound list no longer names it. `suzatary weather` reads the stores of the declared plugins, as before.
- The calendar's reading folds the events a store's registers hold, through the same `frontier` function the weather reading uses.

### Fixed
- The secretary's memory is asked of the box once for a page and once for each move of the box, not again at every move of the device's copies.

## [2.1.450] - 2026-12-12

### Changed
- The secretary's and the triage agent's `todo_add` and `propose_changes` take no `category`, and `todo_add` takes no `kind`. A new card attaches its todo to a group with `parent`, and a todo with no parent is shown as "Not attached".
- `context` lists the open groups by id and title in the place of the category vocabulary, and `list_open_todos` prints each todo's `groups`.
- A card can hold a `members` act, which attaches todos to a group and detaches them from it. A stored card that names a category still reads, and performing it writes none.

## [2.1.449] - 2026-12-12

### Changed
- On a todo's page, the checklist ticks and the "change the priority" tick are the kit's checkbox, and the group chips of the edit box are its switch. A screen reader now reads them as a checkbox and a switch.
- The conversation lines' constructors are built by the library's `headed_constructors!` from one list of shape fields, the head and the trailing `words` written once each, and the JSON parts of a line go through the library's `json_field`. No stored byte moves.

## [2.1.448] - 2026-12-12

### Fixed
- The page thread no longer compiles wasm functions as the stream draws when the core hands its module over late: the core worker calls `local_decisions` through its export over a fold that reaches the decode failure and drop paths of a real fold, and the rehearsal worker calls `fold_key` and `fold_until`.

## [2.1.447] - 2026-12-12

### Changed
- The Todos page lists a store by its groups, not by category: the pill says Groups, a chip over the list picks one section, and the add sheet picks a group in the place of a required category. A store with no root shows each top group as a section and the rest as "Not attached".
- A todo's page no longer shows or edits a category, and a group's heading no longer lists its members' ids.
- `todos open` prints each row's groups in the place of its package, and `todo add` takes no `--category`.
- A golden test pins the stored print of every constructor a conversation line is written under, and each form of a slot of words, so a move of the lines onto the library's derive cannot change a stored byte.
- The parts of a page (`Choice`, `Toggle`, `Settle`) and their stylesheet now come from Prosopon at its new pin; the repository keeps no copy. No stored format changed.

## [2.1.446] - 2026-12-12

- Completes `pinnedsetup`: Settings and a connect card offer the setup of every bundle the deployment admits, not only the bundles of the app's own release

### Changed
- The inbox schema reads and prints its events by the library derive, with no change to a stored byte. The Prodrome pin moves to ed04779.

### Fixed
- The Inbox and NeedsYou rehearsals now deliver a decisions reading, so the rehearsal worker compiles the views functions that draw it before a page reads one.
- Settings and the secretary's connect card now offer the setup of every bundle the instance admits, including one pinned from the plugins repository, not only the bundles the release ships.

## [2.1.445] - 2026-12-12

### Changed
- A list row shows its pie with its whole percent beside it, in ink, and a row with no number shows a word in the same width, so every title starts at one column. The opened row no longer draws its pie twice.
- The loading mark is the pie, in the accent, filling and fading; every wait shows it and one placeholder. While the Typst list loads it shows the pie without grey rows.
- A pie that changes while you watch (the sync bar, a row that is priced again) settles to its new share in 0.2 s, and does not move with reduced motion.
- Every movement in the stylesheet takes its time from one of five `--motion-*` tokens, which are 0 s with reduced motion. The fold chevron that took 0.15 s takes 0.18 s, and the placeholder's fade 0.12 s.

### Fixed
- The page thread no longer compiles the core's `local_decisions` while a page draws. The core's worker runs it once on an embedded fold before it hands the compiled module to the page.
- The 15-minute `plugin sync` runs only the tables whose bundle is a source. The push sinks `ntfy` and `fcm` and the calendar insert tables are no longer loaded as sources, so the timer unit stops failing on them; `plugin sync <name>` refuses a sink and a mail reader by name.
- A sink's Settings line reads its last delivery, which the sink path now records under `plugin:<name>`. A mail reader's table is drawn by its account in the Mail group alone, not as a line that nothing checks.
- The Secretary's progress pie wears the accent, so a progress of 10% no longer looks urgent.

## [2.1.444] - 2026-12-11

- Completes `sinkcalendarswitch`: A calendar tap inserts through the account's sink table and is read back after each sync; the core's Google and Graph insert code is deleted

### Changed
- A tapped calendar event is inserted through the account's `googlecalendarinsert` or `graphcalendarinsert` table, and the card ends "sent". After each stored sync of the account's calendar table, `suzatary plugin sync` reads the calendar back; an event the calendar does not hold files one todo on the upkeep chain that names the card. An account with no insert table is not sent, and its card names the bundle to declare.

### Removed
- The core's own Google and Graph event inserts, with the sign-in that wrote to a Microsoft calendar.

## [2.1.443] - 2026-12-11

### Changed
- The box and the tab compile Typst with Prosopon's `typeset` crate. The Prodrome's `prodrome-typst-wasm` is no longer a dependency, so the Prodrome pin can move. The tab loads `typeset_bg.wasm` and `typeset.js` in place of `typst_bg.wasm` and `typst.js`, and every rendered answer is kept under a new name once. A compile that reads a file outside the text now says `file not found` where it said `was not handed to this compilation`.

## [2.1.442] - 2026-12-11

### Changed
- Pick-one controls look alike and switches look alike. The Todos finder's states and grouping, the price picker, the Conversations filter, the Mail accounts and the More sheet's list and theme rows are one outlined bar with the chosen option filled. The finder's three filters and the Secretary's topics are one outlined chip with a check when on. A tap on the chosen option of a pick-one does nothing.
- The opened row's buttons and the finder's search are as tall as every other thumb control.
- A failed secretary scene writes the `/api/waiting` and conversation card reads it saw, with start, end, status and proposals held, beside its request trace.

### Fixed
- The More sheet's list picker no longer draws its cells' borders over each other.
- The active tab's diamond stands over its word, so "Secretary" shows whole on a 390 px phone.

## [2.1.441] - 2026-12-11

### Added
- `suzatary secretary waiting` lists every open Inbox card and setup step with its title and the address that opens it, such as `#/inbox?open=<id>`.

## [2.1.440] - 2026-12-11

### Added
- A todo's edit sheet shows a chip for each open group of the chain. A lit chip is a group that holds the todo, and a tap attaches or detaches it, as `todo update <group> --members` does. The todo's page names the groups that hold it under its title.

## [2.1.439] - 2026-12-11

### Changed
- The Android app's version code is the release number, so a new APK installs over the one a phone already has.
- `suzatary plugin check` admits a sink tape whose `[[grants]]` table has no flow. The check reads no instance, so the table names a grant of the instance the tape stands for: the tape's answers sign it in, and the laws still hold its requests to the grant's origin, paths and purpose. An instance still refuses a flowless grant that no other plugin declares.
- The Android app no longer blocks screenshots, and the setting for it is gone: the Settings page shows no switch, and the window never sets the secure flag. The installed app keeps blocking them until a new APK is built and installed.

### Fixed
- The Todos page of a store that has a root group shows the root's groups as its sections, in the order of the root's edges, each headed by the group's title, rule and reading, with the root's reading as the page's headline. A todo that two groups name shows under both, and an open todo that no group reaches shows last under "Not attached". Before, the whole list sat inside one collapsed "uncategorised" section. A store with no root is drawn as before.

## [2.1.438] - 2026-12-11

### Changed
- The flat list of open todos holds todos only. `suzatary todos open` (and `--json`) and the web list's Flat grouping no longer list a group, whose reading and a todo's price are two scales in one column. `todos open --grouped` shows each group as a heading with its reading and its rule, and a group keeps its own page.

## [2.1.437] - 2026-12-11

### Changed
- The memory and asks schemas read and print their events by the library derive, with no change to a stored byte. The Prodrome pin moves to 9420123.
- Push is a plugin's line: the Settings overview draws the `ntfy` and `fcm` sinks from their `[[plugins]]` tables, like any other plugin, and the `ntfy` and `fcm` connection templates, `[notify] channels`, `NTFY_TOPIC` and `FCM_SERVICE_ACCOUNT_B64` are gone. A box pushes when its instance declares a `[[plugins]]` table named `ntfy` or `fcm`; each sink's secret is the one grant its table declares.

## [2.1.436] - 2026-12-11

### Added
- `app/wit/schemas/event.schema` and `NewEvent::object`: the bytes the core prints for one calendar event insert, which the Google and Graph calendar sinks will read. Its key `event` is the tap's effect name, which the provider keeps as the event's id. Nothing sends it yet.
- `calendar::Sent::read_back`: what one read of the account's calendar store says of a sent insert (found, waiting, outside the read's span, or missing). A missing insert is a value the switch reports, because the sink's claim stops a second send.

### Changed
- The stored print of every event of the memory, asks and inbox stores is pinned by a golden file, before those schemas move to the library derive.

## [2.1.435] - 2026-12-11

### Fixed
- The bigstore rehearsal scene empties the browser cache before it loads, keeping the device's store, so its page compiles its own views module as a first visit does. It failed at random when an earlier scene's compiled module was handed to it.

## [2.1.434] - 2026-12-11

### Changed
- Code comments and documents name the owner as "the owner" and use no pronoun for the owner. AGENTS.md's Written English section states the rule.
- A push to a phone or an ntfy topic is performed through the `fcm` and `ntfy` sink plugins. The host claims each object before it sends it, and does not send a claimed object again. The instance needs a `[[plugins]]` table for each sink it uses, and the Firebase key moves from `FCM_SERVICE_ACCOUNT_B64` to the credential the `fcm` table's grant names.
- An opened row in the todo list shows its percent as text beside its pie, so a phone can read it without a hover.

### Removed
- The host's own ntfy and Firebase code.

### Fixed
- Two readings of the Secretary page that lack the same block now ask the box for it once, and the pages scene prints how many block requests each page made.

## [2.1.433] - 2026-12-11

### Changed
- AGENTS.md no longer says a public Rust item without a doc comment causes a warning, and says the doc-comment rule once, in its comments section.
- The Settings page reads its overview again when a sync the box ran moves the health of its sources or models, without a tap. The box announces it on `GET /api/overview/events`, one digest frame, and the page asks again only when the digest differs from the last it heard.
- A proposed changeset's add takes a `parent`, as `todo_add` does, so a todo the secretary proposes joins its group; SECRETARY.md and the triage prompt say which group a new todo names.

## [2.1.432] - 2026-12-11

### Changed
- The pages scene prints one line for each page, how long it took from the navigation to its draw, so a slow run names its page.
- Fifteen stored types (an email draft, a forward, a changeset, an attachment and its source, a held value, a web request, a memory origin and others) now print and read through the library's `derive(Literal)`. No stored byte changes.

### Fixed
- The bottom bar's words no longer run past the window: a word its slot cannot hold is cut with an ellipsis, and More stays on the screen. At 200 percent text on a 360 px phone the bar holds Todos and More, and the other places are in the More sheet.

## [2.1.431] - 2026-12-11

### Changed
- A question being written is kept whole on the device: after a reload the composer holds its words, the references it names and the files attached to it, and a sent question clears all three. A file is named by the hash of its bytes, which stay in the device's own upload store. A file kept private in the Drive is not kept in the draft, so it is attached again.
- The tests that need a second IPv6 peer skip with a message on a machine with no IPv6 loopback, so a development container no longer reports four failures that hide a real one.

### Fixed
- A group whose members carry offsets is still a group to the plan: a root over calibrated members prices the store, and a member under an offset counts for less in its group.

## [2.1.430] - 2026-12-11

### Changed
- The closed-tab lines scene waits for its own answer, so the lines scenes pass in any order.
- `todo update <group> --members +id` takes `--offset` for the members it adds: a positive offset raises the member's floor in the group, so it matters less. A member the group holds, named again, takes the new offset and keeps its weight; naming it with the offset it has is refused. A todo or group that another group holds may join a group too, and a group is written in the Prodrome's one form. `-id` removes the member whole.
- The plan root is the one group that no group names, as the Prodrome reads it; a todo with the id `plan` is no longer special, and a store with no such group or with two prices nothing.
- Only a one-shot deadline makes a todo missed. A recurring or periodic todo past its deadline is late and keeps its price.
- A priced todo names every group it belongs to: the list's text line, `todo show`, `todos open --json` and the prices route say `groups`, in id order, where they said the first `objective`.
- A priority or a deadline now reads only in the plan value's form C. A bare `Flat` or `Decay` term reads as no stated priority or deadline, so a deployment must run `migrate-plan-value --write` on its stores first. A deadline that rises, or ends at 100%, has no form C and is now refused where it is written.
- The secretary end-to-end file now records the page's journal, so a red scene writes its requests and frames beside the picture.

### Fixed
- A model's block that typst's parser rejects (for example a stray `<label`) is drawn as its escaped words instead of being refused.
- A block the box refuses with a 4xx is shown as its source with the line "This block could not be drawn." and the page asks for it once. A block the box did not decide on (no answer, or a 5xx) is asked for again after at most 30 seconds.

## [2.1.429] - 2026-12-11

### Added
- A conversation, the Inbox and a todo open where the owner left them: the scroll offset and the open disclosures are kept on this device for each of the last 32 routes and put back on the first draw that has the content.

### Changed
- Each browser test scene now starts from a blank page and a cleared network, and `SUZATARY_E2E_SHUFFLE` also shuffles the scenes inside each file.

## [2.1.428] - 2026-12-11

### Changed
- The Prodrome is pinned at b84014d, which adds its plan with groups. Nothing that the app reads changes: its prices, its group rules and its list order stay as they were, and a test now keeps the app's prices equal to the Prodrome's for a store of `Mean` groups.

## [2.1.427] - 2026-12-11

- Completes `scriptguardsrest`: The guards that read only scripts and settings move to the script guards' crate, and a gate unit reads a dependency through its sources and manifest alone, so shared test support can live in a library.

### Changed
- The deploy runs from the train's tool (`train deploy`, `app/tooling/src/deploy`): its steps, its refusals, its waits and what a stop leaves (`deploy::ending::Reached`: nothing moved, a revert, or the deploy kept) are typed code. `scripts/deploy.sh` builds the tool from its checkout with Nix and runs it; its arguments, its environment, its messages, its exit codes and the files under the deploy's roots are as before.
- A new priority or deadline is written in the plan value's form C, the leaf of the todo's own state under an offset (`Offset(p, Flat(0))`, `Offset(e, Decay(…, 0, …))`), and every reader of a priority or a deadline reads the old form and the new one the same. A deadline written now reads 0.98 + 0.02·e in place of 0.98 before its lead-up.

## [2.1.426] - 2026-12-10

### Fixed
- A question the box refused for good in a topic that another device then erased now shows its words on the topic's page, where it can be taken back or let go.
- A pull no longer asks the box the same digest for ever after a compaction took another tab's frames from a log that had lost its early ones.

## [2.1.425] - 2026-12-10

### Changed
- The merge gate's steps run from the train's tool (`train merge-gate`, `app/tooling/src/steps`): the lanes, the heavy steps' turns, the kept passes, the stop on a red leak guard and the report are typed code, and the unit planner (`scripts/gate-units.mjs`) is Rust. `scripts/merge-gate.sh` keeps the steps' commands and launches the tool; its flags, its report rows, its exit codes and the passes it keeps under `.git/gate` are as before. `scripts/groups.sh` and `scripts/gate-units.mjs` are deleted.
- A chain reads as the owner's words in the list switcher, the list title and the sentences that name one; the owner's own list is "My todos" there.
- A replica whose frontier token the box has let go is sent no object for it. The replica asks again once, naming its tips (`since=tips:<name>,<name>`, at most 64), and the box sends only the objects those tips do not rest on. Every store's pull takes this form through the one `since` parser.
- An account whose mail table is a device-code table, such as a Microsoft one, can keep its Google calendar in a `googlecalendar` table: the mail table declares the Google authorization-code grant for the calendar part, the `googlecalendar` table names it, and `move-grants` moves the account's old Google grant and client to it.
- A mail, a thread or a card named in an answer, a briefing or a panel reads as its subject or title even when the tab has not opened it: the box says the words, and a mail the box no longer holds keeps its reference text.

## [2.1.424] - 2026-12-10

- Completes `wordwrap`: A long unbroken word wraps inside its sheet, and ordinary words are never broken mid-word.

### Added
- `suzatary migrate-plan-value` prints three counts of what the Prodrome's plan value, form C, changes in an instance's plan trees, and with `--write` puts each todo's priority or deadline under its offset.

### Changed
- The Inbox's settled rows and a coding session's card say their time as a person does, without seconds.
- The Prodrome is pinned at 8d18d0c. In a plan, a done todo reads 1 and a todo that is missed now stays in its objective at its missed reading.
- An objective's plan tree is a weighted `Mean`. A parent whose subtodo weighs more than 1, such as the plan's root, is stored as a `Mean` with explicit weights.

### Fixed
- A long unbroken word, such as a hash or an address in a mail subject, now wraps inside its page title, source link and card instead of widening the page. Ordinary words are no longer broken in the middle.

## [2.1.423] - 2026-12-10

- Completes `trainleakstops`: A train whose public tree fails the leak guard stops there: it does not run the live half for an hour first
- Completes `tapsizes`: Every control a thumb uses is at least 44 px tall with space between neighbours, and no invisible control takes a tap.
- Completes `inboxsteady`: The Inbox draws its cards and its Setup and Settled rows in one step, so nothing moves under a thumb.

### Added
- The web list's grouped view shows each group's rule in words under its line, as `todos open --grouped` prints it.

### Changed
- A train whose public tree fails the leak guard stops the live half there: the gate projects the tree (`public-project`) and runs the leak guard (`public-check`) before the heavy builds, the steps not yet started do not start, the running ones stop, and the report shows each as `stopped (by public-check)`. The nightly still runs every step.

### Fixed
- The Inbox draws its cards, its Setup row and its Settled section in one step, once every reading they come from has answered, so a row no longer moves down under a thumb when the cards arrive.
- Every control a thumb uses is at least 44 px tall: a card's act, the grouping pills, the topic chips, the calendar's week links and the link to a card's conversation. A code block's Copy shows without hover on a touch screen, and takes no tap while it is hidden.

## [2.1.422] - 2026-12-10

- Completes `gateinstance`: The gate refuses, before any live step, a SUZATARY_INSTANCE whose directory is not a data tree (no store directories, no git), naming what is missing, and train.sh gives a way to gate the live half against a changed instance file (a renamed key) that keeps the data tree.
- Completes `icshealthflake`: The links.test scene that waits for the credential:ics/work health line to read "could not be reached" passes every time: find why it waits 70 to 100 s on some runs and fix the cause, without a longer timeout

### Added
- `todo show` and the todo's page print a group's composition rule in words, derived from its term.
- A change of a group's weight, offset or exponent shows in the group's history and in each member's, and `todos open` marks a todo recalibrated within the last day.
- `todos open --grouped` prints the todos as the tree of their groups, each with its rule.

### Changed
- The gate refuses an instance file whose data root is no data tree (no git repository, or none of its declared stores) before any live step runs, and names what is missing.
- `scripts/train.sh nightly|live --instance <file>` gates the live half against a changed instance file. The two live steps that read beside the instance file (the public tree check and the web unit tests) now read the data root the file declares.
- A calendar link whose host does not resolve is no longer cut short after five seconds in the plugin's HTTP agent: that bound was added on a wrong guess and the check it was meant for never ran in the failing case.

### Fixed
- A tap made while the inbox's newest objects were still being fetched, such as the link a calendar's Allow sends on after the grant is performed, was refused with "this store waits for 2 objects not on this device yet" and never tried again. The tap now waits for those objects inside the store's own turn and then writes.

## [2.1.421] - 2026-12-10

### Added
- Plugin contract 0.8. A `source`'s `sync` is told the name of the table it runs as, so one component can name its calendars `PLUGIN_<TABLE>_…` for each of several tables, as the host demands of an item's actor and calendar. The host links 0.4 to 0.8; `mailbox` and `sink` are unchanged at 0.8. `plugin check` passes the name the tape's manifest declares, so tapes stay valid.

## [2.1.420] - 2026-12-10

### Fixed
- The publication run now builds and pushes the train's tool, `suzatary-tooling`, with the other outputs a deploy fetches, so a deploy no longer refuses for a binary cache that lacks it.

## [2.1.419] - 2026-12-10

### Changed
- A store with no record of its heads, as a fresh clone is, is read once on its first read, where it was read twice: one listing and one stat of each object less. On a store of 1,500 objects that is a third fewer file-system calls and about 4 ms of 21.

## [2.1.418] - 2026-12-10

- Completes `typesettername`: The typesetter's name moves only when the typesetter does: a Prodrome pin that leaves typst-wasm unchanged re-keys no render

### Changed
- The merge gate's step table is typed data in the train's tool (`app/tooling/src/steps`, `train gate-steps`): each step's half, lane, reads, scripts and command, the steps kept together and the heavy order. `scripts/merge-gate.sh` builds the tool from its own checkout and reads the table and the choice of steps from it, and `--list` and `--affected` print what the tool prints. A change to the table re-runs every step, as a change to the script does. `--list` and `--affected` now need cargo.
- The typesetter's name is now made from typst's version and a hash of the sources of the Prodrome's `prodrome-typst-wasm`, not from the Prodrome's revision, so a pin that leaves typst-wasm as it was renders no block again. Every kept rendered block is keyed once under the new name.

## [2.1.417] - 2026-12-10

- Completes `foldedpeek`: A folded group's peek is one clean line, and the Flat grouping is a flat list.

### Fixed
- A folded group in the todos list now shows one clean line under its rule, whatever the length of its most urgent todo's title.
- The Flat grouping of the todos list now draws the open todos as rows with no group head, where it drew one folded group.

## [2.1.416] - 2026-12-10

- Completes `replicaasides`: What a device set aside of its own copy of a store is either read again or not kept: a part of this build's form that did not read is tried again by a later build, and what no build will read is dropped with one true sentence. With it: the lines' log, which holds nothing a pull could not, is treated as the box's alone before its form next changes; the fact that a store was started over once is kept across page loads, so a store whose box copy is not closed is not pulled whole at every open; and a move aside compares what it read with what is stored.

### Added
- A `googlecalendar` table reads an account's Google calendars. The table names the grant that the account's `gmail` table declares, with its own `read` and `calendar`, and the account is not asked to sign in again. `suzatary plugin compare-calendars --account <address>` counts, for each calendar, the occurrences in the reading window as the old reader and the table read them, masks the calendar names, and exits non-zero when a count differs; it lands nothing and keeps no cursor.

### Changed
- `suzatary plugin sync` no longer reads the calendars of an account that a `googlecalendar` table reads, and removes the old reader's store of it. Its output has one line for each account naming the reader: `google <address>` for the old reader, `calendars <address>: read by its table <table>` for a table.
- A part of a store's copy that did not read in this build's form is read again by the next load: what reads is folded in and kept, and a part of an earlier form, which no build reads, is dropped and said on the store's row. A part is moved aside only where its row still holds what was read. A store whose box copy is not closed under its parents is no longer pulled whole at every open, and the lines' log no longer keeps an earlier build's copy aside.

## [2.1.415] - 2026-12-10

- Completes `icshealthflake`: The links.test scene that waits for the credential:ics/work health line to read "could not be reached" passes every time: find why it waits 70 to 100 s on some runs and fix the cause, without a longer timeout

### Added
- `app/wit/schemas/push.schema` and `Printed::object`: the bytes the core prints for one push to one address, which the `ntfy` and `fcm` sinks will read. Nothing sends it yet.

### Changed
- The data push is `train data-push`, typed code in `app/tooling`, and `scripts/safe-push.sh` is gone. `hourly-triage.sh` runs `scripts/app-bin.sh --train data-push commit <message>`, and the merge gate and `deployed-shape.sh` run `data-push dry --with <program>`; the one way to name another verifier is that flag, which only a dry run takes. What the push admits is a table of the pushed stores (`data_push::pushed::PUSHED`) in place of three spelled-out lists.

### Removed
- The Gmail and Google mail paths. A Google account is read, sent and synced only as the account of a plugin table; an instance file that says `sync = "gmail"` or `sync = "google"` is refused at start by the parser. What stops: lieer no longer runs, so a tag edited by hand in notmuch no longer reaches Gmail as a label (the plugin pushes nothing back). A sign-in with Google and the Google client are no longer asked for by a card; a card of that kind that an earlier box filed is drawn as retired and refused at a tap. A calendar event for an account whose Google calendar grant is missing or has lapsed is refused by name, until the calendars move to tables of their own.

### Fixed
- A calendar link whose host does not resolve now reads "its address could not be reached" within five seconds, whatever the box's resolver does, instead of "did not answer in time" after the plugin's whole thirty seconds.

## [2.1.414] - 2026-12-10

### Changed
- A todo that states a deadline is priced as a course that can be missed. The day after its deadline no plan can do it: it has no price, and `todos open` lists it below the numbered rows as `missed`, with its reading at the deadline. `GET /api/<chain>/prices` leaves a missed todo out.

## [2.1.413] - 2026-12-10

### Added
- **Plugin contract 0.7 and the `sink` world.** A sink exports `render(object)`, imports nothing and returns requests: POST or PUT, a URL, headers, a body and, when the request is signed, a grant. The host checks every request before it sends any: a URL under a declared prefix, declared headers, a body of at most 256 KiB, at most 64 requests, and a grant that is declared for `send` and reaches the URL. It signs in with each grant's flow first, and a sign-in that fails takes no claim and sends nothing. It then claims the object and sends each request once. A second performance of the same object sends nothing. The host links 0.4, 0.5, 0.6 and 0.7; `source` and `mailbox` are unchanged at 0.7. Nothing uses a sink yet: ntfy and FCM move in later changes.
- A manifest may say `reaches = "others"`. Only a sink can: the host refuses it on a source or a mailbox, and `plugin check` prints it in the admission record.
- `suzatary plugin check` holds a sink bundle to its tapes. A tape's `[sink]` table gives the object and either the requests the host must send (`[[sink.sends]]`) or the words of the refusal (`refuses`). The tape's answers stand in for the destination and for the grant's token endpoint.

## [2.1.412] - 2026-12-10

### Added
- `suzatary migrate-objectives <objectives.toml> --chain <chain>` moves a store's `objectives.toml` into the store once, each objective at −4 and the root weighted by the file's order, strictest first. Without `--write` it prints each open todo's price under the new todos and writes nothing.

### Changed
- A store's objectives are todos of the store. An objective is a todo whose function is the mean of its members' functions, and the todo `plan` is the root, the geometric mean of the objectives weighted by strictness (a weight is a repeated reference). Every objective takes the mean of its members at −4, so an urgent todo keeps its place however many satisfied todos share its objective. `todos open`, `todo show` and `GET /api/<chain>/prices` read the plan tree from the store, so an objective has a history, a signature and an author, and replicates with the store.
- `todo update <id> --members +a,-b` attaches and detaches a todo's members, and `todo update <id> --mean <p>` makes its function the mean of its members with exponent `p`. `release items` makes the same revision.
- A todo that no objective names has no price and keeps its own reading. A release attached to an objective is read through to its items.

### Removed
- The reader of `objectives.toml`, and the roadmap push's carrying of that file.

## [2.1.411] - 2026-12-10

### Changed
- `suzatary plugin compare` asks again after a failed call, as the next sync tick would: it waits 60 seconds, keeps the cursor and prints one line to stderr, and it ends with the last failure after 5 failed calls in a row. A larger account that a provider's rate limit stopped partway can now be compared.
- The weather line the briefing and the secretary read now comes from a store of forecast answers, as the calendar's comes from its store. The box still fetches the forecast from wttr.in, every time `suzatary plugin sync` runs, and a day with no answer yet reads as "no forecast: the store holds no answer for that day".

## [2.1.410] - 2026-12-10

### Added
- An account whose bundle signs in by an authorization code can be signed in from Settings. The two secrets that make its client are ordinary secret cards, and once both are kept the account gets a sign-in card. Tapping it opens the provider's consent page through `/api/oauth/consent/{card}`, and the provider sends the owner back to `/api/oauth/callback`, which trades the code and keeps the refresh token under the table's grant. A card whose callback names a state the box never drew, or one already used, ends nothing. The portal app opens that consent page in a Custom Tab as it does Google's. The Google routes are unchanged.

## [2.1.409] - 2026-12-10

### Changed
- A bundle's account setup may sign in by an authorization code. Its `consent` step takes a grant whose flow is `auth-code`, and an `oauth-client` step names that grant and holds the words for the provider client the owner makes first. A setup may declare an address and no choice, as a Gmail account has no tenant. Settings writes such an account's `[[plugins]]` table and roster entry, reads it back by its address, and shows its client and sign-in as steps. The tapped sign-in and the client card follow in the next change; the Google path is unchanged.
- `suzatary mail move-grants` also moves a Google account: its refresh grant and the box's Google client go to the names of its plugin table's authorization-code grant, so the account stays signed in. Nothing is overwritten and the old values stay.

## [2.1.408] - 2026-12-09

### Changed
- A bundle's account setup may list the folders an account keeps by the option it chose (`[setup.kept]`), so a plugin account has its sent folder.
- The first-account questions of `suzatary init` offer Gmail and Proton; a Microsoft account is connected from Settings.

### Removed
- **The Microsoft token-store path is gone.** A Microsoft account is a plugin account only: its mail, sends, idle, junk sweep, older search and sign-in run under the grants of its `[[plugins]]` table. `Sync::MsImap`, `Authority`, the token store's transport, the built-in IMAP dial and puller, `suzatary mail backfill` and the Microsoft mail template are deleted; `suzatary mail move-grants` still reads the old token files. A tapped calendar event is still written through Graph, signed in with the table's calendar grant.

## [2.1.407] - 2026-12-09

### Fixed
- The deploy's live half no longer fails when the copy's server files a setup card while the page check draws the inbox: `serve --no-noticing`, a fixture-only flag, makes the server over the copy file none of the cards its own missing secrets owe, and `web-e2e.sh` passes it.

## [2.1.406] - 2026-12-09

### Added
- The web list and the page of one todo show a store's open todos at the price `todos open` lists them by, where the store declares objectives. The box answers `GET /api/<chain>/prices` with each open todo's price and its objective. A row's figure is that price, with a chip that names the objective and the todo's own fulfillment. A store with no declaration lists as before.

## [2.1.405] - 2026-12-09

### Fixed
- A deploy after a failed, reverted or killed one no longer reverts on that deploy's `deploy-` and `admit-` links: the deploy removes them before it makes its own.
- The plugins service roots each fetched plugin bundle at the bundle, not at the app's own source: `plugin-bundles.sh` runs its `nix build` from `/`, whatever directory its caller is in.

## [2.1.404] - 2026-12-09

### Fixed
- A deploy whose instance names a bundle of the plugins repository can finish: the bundles fetched for admission are rooted under `admit-`, so the deploy's own builds match the roots run's and the deploy is no longer reverted.
- A new build's worker takes over after Chromium drops the takeover. Chromium drops it when the old worker is asked for a file as it stops, which the page's own workers do at any time, and it does not try again by itself. The old worker now asks the new one to take over each time it has been left alone for a moment.

## [2.1.403] - 2026-12-09

### Changed
- Prosopon is pinned at 8db7501, which pins the same Prodrome revision as this repository, so the temporary `prodrome-json` patch is gone.

## [2.1.402] - 2026-12-09

### Changed
- The roadmap push also commits and pushes `releases.toml` and `objectives.toml` beside a store when they change.

## [2.1.401] - 2026-12-09

### Added
- A todo store can declare its objectives in an `objectives.toml` beside its objects. `todos open` and `todo show` then order that store's open todos by their price under the plan value the Prodrome's kernel computes, and print the price as the row's percent, with the todo's own fulfillment and its objective beside it.

### Changed
- The Prodrome is pinned at 52e5590, the merge of its `plan` module.

## [2.1.400] - 2026-12-09

### Changed
- A plugin account now reads its inbox when the server lists it as `INBOX`, and a kept folder may name its server folder (`{ leaf = "Sent", folder = "Sent Items" }`). `suzatary plugin compare` repeats the routine ask until the plugin answers no message, so an inbox of more than 50 messages can compare equal.

## [2.1.399] - 2026-12-09

### Changed
- The page no longer compiles a second copy of the core's WebAssembly module. The core's worker compiles it once and hands it to the page, which makes its own core from it, so a warm first draw is about 0.3 s sooner on a slow device.

## [2.1.398] - 2026-12-08

### Changed
- Revealing a held number or file is now a signed read, `GET /api/held/reveal?handle=…`, answered once and never tagged, so no `ETag` stands for the value; `POST /api/held/reveal` and the `/api/act/` 405 are gone, and no page waits on an act any more. The box's record of a reveal keeps the path without the handle. A page older than this release is told to reload.

## [2.1.397] - 2026-12-08

### Fixed
- A mailbox plugin account now syncs. A plugin is shown, and may examine, only the folders its account declares, so a server that holds more (Archive, Drafts, Deleted Items) no longer makes the lander refuse every pull with "names a leaf that the account does not declare". The junk sweep still reads the server's junk folder.

## [2.1.396] - 2026-12-08

### Changed
- A page opened from its saved copy of the conversations reads the prints of its first stream about 250 ms sooner, measured with the browser held to 0.67 of a core: each print is read by its name and no scan of the saved prints' keys comes first. What is saved is the same.

## [2.1.395] - 2026-12-08

### Fixed
- A table that declares a read grant and a send-only grant can now be read. A pull is lent the grants that read, so the mail plugin no longer refuses with "expected the one grant to read"; the send grant stays the host's, for submission.

## [2.1.394] - 2026-12-08

### Changed
- `suzatary todo add` and `todo update` now write through the function the app's worker runs, so they take its limits on text length, and a todo may be added with no category on any kind (it files under "other"). A blank `--rationale` is still refused at the flag.
- Asking to replace a stored secret in Settings is now an ask the device writes and the box answers, as a build is: the box files the card to type the new value in, and `POST /api/secretary/replace/<handle>` is gone. The page no longer waits for the box to file the card, and says that the card comes to the line. A page older than this release is told to reload.

## [2.1.393] - 2026-12-08

### Fixed
- A table of a `plugins:` bundle that holds grants now works on a real deployment. The secret store is told each grant's name beside the table's credentials, so `mail move-grants`, a sync's read of a grant and a Settings sign-in's keep are no longer refused as undeclared. A fetched bundle is read in `<link>/<bundle>`, where the plugins flake puts it, so `plugin admit` finds its `plugin.toml`.

## [2.1.392] - 2026-12-08

### Changed
- A todo added or changed in the app is now written on the device, from the ids and the record the device holds, by the same function the box ran, and the box no longer prints it: `POST /api/<chain>/author` is gone. The device checks a record's markup with typst's parser alone, and the box compiles it in the closed world when it takes the record, so a record that passes the parser and fails the compile is refused there, in the words the route used. A page older than this release is told to reload.

## [2.1.391] - 2026-12-08

### Added
- `suzatary plugin compare --account <address>` runs an account's mailbox table on the routine ask and holds its answer beside the account's maildir. For each declared folder it prints how many messages both hold, only the plugin's answer holds and only the maildir holds, by canonical hash, and it exits non-zero when they differ. It lands nothing and keeps no cursor, state file or message.

### Changed
- A file picked in the secretary's composer is kept on the device and drawn at once, without waiting for the box. The device builds the file's attachment from its bytes, puts the bytes when it can, and always before it hands over the line that names them, so the box never meets a line for a file it does not hold. A file the box withholds (a PDF naming an identity number) is still offered for the private keep, now as soon as the device has put it. Pages may now draw images from `blob:` addresses, which the device makes from its own bytes.

## [2.1.390] - 2026-12-08

### Changed
- The Prodrome moves to its revision where a name is 32 bytes and a copy of one allocates nothing. The box and the tab turn a name into 32 bytes without hex and spell its text only where a print, a route or a log line shows it. No stored byte, route body or print changes.

## [2.1.389] - 2026-12-08

### Changed
- A file picked in the secretary's composer is put as its bytes, under the name its SHA-256 gives it (`PUT /api/uploads/<sha256>`), instead of being posted as base64 text. The box refuses bytes that do not hash to the name, keeps the same file once however often it is put, and a line naming a file the box does not hold yet waits and is taken once the file arrives, where it used to be refused for good. `POST /api/secretary/attachments` is gone, and a page older than this release is told to reload.

## [2.1.388] - 2026-12-08

### Changed
- Confirming a todo, and undoing or redoing its last act, no longer ask the box to spell the event. The tab spells it from the todo's history it holds, with the same function the box used, and keeps it as any other act, so it works with no network. `POST /api/<chain>/author` still answers `add` and `update`.

## [2.1.387] - 2026-12-08

### Changed
- Settings no longer waits for the box when an untrusted device asks to be trusted. It draws "Trusting this device…" (or, for the card, "Waiting for a trusted device to tap the card in the Inbox.") at once and stays so until the chain it pulls says the key is trusted, whatever became of the answer. A wrong code is still refused in the box's words ("4 tries left"), and an ask that got no answer offers "Ask again" with the same code or key. The toast "This device is trusted." is gone.

## [2.1.386] - 2026-12-08

### Changed
- A page opened from its saved copy of the conversations' lines reads that copy about 120 ms sooner, measured with the browser held to 0.67 of a core: a line's text form is built only when something asks for it. The saved copy is the same, so nothing is read again.
- A device that is not trusted yet asks the box through one route, `POST /api/devices/ask`, with its key (a card for a trusted device to tap) or with the pairing code. `/api/act/key` and `/api/act/pair` are gone, and a page older than this release is asked to reload.
- Typing a pairing code a second time from the device it trusted now answers that the device is trusted, so a lost answer is safe to ask again. Any other device, or other letters, still gets "already used". A pairing file written by an earlier release does not read: remove `pairing/<instance>.json` in the box's state directory before the next `suzatary device pair`.

## [2.1.385] - 2026-12-08

### Changed
- The page framework, Prosopon, now comes from its own repository, github.com/fulfilium/prosopon, by revision: its `viewtree`, `tiles` and `prosopon` crates, its page runtime in `web/src/prosopon` and its generated contract types. This repository no longer holds a copy. Nothing the app does has changed.
- The page reads the instant a fold next changes through the Rust core (`fold_until`), and the TypeScript instant parser `time.ms` is gone. Nothing the app does has changed.
- What a page draws of a write that is not yet in its history comes from the tab's replicas alone. A cancelled watch, a forgotten fact, a retracted summary and a build read where their latest asking stands in the asks store, and a card reads its tap from the inbox store, so a refusal stays drawn in a second tab and after a reload until the person asks again. The page no longer holds a set of what it asked, so the set, its read-back and its poll of the box are gone. A rename is a line the page seals, like any other.

## [2.1.384] - 2026-12-08

### Changed
- Erasing a turn's words is a line the page writes, as stopping an answer is. The box deletes the keys, the summaries that read the words and the upload index entries when it holds the line, and a second erase of the same words changes nothing. The route that took the request is gone, and the write contract is 25, so an older page is told to reload.

## [2.1.383] - 2026-12-08

### Changed
- "Build it" on a todo is asked through the asks store the page writes, as forgetting a fact is. The box files the coding-session card once for each ask, under the ask's name, and answers it. The route that took the request is gone, and the write contract is 24, so an older page is told to reload.

## [2.1.382] - 2026-12-07

### Changed
- The Android app's push token is kept through the asks store the page writes, as forgetting a fact is. The box answers each registration once, and a token it already holds for the device is not changed. The route that took the token is gone, and the write contract is 23, so an older page is told to reload.

## [2.1.381] - 2026-12-07

### Changed
- A warm load of the conversations answers the stream sooner: the stream waits for the restore of the lines and the topics, no longer for the inbox's.
- Forgetting a fact, retracting a summary and cancelling a watch are asked of the box through the asks store the tab writes. The control says "Forgetting…", "Retracting…" or "Cancelling…" until the box's answer is read, and a refusal stays beside it in the box's words until you ask again. The three routes that did this are gone, and the write contract is 22, so an older page is told to reload.

## [2.1.380] - 2026-12-07

### Added
- The asks store takes a tab's ask: forget a fact, retract a summary or cancel a watch. The box performs each ask once, after the taps, and answers it once, and an ask whose effect already stands is answered without being performed again. Nothing in the page asks this way yet; the routes stay until it does.

### Fixed
- **A plugin account's calendar provider no longer depends on its bundle being named for the
  provider.** Each provider lists the directory names of the bundles that serve it: a table of
  `graph-calendar` or `microsoftmail` reads as Microsoft, and one of `google-calendar` or `gmail`
  as Google. Before, only a bundle named `microsoft` or `google`, which no bundle is, had a provider.

## [2.1.379] - 2026-12-07

### Changed
- **No lock is held while a tap's effect runs.** The executor is the one performer of a tap and
  records the outcome afterwards, so the inbox's lock covers only the read and the append of a
  response. A send whose answer the mail server lost is no longer recorded as "may have gone"
  for the owner to check: the executor reads the account's Sent before it sends that card
  again. A card that was already marked may have gone still reads so, but its check button and
  the label of it are gone, and the write contract is 21, so an older page is told to reload.

### Fixed
- The waiting scene for a conversation on its way read the placeholder and the composer at the top of the page, where a sync bar coming up above the page made it fail on a slow runner. It reads them at the page's end.

## [2.1.378] - 2026-12-07

### Added
- `nix run .#prosopon-example` builds the Prosopon example application (a counter, a keyed list with a field per row, a block) and serves it on `127.0.0.1:8788` with no deployment behind it; `web/example/run.sh` does the same from a checkout. The page is `web/src/example/main.ts`, which mounts the program through `web/src/prosopon/` alone.
- `web/src/prosopon/awaited.ts`: the content a host holds for its blocks, which a block waits for. The application's `blocks.ts` uses it.
- `prosopon::verdict`: what a host does with each of the framework's own effects while a page is hidden or let go, generated into `prosopon.ts` as `VERDICTS`.

## [2.1.377] - 2026-12-07

### Added
- **Several accounts of one plugin bundle.** A `[[plugins]]` table's `name` is the table's own (its grants' namespace, its account's cursor), and its `from` names the bundle it runs, so two Microsoft accounts on the same `authority` are two tables of one bundle. Settings writes a further account of a bundle into a new table, `<bundle>2`, `<bundle>3` and so on, with its grants in that table's namespace, and Disconnect removes the account's own table.

### Changed
- A bundle from the plugins repository is spelt `from = "plugins:<commit>#<bundle>"`, and the last segment of a `data:` path is the bundle's name. An instance file with `from = "plugins:<commit>"` is refused until it names the bundle.
- A plugin account's calendar provider is its table's bundle, not its table's name.

## [2.1.376] - 2026-12-07

### Changed
- `scripts/train.sh` runs core's settings (`core-settings`) and the signature adoption (`adopt-signatures`), and publication.yml runs the cache measure (`cache-unserved`) from the flake's `suzatary-tooling`, as typed code in `app/tooling`; `scripts/core-settings.sh`, `scripts/cache-unserved.sh` and `scripts/adopt-signatures.sh` are gone. A red nightly gate files its todo from the same program, with no child `train.sh`.
- `train table read`, `train failing`, `train locked` and `train live --ruleset` are gone, with the shell that called them.
- **The stop test that writes a question with no nudge no longer races the conversation's task.**
  The task `open` starts could read the conversation after the test's write and answer the
  question, so the stop was refused with "nothing here is being answered". The test now waits
  until that task has left the table, and `secretary.rs` shares the same wait. No product code
  changed.

## [2.1.375] - 2026-12-07

### Changed
- **A secret's value, a device's endorsement and a card's fix are taps the tab signs, like every
  other answer to a card.** The value is sealed in the tab to a one-time key that the box keeps
  for the card and destroys once the card settles, so the stored tap holds the value only
  sealed and opens for no one afterwards. The box's tap route and the settings page's last call
  to it are gone, and the write contract is 20, so an older page is told to reload.

## [2.1.374] - 2026-12-07

### Changed
- The browser side of the page framework is the directory `web/src/prosopon/` (the painter, the host, the handlers of the effects that need nothing of the application), which imports only itself and the generated `prosopon.ts` and `viewtree.ts`; `prosopon.ts` is generated from `app/prosopon` with the application's types as parameters, and `pages.ts` instantiates them.

## [2.1.373] - 2026-12-07

### Changed
- `scripts/train.sh release` cuts the release as before; its steps are now `train release` in `app/tooling`, and `scripts/release.sh` is gone.

### Fixed
- **"Trust it →" on Settings now takes you to the device controls.** The link opens Settings at
  its own address, `#/settings?at=device`, which scrolls to "This device" and focuses its first
  control, also when the page is already Settings. "Put a new key in its place →" does the same.
  Before, both linked to the top of the page they were on, so a click showed nothing.

## [2.1.372] - 2026-12-07

- Completes `msaccountsetup`: A Microsoft account set up from Settings writes its plugin table: the account setup of a bundle (address, authority choice, one consent per slot) writes the plugins table, puts the chosen authority into the grant's token and device URLs, and offers the calendar sign-in card only when the table declares a calendar grant.

### Added
- **Settings can add a Microsoft account as a plugin account.** The bundle's account setup writes the account's plugin table and roster entry, with the chosen authority in each grant's token and device URLs. A calendar sign-in card is offered only when the table declares a calendar grant.

### Changed
- A warm load of the conversations does less work after the lines' restore: the lines' index holds each node once, it scans the held lines for retired keys only when an own line asks, and the own lines' settle reads its two device rows together.
- **The store, signature, round and public-store tests are shorter and state the same checks.**
  `stores.rs` and `signatures.rs` now go through the scene combinator, and `public_store.rs`
  checks each command's outcome by the combinator's rows. `rounds.rs`, which starts no server,
  shares its steps between tests. The combinator gained a rooted, signing box, signed and unsigned
  posts and reads, a reply's raw text and headers, and the two outcomes of a command. No product
  code changed.

## [2.1.371] - 2026-12-07

### Added
- `prosopon-example`, a program written against the page framework's crates alone: a counter, a keyed list with a field per row, and a Typst block. A scene test drives it through the JSON host.

### Changed
- The plugin host's start failure is one error, and the tailscaled lookup reports an I/O failure once instead of per step.

### Fixed
- **A Google calendar with long event descriptions syncs again.** The events request now asks
  Google only for the fields the reader decodes, so the answer's size depends on the number of
  events and not on their descriptions or attachments. Before, one page of whole events passed
  the 1 MiB limit on an answer and every sync failed.

## [2.1.370] - 2026-12-07

### Added
- **A plugin account signs in from the app.** `suzatary auth` and the tapped sign-in card now
  work for an account whose `[[plugins]]` table is named for Microsoft: the code is asked at the
  grant's `device` endpoint, and the refresh token is kept under the grant the table declares for
  the slot (`PLUGIN_MICROSOFT_IMAP` takes `imap`) and under no other name. A calendar write that
  lacks the sign-in now offers that card.
- **A bundle's `[setup]` may ask a choice and a sign-in.** A setup is a link (one secret step) or
  an account (an `address`, one `choice` of a closed list, then one `consent` for each slot's
  grant). Settings does not yet offer an account setup.

### Changed
- The api tests state the lines' admission laws through one shared world (`kit`, `verdict`, `door`, `scene`), and `lines_rule.rs`, `asked_again.rs`, `own_lines.rs` and `pieces.rs` are shorter by it.
- **The lines' index holds a line's parents once.** A warm load builds it with fewer allocations.
- **A `device-code` grant declares its `device` endpoint**, the one that issues the code, beside
  its `token` endpoint.
- **An administrator's approval is its own class for a plugin grant.** A refusal that names one
  reads as the administrator's, as the token store's does, and no tap offers a retry for it.
- **The connection and Google sign-in tests are shorter and state the same checks.** The two
  suites that cover connection cards and "Sign in with Google" now go through the scene
  combinator of `secretary.rs`. The combinator gained a second named writer, the tap and
  dismiss steps, a reading step, the overview's lines and a length check. No product code
  changed.

## [2.1.369] - 2026-12-07

### Changed
- The digest and signature tests of the stores crate state their checks through one small module (`tests/scene.rs`: `claim` and `each`), and their worlds through one-line steps.
- The page framework's vocabulary between a page and its host (`Effect`, `Input`, `Reply`, `Sub`, `Slot`) is the crate `prosopon`, which depends on no crate of this application; `context.toml` names the framework units and the context guard refuses a dependency from one on any other unit.
- **A tap is the tab's own object.** Tapping a card to perform it, dismissing it or dropping its
  coding session is now a signed object the tab keeps and sends as it sends a line, so a tap
  made with no signal waits on the device and goes when the signal returns. The card says
  "Tapped 14:02 · not at the box yet", then "at the box", and says "sent" only when the box
  records it; a tap the box refuses stays on the card in the box's words until you tap again.
  The routes for these taps are gone, and a page of an older build is told to reload.

## [2.1.368] - 2026-12-07

### Changed
- The server tests have one scene combinator (`common/scene.rs`), and `secretary.rs` states its tests through it.

## [2.1.367] - 2026-12-06

### Added
- **`suzatary mail move-grants` moves a plugin account's stored sign-ins.** For each account on
  `sync = "plugin"` it writes the refresh token of each slot of its token file under the grant its
  table declares for that slot, unless that name is already set. It prints names and counts, never
  a value, and a second run writes nothing. A calendar grant not declared for `send` is named.

### Changed
- **The stream's first answer waits for less.** The worker ends a task after it starts each question, so a later question's decode no longer delays the lines' restore; the lines' log is read from the device while the core loads; and the stream's blocks are stamped as used after they are read, not before the answer.

## [2.1.366] - 2026-12-06

### Added
- **A plugin account is watched, swept and searched as a Microsoft account is.** `mail idle`
  waits on an account with `sync = "plugin"` over a session on its table's `imap` grant. The junk
  digest reads its Junk through its plugin, and `search_older` asks its plugin for older mail and
  lands the answer read in the older leaf of each folder the answer names, never in an inbox
  leaf. A plugin account's folder may not be named `older-…`.

### Changed
- **A Junk message's handle is an `id`, not a `uid`.** `junk_digest` rows carry `id` and
  `junk_show` takes it: `uid:<n>` for a Microsoft account, `sha256:<16 hex digits>` of the
  message's bytes for a plugin account, whose answer carries no UID.

## [2.1.365] - 2026-12-06

### Changed
- **The worker fetches and checks the box's fold.** The page no longer runs the fold's decoder: the worker answers the box's own text once it has accepted its shape, and the page parses it once.
- **The worker opens the stores' event stream.** The page no longer decodes a frame of `/api/stores/events`: the worker reads it and says a store's name and whether its heads moved.
- **One executor performs every tap.** The tap, dismiss and drop routes now write the owner's
  tap as an object of the inbox and perform it through one function; a loop on the box also
  performs the taps a tab posts. After a restart it reads Sent for a held mail card before it
  sends, so a send the dead run made is recorded as found, not sent twice. A card answered this
  way reads as sent, "already sent, found as mail:<hash>".

## [2.1.364] - 2026-12-06

### Added
- **A plugin account sends, shows its sign-in and keeps its calendar through its table.** An
  account with `sync = "plugin"` sends through the `[submission]` of its `[[plugins]]` table,
  signed in by the grant that table declares for sending. Its sign-in state is the state of the
  table's grants, which a grant takes by the last word of its name (`PLUGIN_MICROSOFT_IMAP` is the
  account's `imap`), so the card that asks for a sign-in no longer reads a token file for it. A
  table named for a calendar provider keeps that provider's calendars: a table named `microsoft`
  reads the account's Graph calendars under its `calendar` grant and writes a tapped event under it too, which then must be declared for sending as well as reading. A
  table that names no provider keeps its calendars at Google.

### Changed
- **A load of the lines' snapshot clones fewer names.** A replica holds its nodes in a vector sorted
  by name, so building one clones no name, and each distinct name and key of the lines' snapshot is
  parsed once and cloned after. A native load of 20,000 lines fell from 56.9 to 46.4 ms; the
  browser scene's `row_of` did not change within its spread.

## [2.1.363] - 2026-12-06

### Added
- **The inbox is a store a tab writes, taking the owner's tap.** `POST /api/stores/inbox/objects`
  takes a `Tapped`, `TappedDismiss` or `TappedDrop` change that a trusted device signed, of a
  proposal the box holds, and answers a retry as held. It refuses every other kind of change, and
  the perform of a card that sends mail signed by the root key. No page posts one yet and the
  tap, dismiss, acknowledge and drop routes are unchanged: the box does not perform a posted tap
  until the executor of the next stage.

### Removed
- **Core's six copies of the bundles' tapes and the test that parsed them.** Each bundle keeps its
  own tape in its repository, where `plugin check` runs it against the real component. A parse
  test of the tape format now also covers `window = N` and a step that replaces a folder and adds
  an arrival.

## [2.1.362] - 2026-12-06

- Completes `testweight`: We hold the existing tests to the rule AGENTS.md section 8 already states, one crate per pull request, largest first (the CLI's tests, then api, stores, the script guards, server). We keep a standing test only for what is complicated or costly to get wrong: merge and fold laws, orders and concurrency, migrations and stored formats, security and privacy boundaries. We delete a test of a simple transform, a test of what a type proves, a test another test covers, and a test that only reads a script's text. We fold a test copied per case into one test that loops over its cases. We keep one test world in the shared test kit. Each pull request lists what it deleted by class and what it kept, with the line count before and after.

### Added
- **A mail account can be read by a `mailbox` plugin.** An account with `sync = "plugin"` names a
  `[[plugins]]` table (`plugin`), its `inbox_folders` and its `kept_folders`. `suzatary sync`
  loads the table's component, runs it over the server its grant names (the public internet,
  checked against the web's roots, signed in as the account's address), and lands its answer
  through the provenance law into the account's maildir in the same landing as every other
  account. The plugin's cursor is kept only when its batch was written. `suzatary plugin sync`
  does not run such a table, and an account that names no declared table stops the instance
  from opening.

### Changed
- **The lines' skeleton is placed without a set of names when it is filled whole.** A warm load of
  the lines into an empty replica no longer collects every touched name before it places each
  line's heads and what it lacks. The hold's loop fell from a median of 183 ms to 98 ms per load of
  13,000 lines.
- **Fewer tests in the api, server and io-chains crates, and two unread vectors gone.** The
  `standings.json` and `blocks.json` web vectors and their tests are deleted: no web test read them.
  Three tests that another test already covers are deleted, and io-chains uses the test kit's
  `Fixed`, `At` and `ada()`.

## [2.1.361] - 2026-12-06

- Completes `lazysync`: Lazy sync by hash: a small eager skeleton (the DAG of hashes and headers, each with its size), content fetched on demand by hash, cached as immutable on the box and in IndexedDB, prefetched by recency, folds memoised per node; the tab sums the sizes it lacks and shows the pull as a progress bar (bytes done of bytes needed, per store), and today's whole-store pulls report their total size with the first piece so the bar works before the later stages.

### Added
- **A tape scripts a world that changes between runs.** A `[[steps]]` entry may carry
  `[[steps.answers]]` (a URL answered anew), `[[steps.folders]]` (a mailbox folder replaced under a
  new `uidvalidity`) and `[[steps.arrivals]]` (mail that arrives), and may say `window = N`, a bound
  on what the run answers. A message may carry its `uid` and `date`. At the top, `fails = "words"`
  says the first run fails, as a lapsed grant makes it, and `fixpoint = "last"` says the first
  listing stops part-way, so the idempotent law is asked after the last step.

### Changed
- **The scripted IMAP server answers a search by its keys.** `SINCE`, `BEFORE`, `FROM`, `TO`,
  `SUBJECT` and `BODY` match as RFC 9051 reads them, and a tape's mailbox no longer answers every
  message to every search.

### Removed
- **A todo chain and the inbox are no longer pulled whole.** The box no longer answers
  `GET /api/<chain>/objects` (nor the bare `GET /api/objects`) or `GET /api/stores/inbox/objects`;
  the tab has pulled both as a skeleton and fetched their words by name since stages 4 and 5. The
  answers of the topics' and the asks' `GET /api/stores/<store>/objects` no longer carry
  `untrusted` and `root`, which only a chain's whole answer filled. A page of before stage 5 that is
  still open stops reading these stores until it reloads, and loses no act it sealed.

## [2.1.360] - 2026-12-06

### Changed
- **The lines' restore is marked inside.** The worker's timeline names `restore read` (the log read from IndexedDB) and `restore taken` (the core loaded from it), so a scene can say which half of a restore holds its time.

## [2.1.359] - 2026-12-06

### Changed
- **The Typst part's keyed placement takes its moves from the painter's rule.** `viewtree::stays` is the painter's longest-run rule over keys, the views module exports it as `keyed_stays`, and `web/src/typst/place.ts` moves only the nodes it does not name. The TypeScript copy (`algebra/reconcile.ts`), its two test files and the unused `instant` and `daysBetween` of `app/time.ts` are deleted.

## [2.1.358] - 2026-12-06

- Completes `inheritedprice`: A todo can name the todos it needs, and a needed todo is never shown as less urgent than a todo that waits on it: its price in the list is the lowest of its own and of every todo that needs it, through any number of steps. A todo whose needs are open is shown as waiting, and its urgency goes to what it waits on. The total fulfillment still counts each todo at its own price. A cycle of needs is refused when it is written.

### Changed
- **The todo pages show a todo's shown price.** A todo is shown at the lowest of its own price
  and the price of every open todo that waits on it, through any number of steps, and the list
  orders by that price, as `todos open` does. A raised row and the todo page name the todo that
  raised it and keep the own price on hand; a todo with an open need carries a "waiting" mark.
  The total fulfillment still counts each todo at its own price. A todo named by its genesis in
  `waitingOn` is not followed on the device, which holds no store's genesis.
- **A todo chain is pulled as a skeleton, and its objects' words are fetched by name.** The box
  serves `GET /api/<chain>/skeleton`: each object's name, parents, size and header (the todo, the
  instant, the actor, and which register the event writes). The tab fetches the literals from
  `…/content` into the device's content rows, the structure and each register's frontier first,
  and a reading of a chain answers only when the core holds every literal a fold reads, never a
  reading of part. A chain the box cannot be asked the rest of is read as a failure; the others
  still read.
- **The lines, the inbox and the chains share one fetch loop and one claim on the content rows.**
  The chains join the one sweep of the device's content, which waits until the chains served are
  named and every store has heard the box.
- **A device holding a chain in the earlier form loses no act.** The earlier copy is kept aside
  whole. Every write it holds that the box has not taken, and every one the box refused, is
  carried with its answer into the new form and kept on the device first. The exchange posts them;
  the earlier copy is let go once none of them waits to be posted. Its rows are pulled again as a
  skeleton. `GET /api/<chain>/objects` stays, with the inbox's and the stores', until stage 6.

## [2.1.357] - 2026-12-06

### Added
- **One sign-in to an account serves every bundle that reads it.** A `[[plugins.grants]]` table
  with no `flow` names a grant another plugin of the instance declares, and uses its sign-in for
  its own purpose, places and parts.

### Changed
- **An authorization-code grant names the `parts` it needs.** A sign-in asks the provider for only
  those parts, and fails with "sign in again" when the kept grant lacks one.

## [2.1.356] - 2026-12-06

- Completes `mailrows`: The mail page lists its inbox without reading every message whole
- Completes `calendarinvite`: The secretary can propose a calendar invite: calendar_event takes attendees and adds a Google Meet link, and the owner's tap sends the invite from that Google account.

### Added
- **The secretary can propose a calendar invite.** A Google `calendar_event` act takes `attendees`.
  The card lists them before the tap; the tap adds a Google Meet link and sends the invitations
  from the owner's Google account. An event without attendees is written as before, and a stored
  act without them reads unchanged. A Microsoft event takes no attendees.

### Changed
- **The mail list reads the same rows as before; the plan's mail line is closed by a measurement.** A list of 50 over 3,000 generated messages takes 58 ms, and notmuch's two calls are 59 ms of it, so the 50 file reads are under the noise. No memo or header-only path was added. `measure_one_list_over_a_generated_maildir` in `io-mail` (run by hand with `--ignored`) prints the figures.

## [2.1.355] - 2026-12-06

### Changed
- **The unit tests of the cli, plugin, health, services and io-mail crates are lighter.** Per-case
  tests are folded into one looped test per law, and tests that only checked a pure transform, a
  fact a type proves, or what another test already asserts are deleted. The test kit
  (`suzatary_testkit::world`) now holds the fixed entropy, Ada's address, the Gmail account, the
  vault fake and the one-chain deployment that several crates each wrote; those crates use it.
- **A cloud session starts with its build warming.** A `SessionStart` hook prefetches the flake's
  inputs and builds the wasm modules and the cargo tests in the background (`app/target/session-start.log`).

### Fixed
- **A tape no longer lends a grant's client id and client secret to the component as links.**

## [2.1.354] - 2026-12-06

- Completes `memorydigest`: Memory digest, the rest: the stage 7 decision (a fresh call per turn) from a week of measurements (docs/MEMORYDIGEST-PLAN-2026-10-06.md).

### Changed
- **The memory digest's last open item is closed without code.** A model's turn is already
  written only with what it carried: `LineEvent::answered` takes an `Answer`, whose fields are
  private and whose two constructors require a carry, and `LineEvent::write` takes `Plain`
  lines, which hold no model turn. The note in `docs/APP.md` says so.
- **A memoised reading is keyed by a version.** `store::Version` names the stores a reading reads, each at its heads, and an optional argument; `store::memoised` takes it in place of one store. The overview's inbox asks use it; its build is read each time, since it reads the instant.
- **The dock erasure law keeps an older desk's counterexample as a fixed case.**
- **The unit tests of nineteen crates are lighter.** Per-case tests are folded into one looped
  test per law, and tests that only checked a pure transform, a fact a type proves, or what
  another test already asserts are deleted. Every test of a stored format, a privacy or security
  boundary, an order or a fold law stays.

## [2.1.353] - 2026-12-06

### Changed
- **A bundle declares how its account submits mail.** A manifest may hold `[submission]`, either
  `kind = "smtp"` with `endpoint`, `security` and `grant`, or `kind = "raw-post"` with `url`,
  `field`, `encoding = "base64url"` and `grant`. The grant must be declared in the same manifest,
  be for sending, and reach the endpoint or the url; a manifest that breaks one is refused with
  words that name the key. The core's Gmail send is now such a submission, sent by one function
  for both Gmail accounts, with the same sorting of a send that did not go from one that may have.
- **The gate's web bundle steps and the browser modules read only what they build from.**
  `build-web` and `nix-web` are kept by `web/`, the scripts and the flake files, so a change to
  `.github`, `context.toml` or a root document no longer runs them. The flake's wasm sources
  leave out the library crates no browser module depends on (`plan`, `secretary`), and a guard
  checks that list against `cargo metadata`.
- **A plugin call is lent its grants' names beside its links.**
- **The in-source tests of eight crates are fewer.** Tests that restate a transform, a type or
  another test were removed, and per-case copies became one looped test for each law. No product
  code moved.
- **A page reads its flags and its inputs by the same reader as its answers.** The views module
  no longer parses a flag, an input or a reply into a generic value first. This removes the
  generated reader of each flags type and of each envelope, so the views module is smaller and
  starts faster. A page's flags must now name every field of its type, a nullable one included,
  as the painter has always written them.

## [2.1.352] - 2026-12-06

### Changed
- **The inbox is pulled as a skeleton, and a card's words are fetched by name.** The box serves
  `GET /api/stores/inbox/skeleton`: each inbox object's name, parents, size and header (its
  proposal, and for a response its phase). The tab fetches the literals it reads from
  `…/inbox/content` into the device's content rows, the open proposals' first, and a reading of
  the inbox answers only when it holds every literal a fold of it reads, never a reading of part.
  The inbox's content rows are kept and dropped with the lines' by one sweep, once both stores
  have heard the box.
- **A device holding the inbox as whole objects reads it again once.** The inbox's stored form is
  new. A copy of the earlier form is kept aside on the device, not read and not dropped, and the
  inbox is pulled as a skeleton from nothing. `GET /api/stores/inbox/objects` stays, for the
  box's own tests, until the chains move.

## [2.1.351] - 2026-12-05

### Changed
- **`plugin check` hosts every world a bundle uses, and a tape declares its grant.** The check reads
  the world from the component: a `sync` export runs as a `source`, a `pull` export as a
  `mailbox`. A tape may declare the grant a run is given (`reach`, `headers`, `servers` and
  `[[grants]]`, read by the code that reads an instance's `[[plugins]]` table), a `[mailbox]` (the
  user, the ask and the folders a scripted IMAP server holds) and `[[steps]]`, further runs from
  the cursor the one before left, each with the `items` it answers or the `fails` words its error
  says. A grant's token endpoint is answered by an ordinary `[[answers]]` entry. The four laws
  hold for a mailbox, with a message admitted by the provenance law in place of an item admitted by
  a schema; a new law, `steps`, holds a tape's scripted runs. Every tape that existed still reads.
  The scripted IMAP server is always built now, so the `scripted` cargo feature is gone.
- **A day that does not read is refused in one wording.** The routes and the secretary's verbs that
  take a day (`day`, `since`, `from`, a deadline) say `<name> must be YYYY-MM-DD, got <text>`.
- **A page's asks stay in the views module.** The module keeps each ask a page
  writes and gives the host a number. The host hands the number back with the
  answer. Handing back a number the page no longer holds, such as an answer
  that arrives after its source stopped, steps nothing. The module no longer
  prints or reads a page's asks, so the views module is smaller and loads
  faster.

### Removed
- **The private merge train is gone.** `scripts/train.sh` keeps four verbs: `nightly`, `live`,
  `live --ruleset` and `admit`. `build`, `land`, `record`, `publish`, `check`, `gate`, `bisect` and
  `set-aside` are deleted with the gate branches, the publication of landed commits and their
  guards. A pull request lands through core's merge queue, and the box judges its live half.

### Fixed
- **A test of a lost round no longer fails when the conversation's task reads early.** The task
  that opens a conversation keeps reading it, so it may retry a dead holder's round before a
  tab's next question lands; the test now asserts that each answer follows its question rather
  than one fixed order.

## [2.1.350] - 2026-12-05

### Changed
- **The api and stores test suites are lighter.** Tests that only printed a timing, tests another
  test already covers, and copies of one test's set-up are gone. The test kit now holds the
  counting entropy, the stopped clock, the owner and the seeded shuffle that the suites shared.
- **The standing tests of the script guards, the server's web vectors and the
  chain stores are lighter.** Per-case copies are one looped test, the four
  ignored scale measurements and two tests that only read a script's text are
  gone, and each suite writes its shared world once.

## [2.1.349] - 2026-12-05

### Changed
- **A plugin's mail grant signs in with a token it mints, and keeps a rotated refresh token.** The
  IMAP and SMTP doors take a password or a bearer, and the host reads a grant's stored value into
  one in one place: a `device-code` grant now signs in to its mail server with an access token
  minted from its refresh token, not with the stored value itself. When a token endpoint returns
  a new refresh token, the host writes it back under that grant's own name, for `device-code` and
  `auth-code` grants alike; a sign-in that fails writes nothing.
- **The CLI's tests are lighter.** Tests that only read a script's text, repeat another test, or
  copy one law per case are gone or looped, and the shared test world holds the one login and
  deployment many files wrote again. No product code changed.

### Fixed
- **A link to a workspace's home no longer reads the secretary as that workspace's page.** The
  desk takes the workspace a person is in by the page they stand on, and a secretary about nothing
  stood for the todo list, so a held secretary could focus a workspace the person's own page was
  not in. The secretary's erasure law now keeps its failing seeds.

## [2.1.348] - 2026-12-05

### Changed
- **A `device-code` grant gives a bearer token for a `fetch`.** A bundle declares the flow as a
  table (`kind = "device-code"`, `token`, `client-id`, `scope`), and the host trades the grant's
  stored refresh token for an access token at that endpoint. A token endpoint that is not https or
  loopback is refused when the manifest is read. The bare word `device-code` is no longer a flow.
- **The merge gate keeps `build-web` and `nix-web` by the content of the modules the bundle loads.**
  Like the web tests and scenes, the two steps read `web/` and the wasm modules and the wire that
  `web-inputs` makes, by content, and no source under `app/`. A Rust change that leaves those
  outputs equal runs neither step; a moved output, a change to a script that builds the bundle, or
  an output the gate cannot name runs both.
- **A write refuses a wait that cannot be followed.** A `waitingOn` that names a
  todo of its own chain as `todo:<chain>/<id>` is refused if the chain holds no
  such todo, if the todo names itself, or if the todo it names already waits on
  it through open todos. The check is one function, `suzatary_todo::waits`,
  called by `build_todo` and `update_todo`, so the CLI, the web routes and the
  secretary's cards refuse alike. Other text in `waitingOn`, and references into
  another chain, are not judged. Waits already on a chain are read as before.
- **`todo show` prints the price the list orders by.** Its answer gains
  `reading`: `Own`, or `Raised` with the percent and the todo that waits on it,
  read from the same list `todos open` prints.
- **The live smoke no longer waits 60 s on a store with no open todo.** The pages
  scene opens a todo page if there is one, and otherwise says so and goes on. The
  tree half runs it over fixtures of each state a store can be in
  (`suzatary-dev fixture-chain --stock`).

## [2.1.347] - 2026-12-05

### Changed
- **The bar is the root's crumb row.** It shows as many destinations as its
  room holds, so a wide screen shows all eight and a phone shows four and
  More. A tap on a destination returns to the pages opened there, and a reload
  or a link restores the tiles of every workspace.
- **Back is a log of whole trees.** A focus on a tile that is already drawn
  replaces the entry, as a resize does. A new page, a switch of workspace and a
  crumb that brings a hidden tile into view add one. The log keeps no scroll or focus: a page Back returns to is a tile
  kept by the host.

## [2.1.346] - 2026-12-05

### Added
- **Plugin contract 0.6.** `fetch` takes a request: a target and headers. A target is a
  URL, a link credential, or a URL sent with the bearer token of a named grant. The host
  links 0.4, 0.5 and 0.6 together, and `app/wit/v0.5/plugin.wit` is 0.5 unchanged.
- A plugin's manifest declares what its requests may carry. `headers` lists the header
  names it may send, and `Authorization`, `Cookie`, `Host`, `Proxy-*` and the
  hop-by-hop headers can never be listed. A `[[plugins.reach]]` table limits an origin
  to path prefixes. A request outside them, a header or a grant the manifest does not
  declare, and a grant whose purpose or places do not cover the URL are each refused
  before anything is sent, and the refusal names the cause.
- A grant's flow is a table: `auth-code` (the authorization code with PKCE; endpoints,
  client names, consent parameters and the parts with their scopes) or `jwt-bearer`
  (a service account's key signs an assertion). The host signs in with the flow, adds
  the token as `Authorization` only to a URL the grant reaches, and withholds an answer
  that echoes the token. A `password` or `device-code` grant gives no bearer for a fetch.

### Changed
- The authorization-code flow and PKCE move from `suzatary-google` to the new unit
  `suzatary-grant`, which also holds the JWT-bearer flow and the parts of a consent. A grant
  that sends a bearer token is refused when the manifest is read if its origin is neither https
  nor loopback. Google's endpoints, parts and scopes are the data in
  `app/google/src/google/grant.toml`. The stored grant line, the secret names and the
  consent URL are the same as before.
- `PluginUrl` moves to `suzatary-health`. Percent-encoding moves from `suzatary_google::url` to `suzatary_base::form`.
- **The merge gate keeps the web tests and the scenes by what they load.** A web
  unit test is kept by its own TypeScript and by the content of the generated
  wire and of the wasm modules its files name; a scene, by its TypeScript and by
  the content of the wire and the modules its page loads. The Rust sources that
  build them are no longer in their keys, so a change to a Rust crate runs no web
  unit unless the wire or a module changed.

## [2.1.345] - 2026-12-05

### Changed
- **The rules for the device's rendered blocks are the core's.** The worker's table of Typst
  HTML, the check that the box answered a key twice differently, the rows a join writes and
  deletes, and the rows a compaction lets go are decided by `Blocks` in the browser module, and
  the TypeScript only reads and writes the device's rows. The stored rows keep their bytes.
- **The command palette is a program of the pages module.** The palette and the
  shortcuts sheet are Rust (`palette.rs`, `sheet.rs`), the ranker is `rank.rs`,
  and the TypeScript that ranked and drew them is gone. The rows and their
  order are the same.
- **A deploy re-pins a plugin component that was built again.** When only a
  bundle's component digest differs from its pin, and its schema digest and
  its contract match the pin and the running bundle, `plugin admit` admits it
  and writes the instance with the new digest. `scripts/deploy.sh` carries that
  file like an `--instance` file and prints the old and new digest. Any other
  difference refuses as before.
- **A wording pass over the reader-facing text.** In the README files, the
  guides and `AGENTS.md`, a document, a plan or a number no longer acts. We
  say what we did, or a program acts. `AGENTS.md` now states the rule with an
  example. No code, behaviour or stored text changed.
- **The secretary is one stream.** Every new round goes to the default
  conversation. The New topic page and button are gone, and so are the
  `secretary topics carry` and `secretary topics backfill` verbs, whose work is
  done on this deployment. A page from before this change is refused with 426
  (`CLIENT_MIN` is 18).
- **A topic write made offline survives a new epoch of the topic stores.** A tab
  keeps each topic write until the box holds its events. When a store starts
  over, the tab lets those events go and plans each write again over the new
  reading, in the order it was made.

### Fixed
- A block the box answered twice differently is no longer written back when the box answers it
  again, and is never answered from the device's row after the worker's table lets the key go.

## [2.1.344] - 2026-12-05

### Changed
- **The header's rules run in the views module.** The stale banner and its three sentences,
  the unsent toast's step (what is said about acts the box has not taken, once per todo and
  state, and when to step again), the live line's words, the bar and the More sheet drawn from
  the desk's destinations, and who `/api/me` says this tab is, moved from TypeScript to
  `app/pages` (`stale.rs`, `outbox.rs`, `link.rs`, `nav.rs`, `header.rs`, `login.rs`). The
  sentences keep their words. The shell keeps the DOM, the Retry act, the timer and the painter
  that draws a part only when it moved. Nothing stored on the device changes.
- **The pages read every answer with a smaller reader.** A page now reads the
  box's answers through the Prodrome's `FromJson`, which reads a checked tape
  of the JSON, and no longer through serde's `Deserialize`. The views module is
  about 987 KB smaller (4,882,296 to 3,895,405 bytes) and 81 KB smaller after
  brotli (846,962 to 765,634 bytes). The answers a page shows are the same.
- The Prodrome moves from `7049bdd0` to `955b7440`. This brings `prodrome-json`
  (the tape reader and `#[derive(FromJson)]`), a group of objects admitted
  whole or not at all, the one list of several stores, a check of the objects
  a DAG does not hold yet, and the digest's water marks.
- A device-code consent card is three arms of `ProposedAct` (`auth`,
  `auth_send`, `auth_calendar`) in place of one untagged arm. The JSON is the
  same.
- The typesetter's name carries the new revision, so each kept render's key
  changes once.

## [2.1.343] - 2026-12-05

### Added
- **A `mailbox` world at plugin contract 0.5.** A plugin of that world pulls mail through a
  read-only IMAP session the host opens under a grant the plugin's manifest declares (`list`,
  `examine`, `search`, `fetch-peek` and `idle`, and no command that changes the server), and
  returns messages with the folders and windows it searched. The host links contracts 0.4 and 0.5
  together; the calendar plugin is rebuilt for 0.5. A later release drops 0.4.

### Changed
- The gate's cargo runner and the end-to-end runner keep their per-part times in one record per step (`scripts/durations.sh`), which drops a time kept for an executable that no longer exists. The end-to-end times now sit beside the gate's other kept times, also in a direct run of `scripts/web-e2e.sh`.
- The browser modules build in three layers: the third-party crates (`suzatary-wasm-deps` and the `-dev` one, shared), each module's model crates (`suzatary-wasm-libs`, `suzatary-views-wasm-libs` and their `-dev` pair) and the module. An edit to a browser crate rebuilds only that module. `suzatary-views-wasm-deps` and `suzatary-views-wasm-dev-deps` are gone.
- **The worker's reading session takes its rules from the core.** Three rules that
  `questions.ts` decided now run in `app/wasm`: which chains moved since the reading set
  was last named (`Session`), the conversations list's fetch-and-read-again loop (`Relist`),
  and what a conversation asked for by name is when the device does not hold it yet (`seek`).
  A window also asks the core which of the box's cards the page already holds. The worker
  still holds the transport, and nothing stored on the device changes.
- **One lander writes every message into a maildir, and the provenance law stands in front of it.**
  The lander and the maildir leaf moved from `suzatary-io-mail` into the plugin host. A message
  reaches a file only when its bytes are bytes the host received in the same call (an IMAP literal,
  or a base64url token of a body `fetch` returned); a message made up, changed, cut short or kept
  from an earlier call is refused by its place in the answer, and the pull's cursor is not
  released. The Microsoft pull, the backfill and the search of older mail write through the same
  door.

## [2.1.342] - 2026-12-04

### Fixed
- **The held-question browser scene reads its box at rest.** The scene that
  checks a reader who scrolled up is not moved by a new answer measured the
  question's place while the sync bar was drawn or an answer's blocks were still
  arriving. It now waits for the page to show no sync bar and every block drawn
  before each reading. The page is unchanged.

## [2.1.341] - 2026-12-03

### Added
- A submission is declared data: a `Submission::Smtp` holds an endpoint, how its connection is
  secured (`STARTTLS` or TLS from the first byte, the certificate pinned or not) and the grant
  admitted to send there. A grant that is not for sending, or does not reach that server, never
  becomes one.

### Changed
- Microsoft and the local Proton Bridge send through one SMTP conversation. The grant's flow picks
  the AUTH mechanism: `PLAIN` for a password, `XOAUTH2` for a device-code token. `SMTPUTF8` and
  `BODY=8BITMIME` go on `MAIL FROM` only when the message needs them and the server offers them.
  Microsoft's connection is now made by this code too, with a one-minute connect timeout, `EHLO
  localhost`, and the Bridge's reply handling; the Bridge's timeout rises from 30 seconds to one
  minute. An endpoint declared public refuses an address on this box, and the Bridge's declared
  loopback refuses any other.
- IMAP and SMTP share the endpoint's dial and TLS handshake. A connection to an IMAP server now
  gives up on an address after one minute instead of the system's connect timeout.

### Removed
- The `lettre` SMTP transport and its `rustls-tls` and `hostname` features; the crate stays for
  addresses and envelopes.

## [2.1.340] - 2026-12-03

### Changed
- The e2e fixture is the cargo build's (`scripts/app-build.sh --fixture`), which the gate's `build` step builds and the e2e lanes compile over master's kept build, instead of a Nix build of the workspace that each e2e lane waited for.
- A pull request's `pr-nix` lane builds none of the deploy's outputs itself: a `build (app)` job builds the binary and the plugins while `build (web)` builds the web modules, and the lane imports both.
- The gate's store keeps the flake's inputs, so the guards stop fetching them on every run.
- The gate's test pool starts its test executables longest first, by the times the last train's gate recorded, instead of in cargo's package order.
- The sync bars' rules are now the core's: how many bytes a pull brings and how many came, what a fetch has asked for and settled, and the sentence of each bar (`Syncing the inbox · 2 of 40 KB`). The worker keeps each store's sync in the core and tells the page the lines to draw. A pull whose last piece leaves nothing lacking now hides its bar at that piece, not at the next message.
- The sentences of what this device left out are now the core's: the line over the joined readings, and the words of a copy that is behind, does not read, or is partly kept aside. A reader tells the cause, and the core finds the words and whether a reset cures it.
- The live line's heads (`live — heads 3f09bafc200d…, 2 more`) are worded by the views module.

### Fixed
- The publication run's push job fetches the served paths over HTTP/1.1, after a NAR from cache.nixos.org broke mid-stream over HTTP/2 and the resumed download was refused (416).

## [2.1.339] - 2026-12-03

### Fixed
- The publication workflow now pushes every built output to the binary cache. It left out the plugin-check output, so that output was built and never pushed.

## [2.1.338] - 2026-12-03

### Added
- A plugin's manifest declares grants by name in `[[plugins.grants]]`. Each grant has a flow
  (`password` or `device-code`), a purpose (`read`, `send` or both, never empty) and one place: a
  server from the plugin's `servers`, or an origin from its `origins` with path prefixes. The file
  is refused when a grant reaches past its plugin's places or namespace.

### Changed
- A device keeps each rendered answer block beside a record of the keys whose words it copies: the slots the box names in its answer, and the turn the device draws it for. It forgets the block once its purge lets go of the last of those keys, so a block rendered under older redaction rules now goes with its slot's erasure or reseal, and a block kept by an earlier build goes at the next compaction.
- The box names every turn of a conversation that says a block when it renders that block, not only the first.
- The read-only IMAP session opens only on a grant that admits a read at its endpoint. A send
  grant, or a read grant for another server, is refused before any address is resolved. The
  sign-in reads the grant's value under its name and signs in by its flow: `LOGIN` for a
  password, XOAUTH2 for a device-code token. The built-in Microsoft pull, junk sweep, older
  search and backfill hold the box's own read grant on `outlook.office365.com:993`.
- What a plugin is allowed (its name, origins, servers, links and grants) is `Allowed`; `Grant`
  now names one authority.

## [2.1.337] - 2026-12-03

### Changed
- The Typst editor's rules are one Rust step (`app/pages/src/editor.rs`): it takes what the textarea and the worker say and returns what to draw and what to ask. The TypeScript keeps the textarea, the worker and the two-second guard.

### Fixed
- A completion taken from the editor's menu now reaches the page's text at once, not only at the next keystroke.

## [2.1.336] - 2026-12-03

### Changed
- The held-question scroll scene of the secretary end-to-end test now reads the box at rest after the wheel, so a scroll still in flight no longer fails it.

## [2.1.335] - 2026-12-03

### Changed
- The web app no longer carries its own copy of the todo list rules (`todo/todos.ts`, `term.ts`, `conflicts.ts`): the Rust page holds them, and the fold vector is now checked against that page.

## [2.1.334] - 2026-12-03

### Changed
- The rules of the rows a device keeps of its own lines are now the core's: the key of a refusal or a wait the person was told of, the joins of the told set and of the refusals acted on, and what a settle lets go of each row. The web app only reads and writes the rows, under the device's lock, and wakes the other tabs. The rows keep their bytes.

## [2.1.333] - 2026-12-03

### Changed
- The tab's two readings that filter, the decisions of a chain and the asks a page draws, are filtered by the core's module instead of by the page's TypeScript. The pages show the same decisions and asks. The Inbox's and Settings' asks now arrive one message later than the tab's change, because the module answers them.

## [2.1.332] - 2026-12-03

### Changed
- What the device's readings left out is joined by the core's worker module, which keeps each reader's last reading and tells the page the join when it moves; the key the tab keeps the box's folds under and the choice of which running pages a drawing of the tiles keeps are answered by the views module. The web app keeps no copy of these three rules in TypeScript.

### Fixed
- The history end-to-end scene no longer fails when a reading lands after back: it compares the list without the tree's `data-at`, the instant of the reading that priced it.

## [2.1.331] - 2026-12-03

### Changed
- The plugin host has a read-only IMAP session (`suzatary_plugin::imap::Session`): it can list, examine, search, fetch with `BODY.PEEK` and idle, and has no command that changes the server. Each literal it reads is recorded for the provenance law. Its endpoint refuses an address on this box that the account does not declare, and a certificate that is not the declared pin, before the greeting. No plugin world uses it yet.
- The routine Microsoft pull, the backfill, the junk sweep, the search of older mail and `suzatary mail idle` read through that session. Every pull now `EXAMINE`s its folder; the routine pull then `SELECT`s a folder only when it owes `\Seen` flags for mail read on the box, and refuses to store them when the folder's UIDVALIDITY changed in between.
- The Proton Bridge's SMTP submission checks its pinned certificate with the host's `Pin`.

## [2.1.330] - 2026-12-03

### Changed
- The core reads a conversation's and a mail's words once into text, references, held values and web addresses, and the page only draws them. The tab keeps no copy of the reference or held-value grammar, so the two can no longer disagree.
- A placeholder in the box's spelling now becomes a chip whatever text stands where its handle goes. The tab used to check the handle's shape too; the box still reads the handle when the chip is tapped, and refuses one it did not print.
- Five durations in the mail cache, the server's file watcher and three tests are written in minutes, as the newer clippy asks, so workspace clippy passes again. No behaviour changes.
- What a tab says about the writes the box has not taken, and what a hand-over does after a post that got no receipt, is now decided by the core (the wasm module's `Telling`). The web app's hand-over only signs, posts and keeps answers. The sentences, the once-only rules and the keys the device keeps for what it said are unchanged.

## [2.1.329] - 2026-12-03

- Completes `forgetbykey`: A sweep forgets what was rendered under a key by the key, not by deriving it again from the words

### Added
- **A plugin bundle declares its setup in its manifest, under `[setup]`.** The setup names a
  group, a title, the origins its first table allows, one `label` parameter and one `secret`
  step with the words its card shows. The host parses it once and refuses, by name: an unknown
  key, a group outside the closed list, a secret outside the plugin's `PLUGIN_<NAME>_` names,
  a text over 2 KiB, and a step kind, parameter kind or `send` purpose that is not hosted yet.

### Changed
- **Settings offers the calendar because the release ships its bundle.** The calendar's
  Connect card, its secret card and its connection read their words from
  `app/plugin-ics/plugin.toml`, and the host keeps no calendar template of its own. The cards
  read as before. The box now also draws a removal's and a grant's card for the tab. The tab's
  inbox list, which does not hold the release yet, names a calendar's Connect card "the Work
  link" instead of "your Work calendar".
- A block that the box renders while a model's answer is still streaming is no longer kept on disk, because no slot holds its words yet. The box renders it again, and keeps it, once the answer is written.
- The upgrade empties the box's and each device's cache of answer blocks once, because a block kept before this release has no record of whose words it copies.

### Fixed
- An erasure now forgets every answer block the box rendered from the erased words, whatever version of the redaction rules or the renderer made it. The box records, beside its render cache, which slot's words each kept block copies, and the sweep forgets a slot's blocks by that record. Before, the sweep split the words again under the current rules, so a block rendered under older rules stayed on disk after its key was destroyed. A block whose compile overlaps the erasure of its words is shown but not kept.

## [2.1.328] - 2026-12-03

### Changed
- Whether this device may seal an act onto a chain, which signatures count as this tab's own, and which heads came from elsewhere are decided by the core's worker module, with the words of each refusal, so the chain sync keeps no copy of those rules in TypeScript.
- The rules for which fold of the open chain the screen shows, and when it is read again, are now Rust in the views module (`app/pages/src/onscreen.rs`). The tab hands in each reading and draws what the module answers. The behaviour is the same: the tab's own reading beats the box's, a kept copy only fills an empty tab, and of one reader's two readings the causally later one stays. The device's kept fold keeps its bytes.

## [2.1.327] - 2026-12-03

### Added
- The plugin host has the provenance law that a mailbox plugin's messages will pass before they land: a message is admitted only when its bytes are an IMAP literal or a whole base64url token of a fetched body that the host received in the same call. No plugin world uses it yet.
- The lander (`suzatary_io_mail::land`) writes pulled messages into an account's declared leaves, skips a message whose canonical hash the leaf already holds, indexes once and tags the inbox leaves `+inbox`. The sync now indexes and tags through it, with the same commands and the same report line.

## [2.1.326] - 2026-12-03

- Completes `contextcostflake`: The law that a context costs what the store holds, and not its square, holds on a loaded machine and in a debug build

### Fixed
- The law that the agent's `context` costs what the store holds, and not its square, counts the call's allocations and their bytes over 1,000, 2,000 and 4,000 lines instead of comparing two CPU times, so a coarse clock or a loaded machine no longer fails it.
- A page's content fetch no longer resolves while the reader still lacks a name that a prefetch was reading or asking the box for. The fetch machine now reads such a name from the device again in the page's lane, which hands it to the reader, and settles the page's wait only then.

## [2.1.325] - 2026-12-03

### Changed
- Each effect a tapped card performs is named by its proposal: a sent message's `Message-ID`, a
  calendar event's id (Google) or `transactionId` (Microsoft), a patch's branch and a coding
  session's link. The same proposal performed again names the same effect.
- A Google Calendar insert of an id the calendar already holds is an outcome that names the event,
  and adds nothing again.
- `suzatary send` names its message by its own instant and process, as before.

### Fixed
- `scripts/deploy.sh <rev> --instance <file>` now reads the carried instance in every check before it commits it. The ignores check and the app address were read from the served instance, so a deploy whose instance has a new form (the plugin table of 2.1.323) stopped with `missing field 'from'` and moved nothing.

## [2.1.324] - 2026-12-03

- Completes `sessionpinscope`: app/cli/tests/pins/session.pin pins the conversation's stored line format alone: it no longer embeds the secretary's verb list or its surface digest, which mcp-surface.json already pins, so a PR that adds a verb does not rewrite it.
- Completes `servefreeport`: The fixture server binds a port the system picks and says which: under the fixture feature, serve takes port 0, derives the door and the application's address from what it bound, and prints the address once it listens. The browser lane then hands no port to any server, and its guess, its retry on a taken port and its free-port helper are deleted.
- Completes `commentdiet`: A comment pass over code, scripts and Nix, and CLAUDE.md: keep a comment only where the code cannot say it (an invariant, a hazard, an outside constraint, a non-obvious reason); delete restatements, history and justifications. Run after the in-flight PRs land, since it touches nearly every file.

### Changed
- **A fixture server binds a port the system picks and says which.** Under the fixture build,
  `suzatary serve` over an instance whose `app_url` and `[web.serving] port` name port 0 binds
  first, reads the address the socket was given, and builds its door and its `app_url` from it. It
  prints `{"base":"<url>"}` once it listens. The browser lane and the cargo tests that start a
  server read that line, and no longer guess a free port or start a server again when its port
  was taken. A production serve binds its fixed port and prints what it printed before.
- The stored-format pins under `app/cli/tests/pins/` no longer hold the secretary's verb list, so a pull request that adds a verb rewrites the surface snapshot alone.
- The comment pass reaches the tiles host (`web/src/shell/tiles.ts`, `placing.ts`) and the tiles crate: comments that repeat the code are gone, and every comment that states a contract stays. No code changed.
- The typed tooling plan is deleted. Its port ended at the third stage, and the decision `typedtooling` holds what is left.

## [2.1.323] - 2026-12-03

### Changed
- **A `[[plugins]]` table pins the bundle it runs by digest.** It names where the bundle comes from,
  `from = "release:<bundle>"` (a bundle this repository's release ships), `"plugins:<commit>"` (the
  public plugins repository at a commit, fetched from the binary cache) or `"data:<path>"` (a
  bundle committed in the data repository). It also names the sha256 of the component and of the
  schema (`component = "sha256:…"`, `schema = "sha256:…"`) in place of their paths. Every sync
  refuses bytes of another digest. `.#plugin-check` prints both digests. **An instance must be
  rewritten in the deploy that brings this**: pass the new table with `scripts/deploy.sh <rev>
  --instance <file>`.
- **A deploy admits every plugin's bundle before it moves any unit.** It fetches the public
  repository's bundles from the binary cache (`scripts/plugin-bundles.sh`), and the new binary's
  `suzatary plugin admit` holds each bundle to the digests its table pins and to the host's laws
  over the bundle's tapes. A bundle it refuses moves nothing.
- `.#suzatary-plugins` holds one directory per bundle (`ics/`), and the data push stages the data
  repository's `plugins/`.
- The lines' content fetch is decided by one machine in Rust with no IO (`replica::fetch` in the store crate): which names are read from the device, which go to the box in which answer, and when each waiting read is settled. `content.ts` only performs its effects. The bounds of one content answer come from the API crate, so the page no longer keeps its own copy of them.
- `web/src/prodrome/` is now only the Prodrome's device host: the replica's log, its pull engine, the content fetch, the lanes, heads, hashing and timeline marks. It takes the application's databases, clock and words as data, and a test refuses any import of the application or any name of its stores there. The application's side of the replica moved to `web/src/stores/`; nothing stored changed.

### Fixed
- A name the progress bar was told is asked of the box, then found on the device by a later read, is now said to have come; before, its bytes stayed counted as asked.
- A raised bound of answers out takes effect at the next event of any kind, not only at the next answer.

## [2.1.322] - 2026-12-03

### Added
- **`suzatary plugin check <bundle>` and `.#plugin-check` hold a plugin to the host's laws
  offline.** A bundle is a directory with `plugin.toml`, its component, its schema and one or more
  tapes. A tape is a plain-text record of the requests a run makes and their answers, the grant the
  run is given and the instant it is replayed at, and it stands in for the network: a request that
  is not on the tape is never sent. The check loads the component with the host's own code under
  each tape's grant and holds it to four laws: it replays, its items admit into its schema, it is
  deterministic, and it is idempotent from its own cursor. It prints an admission record with the
  contract version and the sha256 of the component and of the schema, and reads no deployment.
  The calendar plugin ships as such a bundle with one tape of invented calendars, and the gate
  checks it.

### Changed
- **A plugin built against another contract version is refused by its version.** The host reads
  the component's type before it links anything and names the version the component was built
  against and the versions the host links, instead of the linker's own words.
- **The calendar's reading schema is published with the plugin contract**, as
  `app/wit/schemas/calendar.schema`. The calendar plugin ships it as its schema, and the
  calendar reads any store whose schema has its registers.
- The plugin host's tests, the plugin sync test and the browser tests' calendar now use the fence
  plugin's `emit` mode, so they build no calendar connector.
- A step of the merge gate may name the scripts it runs (`runs` in `scripts/merge-gate.sh`), and then reads no other script: a change to one script now skips the web, browser and Nix lanes that do not run it. A guard holds each list to what the step's command reaches.
- The two laws over a store of objects run 2,048 cases instead of 20,000, about 55 seconds less per run.
- The merge gate's test steps run up to as many test executables at once as the machine has cores (`scripts/test-units.sh`), instead of one after another: on GitHub's runners the `test` step's runs take about 145 s instead of 226 s.
- The test build carries no debug information (`app/Cargo.toml`'s dev profile): each test executable is a quarter of its size and the workspace compiles in about four fifths of the time. A panic still names its file and line.
- The cargo cache of the gate's lanes keeps master's whole build, with the tree it was built from; a lane marks the files that tree holds unchanged as old, so cargo compiles only what a pull request changed and what depends on it.

### Fixed
- **A deploy whose publication run succeeded fetches the release, though nix remembers the miss.**
  The nix-daemon keeps the first fetch's miss for its `narinfo-cache-negative-ttl`, and an
  untrusted user cannot lower that per fetch. The deploy now fetches again every 20 s for at most
  300 s, and past that it names the bound and the host's TTL. The option it passed for this had
  no effect and is removed. A host should set `nix.settings.narinfo-cache-negative-ttl` to 60.
- The cargo cache no longer drops the crate `signature` and the crates above it, which a test of the same name had made it remove, so the lanes stop compiling them again.
- A test of a Microsoft calendar consent waited for the consent's card to leave `running` and read `started`, the sign-in still waiting for its grant, as its end; on a loaded machine it failed.

## [2.1.321] - 2026-12-02

### Changed
- **The routine's prompt describes `fulfilium/suzatary-core`, a public repository.** It asks for no
  name of a person, place or organisation and no session link, trailer or footer, names the
  merge gate's tree half as the gate, and puts the session's report in its pull request's
  description. A reported card shows the branch's commits and diff stat.
- **A coding session fired before this change is no longer followed.** Its stored line reads as
  retired, because it pushed to the repository the routine named before, which the poll no
  longer reads.

### Security
- **A coding session's branch is found by a random link, never by a session link.** Each fire
  draws a link of 12 hex digits and sends it before the task. The routine's prompt tells the
  session to name its branch `claude/<link>-<slug>`, and the poll reports the session by the
  branch whose name carries its link. The session writes no report file that names its URL, so
  nothing it pushes to a public repository points at a private session.

## [2.1.320] - 2026-12-02

### Fixed
- **A secretary reply with words around its JSON is read.** The box now reads the envelope out of a
  reply that holds one anywhere: after a sentence, before one, in a fence with or without a `json`
  tag, or as the last of several. The words outside the envelope are dropped, and every call in it
  runs. Before, such a reply ended the round and showed the owner its raw JSON.
- **A reply whose envelope does not read is asked again once.** The model is told why the reply
  does not read. When the second reply does not read either, the round ends with "the secretary's
  reply could not be read", and the server logs the error at `warn`.

## [2.1.319] - 2026-12-02

### Changed
- **A deploy compiles none of the app.** `scripts/deploy.sh` fetches the binary, the web bundle
  and the plugins from the binary cache that the release's publication run fills. When the cache
  does not hold them yet, it waits for that run (at most an hour, with a line every three
  minutes) and then fetches. A failed, missing or unfinished run stops the deploy with the run's
  address and what to do; the box never builds the app in its place. The live half's builds
  come from the cache too. Run the deploy right after `scripts/release.sh`.

### Security
- **A coding session for a public repository receives no private term.** Before a tapped coding
  session fires, the box reads the visibility of the `[coding]` repository. When it is public, the
  task is read with the leak guard's matcher, over the box-local term lists and this deployment's
  own words, as door 1 reads a write to a public store. A task that names one is not sent, and the
  tap's outcome says how many lines of the task do, never which words. When the visibility cannot
  be read, nothing is sent. The routine now takes only a task that passed this check.

## [2.1.318] - 2026-12-02

### Fixed
- **Opening a conversation reads its window once.** The page asked for the
  newest turns, then at once asked again from the first turn it was given,
  so that a new turn would grow the window instead of sliding it. That
  second ask read the whole window again (690 KB at the live size) and drew
  nothing new. The tab now holds a newest window from its first turn itself,
  from the next time the store moves, and the page asks once.

### Security
- **A revoked device's node is refused at the door.** The box records which tailnet node each
  trusted device key asks from. `suzatary device revoke` now refuses that node: a read naming
  any key revoked there is answered with the wipe, every other API request is refused, and only
  the static shell still loads. When another key still trusted last asked from the same node,
  revoke leaves the node admitted and names that key, unless `--whole-node` is given.
  `suzatary device nodes` lists the refused nodes and `suzatary device admit <node>` admits one
  again.
- **Revoking a key drops the push tokens its device registered.** Each push token is now kept
  beside the device key that registered it. Run `suzatary device migrate-push` once after the
  deploy: it drops the registrations that name no key and says how many; each phone registers
  again when its app next opens.
- **The Android portal forgets natively on a wipe** (with the next APK release): the widget's
  rows, the push token, the kept box and the WebView's storage. The tailnet identity stays, so a
  refused node stays refused.

## [2.1.317] - 2026-12-02

### Added
- An instance can declare repositories in more than one GitHub account: `[github] accounts` lists
  each account the repositories' token may write to. Without the list, every declared repository
  is still in one account.

### Changed
- The leak guard admits the key field of a whole `Signed(object, key, signature)` literal as a public key: counted, never printed.
- A host's rebuild with the NixOS module compiles nothing of the app: the app's package carries the Junk churn seed, and the module's `junkSeed` option is gone.
- A pull request's checks run only the lanes whose steps read a path it changes: `scripts/merge-gate.sh --affected <rev>` names them from the same declarations that key the kept passes, and a lane it does not name ends green at once with "skipped: no affected path". The Rust tests run in three lanes instead of one, and each lane no longer frees disk, fetches its shell before its caches, or uploads passes on a pull request.

### Fixed
- The web tests and the browser scenes are split into units again on GitHub's runners: the gate's import graph now leaves out the generated `viewtree` wire, which no checkout holds before `web-inputs`, so the graph no longer fails and runs both steps whole.

## [2.1.316] - 2026-12-01

### Added
- `suzatary leaks scan-report` reads the secret scanner's report and admits a `generic-api-key` finding only where it is the `key` field of a whole `Signed(object, key, signature)` literal, a public key. It counts the keys it admits and names none. The leak guard's script calls it in a later change.

### Changed
- Prodrome's pin follows its rewritten history (same tree).
- `scripts/release.sh` commits and tags the release as the one public identity the publication uses, whatever `~/.gitconfig` holds, and reads the release commit and the tag with `scripts/public-scan.sh` before the push; a hit or a scan that did not run whole stops it with nothing pushed. `scripts/public-scan.sh --tag <name>` reads an annotated tag's text.
- Screenshots of the Android app are a setting of the device, on by default. The Settings page shows a switch, "Allow screenshots of this app on this device", in the part about this device, and only when the page runs in the Android app. The app keeps the setting on the phone, applies it before the first page draws, and applies it again when the switch changes. While screenshots are allowed, the phone's list of recent apps shows the page. The installed app keeps blocking screenshots until a new APK is built and installed.
- Every store's pull on a device is one machine in the store library (`replica::pull`), with no IO: the worker reports each event and performs each effect. `replicasync.ts` is the one host for the stores, the chains and the lines; `linesync.ts` keeps only the lines' own work, and `web/src/prodrome/pieces.ts` is deleted.
- An answer from the box that does not read on the device is said once and asked again only when the box moves, the copy is reset or the page loads again; it was asked again every minute.
- A move of a store the device did not keep is said and the pull goes on; for the stores of objects it cut the pull.
- Every store reads another tab's appends when that tab wakes it; only the lines did.
- A pull's answer that is not JSON at all offers a reload, as an answer of the wrong shape did; it was retried after a wait without a word.

### Fixed
- The web server answers a person at once while the box builds or tests: the units that answer a person run in a heavy-weight serving slice, and everything the box runs for itself (a train, the nightly, a deploy's build, the roots run, the plugin and follow syncs, the vault) runs in a light-weight background slice, with `nice` 19 and idle I/O. The two share the cores by weight only under contention, so a background job still uses all of an idle box.
- A test that wrote a script and ran it could fail with "Text file busy"; a child process now writes the script.

## [2.1.315] - 2026-12-01

### Changed
- A pull request to master runs the tree half of the merge gate on GitHub's runners, with the steps a train ran on the box.
- `scripts/deploy.sh <rev>` runs the live half at that revision, in a worktree of its own, before it builds or moves anything, and refuses a red live half or one with no verdict.
- `scripts/pr-scan.sh <pr>` reads a pull request's commits, messages and description against the deployment's private terms and prints only where each hit is; a hit in the description reads `pull-request: description:<line>`.
- `scripts/release.sh` cuts the release of what master holds, tags it, and records on the roadmap the `Completes:` and `Advances:` lines of the pull requests merged since the last release.

## [2.1.314] - 2026-11-30

The first public release. What exists:

### Added

- **Todos priced by fulfillment.** Each todo's history is one fulfillment
  function of time, built from its spec revisions, completions and
  reopenings; the list is sorted by its value now, lowest (most urgent)
  first. Specs are terms of FPL, priced only by the
  [Prodrome](https://github.com/fulfilium/prodrome)'s evaluator.
- **Stores that are replicas.** The todo chains, the Inbox, the
  conversations, the secretary's memory and the recorded decisions are each
  a Prodrome at a schema of its own: content-addressed objects in a DAG,
  merged by union, with concurrent writes to one register shown as a
  conflict rather than resolved by a clock.
- **The triage agent.** Every five minutes, new mail from Gmail, Microsoft
  and Proton accounts is read by an agent behind a deny-by-default fence,
  holding a capability record with no outward effect, its writes cards in the
  owner's Inbox.
- **The secretary.** A conversation in the app, with a memory whose words
  can be forgotten while its history stays verifiable. It reviews the
  agent's cards, sweeps the open list for evidence that a todo is done,
  and proposes emails, sign-ins, secrets and coding sessions, each performed
  only by the owner's tap.
- **The app.** A TypeScript web app with no framework, served over a
  tailnet and gated by its logins: the list and its tree of subtodos, a todo's
  reading and its thirty-day curve, the Inbox, the chat, Settings, and the
  calendar. Each tab holds a replica and folds it with the same core,
  compiled to WebAssembly. Text is Typst, edited with highlighting, completion
  and a live preview, and compiled in a closed world.
- **The model.** Every job runs a Claude model through the `claude` CLI on
  the person's Claude subscription. The model is a port in the core, so a
  deployment can provide another implementation of it.
- **Plugins.** WebAssembly components whose authority is their imports; the
  first reads calendars from their iCal links.
- **Deployment.** A template a user's private repository starts from; one
  `instance.toml`, written by `suzatary init`; a NixOS module with its user
  units; an Android portal onto the app; and a guide rendered by Typst
  (`nix build .#docs`).
