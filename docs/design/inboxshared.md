# The Inbox on Prosopon's shared state

Row `inboxshared`. The Inbox is the first place of this app on the shared state of Prosopon, whose own account is
[`docs/kept-signed-judged.md`](https://github.com/fulfilium/prosopon/pull/204). The asks, the topics, the lines and the
chains of todos are still to move (sections 5 and 8).

**In short.** A tap is one signed object from the moment of the tap, resting on the card that was on the screen. The
device keeps it, and the box gets it when the time for Undo is over. Every place that draws a card reads one value, the
standing of the tap at each holder.

## 1. Where it is

- **The part** is `suzatary_taps::Taps`: for each card, what was said, and whether it asks for a tap (`Asks`). A page
  folds the part itself.
- **A page** that shows cards is a `Sharing<P>` (`app/pages/src/shared.rs`): its own program, with the part beside it.
  `Shared::stance` is what a card reads. The page has no word about sending.
- **The worker** holds the store of the device: `web/src/stores/inboxthread.ts` over `app/wasm/src/inbox_thread.rs`. It
  alone speaks with the box. It also ends a hold whose time is over, so a tap is sent when its page is closed.
- **The box** answers at `/api/stores/inbox/letters` (`app/server/src/serve/letters.rs`). The store on disk is still the
  Inbox and its door still judges each tap (`inbox_rule.rs`); the library's office is a copy in memory that follows the
  disk.
- **The box signs** what it wrote with its root key, which the page learns with `/api/me`. The store keeps its genesis.

## 2. Every fact of before, and where it went

"Device" and "box" are the two holders. `Has`, `NotYet` and `Refused` are the library's `Said`.

| Before | Where it went |
|---|---|
| `Held { until }` | **Library.** A waiting write at the device. No instant is stored. |
| `Kept` | **Gone.** It means "decided, and not an object yet". A tap is an object from the start. |
| `AwaitingCopy` | **Gone.** It is `Kept` while the store has not landed yet. A tap waits for no store. |
| `Unmade { why, since, tries }` | **Gone.** Making the object reads no store, so it cannot fail later. If the device cannot keep it, the page has it and sends it: see "A device that cannot keep the tap" below. |
| `Sending` | **A reading:** device `Has`, box `NotYet`. |
| `AwaitingTrust` | **A reading:** the same standing, with the box's fault "this device is not known". The box refused the letter and judged no tap. |
| `Refused { why }` | **Library:** `Refused { words }`. The device keeps it, so it is there after a reload. |
| `Taken` | **A reading:** box `Has`, and no response of the box descends from the tap. |
| The box's `Later` | **Gone for the Inbox.** Its one cause here is `NotYetHeld`: a restored box lacks what the tap rests on. The device sends what the box's report lacks, so the parents that it holds go with the tap. |
| The box's `Outdated` | **Never used by the Inbox.** Only `lines_rule.rs` writes it, and it stays there until the lines move. |
| The epoch on a taken write | **Gone for the Inbox.** The box's report says what it has now. A box that went back reports less and is sent the rest. (See section 7 for a rewrite.) |
| The rollback law of `writes.rs` | **Library**, as a law: what is shown, and what a new tap rests on, is the history without the refused writes and all that rests on them. |
| The names on a journal row (`spelled`) | **Gone.** They tie a decision to its object, and there is one thing now. |
| The turn on an own write, and `LetGo` | **Library:** taken back means the waiting root is gone. A tap that was let go leaves nothing. |
| The lock between tabs (`settle/inbox`) | **Gone for the Inbox.** It stops two tabs from making two objects of one decision. Two tabs that send one object send the same name. The one race left, Undo against sending, is one transaction at the device. |
| `made`, `Made`, `Stance` in `card.rs` | **Gone.** The part shows the tap in the same step as the press. |
| `said_yes` in `card.rs` | **A reading:** this device's yes on the card, and whether a response descends from it. "The box is at it" is the state `Started`, which the row has. |
| `following` in `card.rs` | **A rule of this app that stays.** "Go on to that page when the box is done" is an intention of the page. It waits for "a response descends from my tap", not for a changed text signature. |
| The overlay `Proposals::taps`, `decided::join` | **Gone.** The row and the tap are read from one part. |
| `unperformed` | **A reading:** taps that perform and that no response descends from. Its second branch, for an Inbox that does not read, goes. |
| "1 not sent yet" | **A reading:** the count of writes with device `Has` and box `NotYet` that do not wait for Undo. The words and the five seconds of patience in `outbox.rs` stay. |
| The device's report of what it could not make | **Nothing to report for the Inbox.** Its count of what is kept and not sent is the reading above. The report stays for the other places. |
| `pile.rs`: `Way`, `Why`, `Placed` | **Stay**, as the one map. `Why::Unmade` goes when the last place has moved. |
| The box's own record of refusals in the asks store | **Library**, for the Inbox: the server keeps what it refused beside what it took. The asks keep theirs until they move. |
| The wipe of a revoked device (`410`) | **A rule of this app that stays.** It deletes the part's store at the device too. |
| The order of the cards (`value`) | **A value of the box.** See "The order of the cards" in section 3. |

### Which answers are refusals

| Case | Refusal, or the box's answer as an event |
|---|---|
| "The card is not here" | **Refusal**, by the judge. |
| "This key may not send" | **Refusal**, by the judge. |
| "Only the box asks and answers" | **Refusal.** A page cannot write it by accident, because its message holds only a `TapAnswer`. |
| "This device is not known" | **Neither.** It is a fault of the letter. The tap stays, and goes when the device is trusted. |
| "The card was settled meanwhile" | **Neither.** The box takes the tap. `executor.rs` calls it `Moot`, and the settled response is the answer. The person sees how the card ended, which says more than "refused". |
| "I tried, and it did not work" | **An event:** `Tried::NotSent { reason }`. The card comes back with that reason. |

**The judge does not compare what the writer saw with what is there now.** In the library's desk an amount can change
under the reader. Here a proposal never changes: a correction is another card, with another name (`revises`), and it
replaces the first. So a yes always means the act that was read. Only the responses move. A yes that lands beside a
failed attempt is still a yes to that act, and the executor tries again. The judge does refuse a tap whose history it
cannot close.

### What a tap rests on

The box draws a card at one state of the Inbox, and the tab's store can be ahead of that drawing. A tap sealed over the
store's heads would then sign "I saw this response" for a response that was not on the screen. The code
before the move did that.

- `ProposalRow` gets one field, `over`: the names of the heads of its proposal in the state it was drawn from. The box
  has them at hand when it draws.
- The tap rests on `over`, and on this device's own taps on the card that were not refused, because the page shows those.
- **The tab does not hold those heads yet** (the drawing is ahead of the store). The tap waits in the page until the store
  holds the `over`, and the card says that it waits. The rest of the page works meanwhile.
- **The store is ahead.** The tap lands beside the newer response. If that response settled the card, it is the answer.
- The signature covers the proposal and its responses. It does not cover the title or the price of the todo beside it,
  which are other stores.

The box drew from its own store, so one pull brings the heads, unless the box is out of reach or went back to a backup
between the two answers. Each pull asks for the drawing again too, so a box that went back answers with a drawing of what
it has now. Until then the tap is only on the page. While the box is away the foot of the page says so, in the words of
the next section.

### A device that cannot keep the tap

A full disk, or a private window, can refuse the write. The page then has the only copy.

- The write waits in the page for the time of Undo like every other one, and then goes to the box from there. The person
  sees what they always see.
- If the box is out of reach too, the foot of the page says so, in the library's words (`OFFLINE_UNKEPT`). The words go
  when the box has it.
- The law: a tap is kept somewhere, or the person is told. The page never asks for a second tap, because a second press
  would be a second write.

### Where the sealed secret and the vouch are made

- **A sealed secret** is made at the tap, before the event, by the worker. The event holds only the sealed bytes, and the
  card stands until they are made. If the box answers that the card's key is gone, that is a `Tried` in words, and the person types again.
- **A vouch** signs the registration of another device's key, which is read in the first chain. At the tap
  the device's key signs it, and the event is sealed with that signature. Nothing is signed before the person says yes. The page shows the yes when the seal is done.

## 3. What the tab holds

**The tab holds the Inbox whole, as texts (a), and not only its genesis and own taps (b).**

| | (a) whole | (b) genesis and own taps |
|---|---|---|
| First opening on a new phone | About 1 MB of text (2,000 objects) before compression, in one pull. | The rows only. This is the faster one. |
| A tap | Seal over `over`. No read of the box, and no pass over the store. | The same, but every drawn card brings the objects beneath it, about 300 bytes for each and more for a long asking. |
| A conversation's window | Reads its cards from the part. | Needs an answer of the box for each window. |
| No network | Everything works as now. | Only the answers that were asked before. |
| A box that went back to a backup | Gets back the lost taps, cards and responses that the device holds. | Gets only the taps, and what is beneath them. |

What decided it is a conversation's window and no network. The price of (a) is the 1 MB at the first opening. A new phone
does not wait for that: it waits for the todo chains.

**What it costs over time.** The served store went from 0.77 MB in the middle of November to 1.05 MB now, about 0.2 MB a
month. So whole texts serve for a long time, and a page that holds a part of a store is the library's answer when they no longer do.

**A restored box and a mail that was sent.** Neither answer is enough here. A phone can hold a tap that the box took and
not yet hold the response "sent". The box goes back to a state before the tap, the phone offers the tap again, and the
mail must not go twice. That was a fault of the executor without a shared part too, since the replica also sends such a
tap again, so the executor changed first (pull request 675):

- **For a mail, it always looks in Sent before it sends.** It does not matter when the tap came or what the store knew.
- The look finds the message by the `Message-ID` that is made from the proposal, so it is exact. It reads the index on
  the box. That index may be behind Sent, or empty on a new disk. So "missing" counts only when a sync of that account
  brought all of it and began after the mail could be seen: the filing bound (two minutes) after this run began, or
  after this run handed over the same mail.
- A mail plugin answers a window at a time, the oldest first, so its sync brought all of the account only when it
  brought nothing new.
- The sync's report says, for each account, when the last such sync that also reached the index began.
- What the person may notice: just after the box starts, a mail waits for the bound and for the next sync. An account of
  a plugin that gets mail in every sync waits for the first quiet one.

Any other effect has nothing to look in, so its tap is answered in the pass that performs it. It happens twice only when
the run ends before the answer is written, and that limit stays as `executor.rs` states it.

### The order of the cards

**The price comes with the drawn card, as a value of the box.**

- The list then needs the Inbox's store alone, and the first card waits for no todo store. The open decisions beside the
  cards are priced by the box's folds already, so both halves of the list come from one evaluator at one time.
- **A price changed on this device, and the box has not read it.** The card keeps its place. The todo's own page shows
  the new price at once. When the box answers with the new price, the new order is a reading, so it waits behind
  "2 updates" like every other one (`stillpage.md`). The list never moves under a reader's finger.
- **No network, in an open tab:** the last price heard stands.
- **No network after a fresh start:** a drawn card is held in memory alone, so there is no card and no price, as before
  this change. The person sees each proposal's headline and its reason, with no button, the oldest first, below the
  decisions that have a price. That is acceptable: nothing in such a row can be answered, so the order of these rows
  says what was asked first and hides nothing that is urgent and can be done. When the network is back, the cards and
  their prices come together.
## 4. The worker

The core's worker holds the store beside those that have not moved. It is a thread of the library: a program with no view
that speaks with the device, the box and each page (`docs/threads.md` there). The lists, the badge and the conversation's
window read it as sources. A page's own part speaks with the device's store itself, so a tap is kept without the worker.

A named head that a store lacks ends the whole page, by the library's rule. So a tap is made only when the store holds
the `over` of its card (`Stand::holds`), and the worker gives the box nothing that rests on what it lacks.

## 5. The other places

| Place | Can it seal at the act today? | Drawn from something it does not name? |
|---|---|---|
| **Asks** | Yes. An ask is one event and depends on nothing. | No. A new ask rests on nothing. |
| **Topics and aliases** | No. Making the change needs the reading of the topics. | Yes. A topic's row does not say which heads it shows. |
| **Lines** | No. A line needs the reading of the conversation and a key for its sealed words. | Yes. The window does not name the last line that it shows. |
| **The chains of todos** | Partly. An edit rests on the todo's heads. A new todo needs an id that is free, and Undo inverts the last event. | Yes. A todo's page shows a register and does not name its candidates. |

All use the same sentence: *an event, over what was drawn, held at the device, given to the box*. What differs is the
event and the judge.

**Order: asks, topics with their aliases, lines, chains.**

- **Asks** are first because they are the easiest, and the box's record of refusals lives there. With the asks on the
  part, that record is the server's own.
- **Topics** are small and held whole. They are the first place where a page must name what it drew.
- **Lines** come late because their words are sealed for each slot, and an erasure must reach the device's store too.
- **Chains** are last. They have several writers for each todo, the largest stores, and the skeleton that stays for them.
  The todo page's own `Taps` in `pile.rs` goes there.

The journal goes in the pull request that moves the chains. Until then it serves only the places that have not moved. No
place is ever served by both.

## 6. What an older build kept on a phone

`web/src/stores/inboxmoves.ts` over `app/wasm/src/inbox_moves.rs` is the mover, and nothing else reads an old form. The
releases v2.2.45 to v2.2.47 write the same forms for the Inbox. `web/test/stored15.test.ts` moves the devices that
v2.2.47 really wrote.

**The journal** (database `suzatary-decisions`). For the Inbox it held an answer or a vouch, so there are five cases:

| Row | How it moves |
|---|---|
| 1. An answer, no object yet, hold free (also after failed tries) | Sealed over its card, once the store of the part holds that card. |
| 2. An answer, no object yet, still held | The same, as a waiting write for what is left of its hold, with Undo. |
| 3. An object was made, and the old log has it | The row goes. The object moves below. |
| 4. An object was made, and the old log lost it | The object is made again from the event in the row. |
| 5. A vouch with no object yet | Sealed when a trusted key's word can be made, which reads the first chain. |

**The old log's own writes** stand in three kinds of record: the snapshot, an `Own` frame, and a `StartedOver` frame. Parts
that did not read were set aside (`aside/inbox/`), and they can hold a tap too.

| Answer | How it moves |
|---|---|
| `Unsent`; `Refused` for trust or for later | The object goes in as kept and not sent. |
| `Refused` for good (`Final`, `Outdated`) | The object goes in with its words, so the card still says why. |
| `TakenAt { epoch }`; `Taken` | The object goes in, and is given to the box again, which says that it has it. This matters with no network: the card must not ask again. |
| `Over { epoch }`, `LetGo` | Nothing to move. |
| `Again { turn, answer }` | Moves as the answer inside it. |

The box's own cards go in as the log kept them, without a signature. The device's store takes them, because they are put
there directly, and the first pull brings the box's signature over them.

**The order.** There are three databases, and one transaction cannot cover them. The mover runs whenever there is an old
row or an old log:

1. All the objects go into the new store, in one transaction.
2. The rows of the journal that they did away with are deleted.
3. The old log is deleted, with its parts set aside.
4. The rows that are left are sealed, each when its card is there, and each is deleted once the store has kept it.

If it stops between two of them, it runs again and puts in the same names. The upgrade of the journal's database sets the
Inbox's rows aside for it and drops none.

**What does not read.** The mover reads each row and each part alone. The Inbox says once that this phone kept an answer
that it cannot read, and the person looks at the card again.

**Edge cases**

- **The first opening after the update has no network.** The cards and the taps are in the new store already. A row that
  waits for its card stays until the box is in reach. No card is drawn as untapped.
- **A vouch with no object, and the first chain is not on the device.** The Inbox says: "Your answers move to the new
  version when the box is in reach."
- **An answer whose card nobody has**, because the box was restored to before it. When the box has told all it has, the
  Inbox says once that this phone kept an answer to a card that is gone, and lets it go.
- **A deploy goes back to an older build.** The older build does not read the new store. Its cards ask again, and the
  taps that were not sent stay at the device until the next newer build. That is a limit. What the older build writes in
  that time is moved too, because the mover looks for old rows and not for a first time.
- **Two tabs, one old and one new.** The new worker takes over the page, as at every update. The box refuses the old
  contract with 426.

**When the mover goes.** It is deleted when two things are true: 60 days have passed, and every trusted device that has
reported in the last 60 days reports a build that has the mover. A phone in a drawer does not hold it back for ever.
The report names the build of the page that sends it, and `suzatary device list` prints it with the day of the last
report. A build is a digest of the source, so two builds have no order. The day decides instead: the move raises the
write contract, and the box takes no report from a page below it, so a report the box took since that deploy is of a
page that has the mover. In two cases the day is not enough, and the build must be one the box served since the move: the
box went back to an older version in the 60 days, or the browser sends no `Sec-Fetch-Site`, and then the box does not
read the contract. The deletion is a row of its own.

## 7. A rewrite of a store that devices hold

A rewrite begins a new genesis. Every object then has a new name, so no signature of a device holds in the new store, and
the box's signed snapshot over the new tips stands for them. For the library that is another store: what was taken in the
old one is over, and what was never taken is said again in the new one. The Inbox did not need this, since it was not
rewritten.

A rewrite that leaves an object out and keeps the genesis removes nothing. To a device that is a box that lost the
object, and the device gives it back.

## 8. What is left

| | Pull request | What it deletes |
|---|---|---|
| 1 | The asks | `Asks` in the journal, and the record of refusals beside the asks for the places that moved. |
| 2 | Topics and their aliases | The same for the topics. |
| 3 | Lines | The lines' part of `ownlines.ts`. Its lock is the journal's too, so that stays until 4. `Outdated`, if no rule needs it then. |
| 4 | The chains of todos | `journal.ts`, `decisions.ts`, the lock, `journal.rs`, `writes.rs`, `Taps` in `pile.rs`, `Why::Unmade`. |
| – | The mover goes, by the rule of section 6 | The mover, and the object store `answers` that the journal's upgrade makes for it. |

## Laws

The library tests its own, with devices and a network that loses, repeats and reorders. Here:

- **`a_tapped_card_never_waits_for_a_tap_again_unless_the_box_said_no`** (`app/pages/tests/laws/taps.rs`). At every step
  a card with a tap on this device that was not taken back is not drawn as one that asks for a tap. "The box said no" is a
  refused tap, or a response that asks again. A phone and a laptop keep and lapse, the box takes, refuses and answers, the
  letters and the drawn rows come in any order or not at all, a page is opened again at any time, and the box begins
  again from an older copy.
- **A mail is handed to the server at most once** if Sent shows it within the bound, for any history of the box, also one
  that goes back, and for any order in which taps arrive.
- **A tap is kept somewhere, or the person is told.**
- **What was signed was on the screen:** a tap rests on the `over` of its card and on this device's own taps on it.
- **The mover loses nothing:** what was not sent before is sent after, once, and nothing that was let go comes back
  (`web/test/stored15.test.ts`).

## What the person sees

| State | What is on the screen |
|---|---|
| Before | The card with its buttons. |
| Just tapped, within 100 ms | The card leaves the list. The notice says "Answered: …" (or "Sending: …" for a mail) with Undo, and the pile's line says "sends in a moment". |
| On its way | The line in the pile says "on its way". |
| Kept, and the box is out of reach | The same line. After five seconds the mark says "1 not sent yet". |
| This phone is not trusted yet | The pile's line says "on its way", and the list of what is not sent says "waits until this device is trusted, in Settings." |
| Refused | The card is back, with "Not taken by the box: …" and the box's words. |
| It did not work | The card is back, with the box's reason. |
| Settled meanwhile from another device | The card shows how it ended. |
| Done | "Done" and the time. |
| Undone | The card is back in its place, as before the tap. |
| The device could not keep it, and the box is out of reach | "Offline. Your changes go when the connection is back. Keep this page open until then." |
| The box drew a newer card than this phone can read | The buttons give way to the sign that waits, once it is tapped. |
| Just after the box started | A mail stays "on its way" for some minutes, while the box looks in Sent. |

What no longer happens: a card that comes back after a tap that took, "this phone could not write your answer" with its
button "Let it go", and a card that waits because its store does not read.

## Two simplicities

- **For the person:** a tap takes, or it says why not. "Kept but not written yet" is a state that nobody can explain, and
  it goes.
- **In the code:** five copies of a tap and the four rules between them are one object and two holders. The new parts are
  the field `over`, the wrapper `Sharing`, and a mover that goes away.

What an author can no longer write: a tap that rests on something that was not on the screen; a card on the screen that
cannot be answered; two objects for one tap; a page that knows of a tap which the store does not have. What the next
author must learn is one word, *holder*, and it comes from the library.

**The one new thing here is `over`.** It means "the heads of the proposal in the state that was drawn". Its law is in the
list above. By construction, a page can seal a tap only from a drawn row. The word is the one that the Prodrome's users say
already: a change is *over* what it saw.

## How they would go about it

- **Conal Elliott** asks what a tap means. It is an event over what was seen. `standing` is a function of that event and
  a holder, so five copies are five approximations of one function.
- **Edward Kmett** wants joins alone: objects and reports only grow. Taking back does not grow, so it stays at one holder,
  before anybody else has heard of it.
- **Mark Miller** asks whose key it is. The phone's key says "I said yes to this". The box's key says "I did it". Neither
  can say the other's sentence, and a restored box believes its own signature.
- **Evan Czaplicki** reads the page and finds no word about sending.

## What was decided

1. **The tab holds the Inbox whole.** Yes, with the growth beside it (section 3).
2. **`over` on the drawn row, and the tap rests on it.** Yes. The library's rule stays for what a page folds itself. A
   value that came from elsewhere brings its own heads.
3. **A card settled meanwhile is not a refusal**, and the judge does not compare what the writer saw. Yes.
4. **When the mover goes:** the rule of 60 days (section 6).
5. **The price with the drawn card.** Yes, as its own pull request.
6. **The executor.** Yes, first of all: always look before a mail is sent (section 3).
7. **A rewrite of a store begins a new genesis** (section 7).
