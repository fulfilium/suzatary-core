# The Inbox on Prosopon's shared state

Row `inboxshared`. This is an accepted plan, and no code of it exists yet. It rests on Prosopon's note
[`docs/kept-signed-judged.md`](https://github.com/fulfilium/prosopon/pull/204) and on the answer to it. The numbers of
the "pieces" below are the numbers in that note.

**In short.** A tap becomes one signed object at the moment of the tap, resting on the card that was on the screen. The
device keeps it, and the box gets it when the time for Undo is over. Every place that draws a card reads one value,
`standing(tap, holder)`. The journal's part for the Inbox, the overlay, the card's own memory of taps, and the Inbox's
skeleton all go.

## 1. The application, as it should read

Nothing here exists yet. The names of the library's half are those of its note.

```rust
// The part. A program in the worker holds it, and the pages read it (piece 5).
#[derive(Parts)]
#[store(Shelf<InboxEvent, Signed, Server>)]
struct Inbox {
    #[place(shared = "inbox")]
    cards: Cards,               // the fold: each proposal, its responses, its taps
}

// A press on a card. `card.over` is what the box drew the card from.
Msg::Answers(card, answer) => page.write(
    Update::held("Answered.", [Said::Tapped(answer).of(card.proposal)])
        .over(card.over)
        .for_(hold(&card)),     // 5 s, or 10 s for a mail to somebody
),

// What the person sees of it, in the Inbox, in a conversation and in Settings.
let placed = Placed::of(cards.tap(&card.proposal), cards.answered(&card.proposal));

// The box. `by` is the key that signed.
fn judge(event: &InboxEvent, by: Seat, now: &Cards) -> Result<(), Words> {
    let Said::Tapped(answer) = &event.said else { return Err(ONLY_THE_BOX_ASKS) };
    let card = now.get(&event.proposal).ok_or(NOT_HELD)?;
    if answer.performs() && !card.sending().performed_from(by) { return Err(OPERATOR_MAY_NOT_SEND) }
    Ok(())
}
```

```ts
// The worker: where the device's key is. `signer.ts` has it already.
line.kept(await device.open(`inbox-${actor}`), { signs: signer.signs })
```

The page has no word about sending. It has no `Made`, no journal, no row's name and no "try again".

## 2. Every fact of today, and where it goes

"Device" and "box" are the two holders. `Has`, `NotYet` and `Refused` are the library's `Said`.

| Today | Where it goes |
|---|---|
| `Held { until }` | **Library.** A waiting write at the device (piece 4). No instant is stored. |
| `Kept` | **Gone.** It means "decided, and not an object yet". A tap is an object from the start. |
| `AwaitingCopy` | **Gone.** It is `Kept` while the store has not landed yet. A tap waits for no store. |
| `Unmade { why, since, tries }` | **Gone.** Making the object reads no store, so it cannot fail later. If the device cannot keep it, the page has it and sends it: see "A device that cannot keep the tap" below. |
| `Sending` | **A reading:** device `Has`, box `NotYet`. |
| `AwaitingTrust` | **A reading:** the same standing, with the box's fault "this device is not known". The box refused the letter and judged no tap. |
| `Refused { why }` | **Library:** `Refused { words }`. The device keeps it, so it is there after a reload. |
| `Taken` | **A reading:** box `Has`, and no response of the box descends from the tap. |
| The box's `Later` | **Gone for the Inbox.** Its one cause here is `NotYetHeld`: a restored box lacks what the tap rests on. The device sends what the box's report lacks, so the parents that it holds go with the tap. |
| The box's `Outdated` | **Never used by the Inbox.** Only `lines_rule.rs` writes it, and it stays there until the lines move. |
| The epoch on a taken write | **Gone for the Inbox.** The box's report says what it has now. A box that went back reports less and is sent the rest. (See L1 in section 7.) |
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
| The order of the cards (`value`) | **A value of the box**, in its own pull request. See "The order of the cards" in section 3. |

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
store's heads would then sign "I saw this response" for a response that was not on the screen. Today's code does that:
`append(&mut reading, &tap, None)` takes the store's heads when the row settles.

- `ProposalRow` gets one field, `over`: the names of the heads of its proposal in the state it was drawn from. The box
  has them at hand when it draws.
- The tap rests on `over`, and on this device's own taps on the card that were not refused, because the page shows those.
- **The tab does not hold those heads yet** (the drawing is ahead of the store). The worker gives the page a drawn card
  only when the store holds its `over`. Until then it pulls, and the page keeps the drawing it had. So no card on the
  screen has a tap that cannot be sealed. This adds no wait to the first card, because the list of cards comes from that
  same store.
- **The store is ahead.** The tap lands beside the newer response. If that response settled the card, it is the answer.
- The signature covers the proposal and its responses. It does not cover the title or the price of the todo beside it,
  which are other stores. That is as true today.

**When the store cannot get an `over`.** The box drew from its own store, so one pull brings the heads, unless the box is
out of reach or went back to a backup between the two answers. The page keeps the old drawing, and it does not do that
without a word:

- After the five seconds of patience that `outbox.rs` has, the card says "This card changed. The new version is not here
  yet." Its buttons stay, and an answer rests on the drawing that is shown.
- A card that was never drawn here has no old drawing. It stands in the list as "One more card is on its way".
- Each pull asks for the drawing again too. So a box that went back answers with a drawing of what it has now, and the
  words go.

### A device that cannot keep the tap

A full disk, or a private window, can refuse the write. The page then has the only copy.

- The write waits in the page for the time of Undo like every other one, and then goes to the box from there. The person
  sees what they always see.
- If the box is out of reach too, the page says: "This phone cannot keep your answer. Leave this page open until it is
  sent." The words go when the box has it.
- The law: a tap is kept somewhere, or the person is told. The page never asks for a second tap, because a second press
  would be a second write.

### Where the sealed secret and the vouch are made

- **A sealed secret** is made at the tap, before the event, as `decide_answer` does today. The event holds only the
  sealed bytes. If the box answers that the card's key is gone, that is a `Tried` in words, and the person types again.
- **A vouch** signs the registration of another device's key, which is read in the first chain. Today that chain is read
  when the row settles, which is after the tap. In the plan the card's source reads the registration when the card is
  drawn, and the "yes" is offered only when it is there. At the tap the device's key signs it, and the event is sealed
  with that signature. Nothing is signed before the person says yes. The page shows the yes when the seal is done.

## 3. What the tab holds

**Choice: (a). The tab holds the Inbox whole, as texts, and computes the rows.**

| | (a) whole | (b) genesis and own taps |
|---|---|---|
| First opening on a new phone | About 1 MB of text (2,000 objects) before compression, in one pull. | The rows only. This is the faster one. |
| A tap | Seal over `over`. No read of the box, and no pass over the store. | The same, but only with piece 1: every drawn card brings the objects beneath it, about 300 bytes for each and more for a long asking. |
| A conversation's window | Reads its cards from the part. | Needs an answer of the box for each window. |
| No network | Everything works as now. | Only the answers that were asked before. |
| A box that went back to a backup | Gets back the lost taps, cards and responses that the device holds. | Gets only the taps, and what is beneath them. |
| New work in the library | None beyond pieces 0, 3, 4, 2 and 5. | Piece 1 as well, which is last in its order. |

Three lines decide it for me: a conversation's window, no network, and no new work in the library. The price of (a) is the
1 MB at the first opening, and the figures below say that a new phone does not wait for that.

**What it costs over time.** The served store went from 0.77 MB in the middle of November to 1.05 MB now, about 0.2 MB a
month. So whole texts serve for a long time, and piece 1 of the library is the answer when they no longer do.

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

**Figures.** `pagesscenetime` has not landed, so these are from pull request 671 (its bench `web/e2e/coldsync.bench.ts`,
a development build, 2 cores, about 900 proposals of which 40 to 90 are open):

| | Measured today |
|---|---|
| First card on a new device | 21.3 s, 18.5 s and 7.3 s in three runs |
| The Inbox's content is here | after 5.1 s, 3.4 s and 3.8 s, in 28 requests |
| The larger chain's content is here | after 16.4 s and 14.4 s, in 276 requests |
| The box draws the cards | 2.3 to 2.8 s in 40 requests, or 70 to 95 ms in the one request of 671 |

So the Inbox's own store is not what a new phone waits for. The todo chains are, because they price the cards. Whole
texts replace the skeleton and its 28 requests with one pull. I have not measured that, and I expect it to be no slower.
The pull request of the move gives both, with the time of one seal and one join over 2,000 objects.

With (a) these have no reason left: `inboxsync.ts`, `inbox_replica.rs`, `InboxHeader`, and the routes `skeleton` and
`content` of the Inbox. `suzatary tap` reads that skeleton too, for two things: the genesis, and whether the box has
answered. In the move the genesis comes from the Inbox's report, and the answer from the drawn card.

### The order of the cards

This builds on `GET /api/secretary/drawn` of pull request 671: one request, many conversations, one state. `over` is one
more field of its rows. There is no second way to ask for a card.

**The price comes with the drawn card, as a value of the box**, in a pull request of its own after 671. That pull request
gives the time to the first card before and after, with 671's bench. What it means:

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
- Gone with it: the pricing through `ChainSet` in the browser's reading of the Inbox, `held`, and the reading's `failed`.

## 4. The worker

In the library's words the general piece is number 5: *a program with no view holds the store, and its readings are
sources of the pages*. In this app that program lives in the core's worker, beside the stores that have not moved.
`Proposals`, `Cards`, `Asks` and `Window` read the part as sources.

**Until piece 5 is there, the Inbox does not move.** I looked at two ways around it and want neither:

- Each page holds its own replica of the Inbox. That is a second fold of 1 MB on the page's thread. The conversation's
  window lives in the worker and would still need the first one.
- The worker drives the shelf by hand from `storeset.ts`. That is a second host beside the library's, with its own rules
  for when to send. It is the adapter that the brief does not want.

The six pull requests before the move do not need piece 5, so the wait costs nothing there. If the answer to piece 5 is
that a `Live` can run without a view, the worker needs that `Live` and nothing more.

**What is deleted when it is there:** the Inbox's entries in `storeset.ts` (`lends`, `posts`, `entries`, `PLACE`), its
engine in `replicasync`, and its question `taps` in `questions.ts`. Each other place deletes its own entries as it
moves. After the last one, `written.ts`, `decisions.ts` and `journal.ts` have no user.

## 5. The other places

| Place | Can it seal at the act today? | Drawn from something it does not name? |
|---|---|---|
| **Asks** | Yes. An ask is one event and depends on nothing. | No. A new ask rests on nothing. |
| **Topics and aliases** | No. Making the change needs the reading of the topics. | Yes. A topic's row does not say which heads it shows. |
| **Lines** | No. A line needs the reading of the conversation and a key for its sealed words. | Yes. The window does not name the last line that it shows. |
| **The chains of todos** | Partly. An edit rests on the todo's heads. A new todo needs an id that is free, and Undo inverts the last event. | Yes. A todo's page shows a register and does not name its candidates. |
| **A vouch** | It is a tap of the Inbox and moves with it (section 2). | No, once the registration is read with the card. |

All use the same sentence: *an event, over what was drawn, held at the device, given to the box*. What differs is the
event and the judge.

**Order: the Inbox, asks, topics with their aliases, lines, chains.**

- **Asks** are second because they are the easiest, and the box's record of refusals lives there. With the asks on the
  part, that record is the server's own.
- **Topics** are small and held whole. They are the first place where a page must name what it drew.
- **Lines** come late because their words are sealed for each slot, and an erasure must reach the device's store too.
- **Chains** are last. They have several writers for each todo, the largest stores, and the skeleton that stays for them.
  The todo page's own `Taps` in `pile.rs` goes there.

The journal goes in the pull request that moves the chains. Until then it serves only the places that have not moved. No
place is ever served by both.

## 6. What is stored on phones today

I compared the tags v2.2.45, v2.2.46 and v2.2.47. **For the Inbox all three write the same forms.** The new thing in
v2.2.47 is the decision `Line`, which is another place's.

**The journal** (database `suzatary-decisions`, version 3). There is one row shape. For the Inbox it holds `Answer` or
`Vouch`, so there are five cases:

| Row | How it moves |
|---|---|
| 1. An answer, no object yet, hold free (also after failed tries) | Sealed over the proposal's heads in the tab's old store, without refused writes. An old row does not say what was drawn, and this is what the old build would have done. |
| 2. An answer, no object yet, still held | The same, as a waiting write. The page offers Undo again, for the whole wait. |
| 3. An object was made, and the store has it | The row goes. The object moves below. |
| 4. An object was made, and the store lost it | Sealed again from the event in the row. |
| 5. A vouch with no object yet | Sealed when the first chain reads. See the edge case below. |

**The replica's own writes** (log `inbox`, form 4). They stand in three kinds of record: the snapshot, an `Own` frame,
and a `StartedOver` frame. Parts of a log that did not read were set aside (`aside/inbox/`), and they can hold a tap too.
Each write has one of seven answers. Six are written by all three releases, and one is only read:

| Answer | How it moves |
|---|---|
| `Unsent`; `Refused` for trust or for later | The object goes in as kept and not sent. |
| `Refused` for good (`Final`, `Outdated`) | The object goes in with its words, so the card still says why. |
| `TakenAt { epoch }`; `Taken` (read only) | The object goes in. The box's first report says that it has it. This matters with no network: the card must not ask again. |
| `Over { epoch }` | Nothing to move. It is a name alone, and the rows from the box have it. |
| `LetGo` | Nothing to move. The person took it back. |
| `Again { turn, answer }` | Moves as the answer inside it. |

**How it is done, once.** A mover runs before the Inbox opens, whenever there is an old row or an old log. There are three
databases, and one transaction cannot cover them, so the order matters:

1. All the objects go into the new store, in one transaction.
2. The Inbox's rows of the journal are deleted.
3. The old log is deleted, with its parts set aside.

If it stops after 1 or 2, it runs again and puts in the same names. The log goes last because cases 1, 2 and 4 are sealed
over the heads that it holds. With each tap go the objects beneath it, where the old store has their content. The other
rows of the box do not move, and one pull brings them.

**What does not read.** The mover reads each row alone, so that one bad row does not stop the others. (Today one bad row
stops the reading of the whole journal.) A row or a part that does not read is not dropped in silence: the Inbox says once
that this phone kept an answer that it cannot read, and the person looks at the card again.

Two ways lose a tap in silence, and the mover must avoid both. `replicalog.ts` drops a log of another form without a
word. The `upgrade` in `objects.ts` empties every store when its version goes up. So the mover reads the old log
**before** either number changes.

**Edge cases**

- **The first opening after the update has no network.** The tab has its own taps, and no cards until the first pull. The
  Inbox says that it waits for the box. No card is drawn as untapped.
- **A vouch with no object, and the first chain is not on the device.** The Inbox says: "Your answers move to the new
  version when the box is in reach." This needs a vouch, no network, an empty chain and an update, all in one moment.
- **A tap was moved without what is beneath it, and the box was restored to before the card.** Nobody has the card, so
  the tap can never be judged. The Inbox says once, as for a row that does not read, that this phone kept an answer to a
  card that is gone. Then it lets the tap go. It is not counted in "not sent yet".
- **A deploy goes back to an older build.** The older build does not read the new store. Its cards ask again, and the
  taps that were not sent stay at the device until the next newer build. That is a limit, and the pull request says so.
  What the older build writes in that time is moved too, because the mover looks for old rows and not for a first time.
- **Two tabs, one old and one new.** The new worker takes over the page, as at every update. `CLIENT_MIN` goes up in the
  same pull request, so the box refuses the old one with 426.

**When the mover goes.** It is deleted when two things are true: 60 days have passed, and every trusted device that has
reported in the last 60 days reports a build that has the mover. A phone in a drawer does not hold it back for ever.
The report names the build of the page that sends it, and `suzatary device list` prints it with the day of the last
report. A build is a digest of the source, so two builds have no order. The day decides instead: the move raises the
write contract, and the box takes no report from a page below it, so a report the box took since that deploy is of a
page that has the mover. In two cases the day is not enough, and the build must be one the box served since the move: the
box went back to an older version in the 60 days, or the browser sends no `Sec-Fetch-Site`, and then the box does not
read the contract. The deletion is a row of its own, filed with the move. The mover is one file, and nothing else reads
an old form.

## 7. What the library lacks

In words that do not name this app. Those with a number are not in the library's note.

- **L1. A history that began again.** A server may replace its history by a new beginning. For the library that is
  another store, because its genesis has another name. What was taken in the old one is over. What was never taken is
  said again in the new one, by the way in of L5.
  **This covers the app's own migrations too.** Decided in review: a rewrite of a store that devices hold begins a new
  genesis. Every object then has a new name, so no signature of a device holds in the new store, and the box's signed
  snapshot over the new tips stands for them. The tool that rewrites belongs in the Prodrome, and does this by itself.
  The chains of todos are not rewritten in place at all. The decision `migrateforms` asks for a rewrite that keeps the
  genesis, so the pull request of the move revises it.
- **L2. A judge that knows who signed.** A rule can depend on the key: "this key may not do that". The judge gets the
  event, what its writer saw and what the server has. It needs the signer too.
- **L3. A write over a value, where the page holds the whole store.** Piece 1 gives a page the objects beneath a value.
  Here the page has the objects, but the value is older than the store. The write must rest on the heads that the value
  names, joined with the page's own writes that it shows. No object needs to travel. It is a smaller part of piece 1,
  and it is needed earlier.
- **L4. A wait whose length is the write's.** "Some seconds" is not enough. A letter to a stranger waits longer than an
  answer.
- **A count of what is not sent, without what still waits.** Both are "the device has it, the server does not". A page
  that counts the first must be able to leave out the second.
- **L5. A way in for what was kept elsewhere.** A device's store that starts from objects and refusals which another
  program kept, all in one transaction.
- **A server gets its own writes back.** After a restore, a device offers events that only the server may write. They
  must be admitted by the server's own proof, before the judge is asked. I read no line about it in the note.
- **Known there:** the judge (0), the key at the device (3), taking back (4), the device as a holder (2), one store and
  several pages (5), and the three things that the simulator cannot play yet.

## 8. The order of the pull requests

One pull request for each row. "The move" is the large one, so everything that can stand alone goes before it.

| | Pull request | Needs | What it deletes or gives |
|---|---|---|---|
| 1 | **The executor** looks in Sent before every mail (section 3). | – | The special case for the taps that were there at its start. |
| 2 | **A drawn card names what it was drawn from.** The field `over` on `ProposalRow`, and `suzatary tap` rests on it. | 671 | The search for heads in the skeleton, in `tap.rs`. |
| 3 | **The price with the drawn card.** | 671 | The pricing in the browser's Inbox reading, and the todo stores in it. |
| 4 | **The page's own build number** in the device's report. | – | The box's build in its place. The end of the mover depends on it. |
| 5 | **The judge.** `inbox_rule.rs` as a function of the event, who signed it, what its writer saw and what the box has, with today's behaviour. | – | The rule's own shape. |
| 6 | **The old forms, recorded.** The databases that build v2.2.47 really writes, one for each case of section 6, as fixtures with synthetic text. | – | What the mover is tested with. |
| 7 | **The move.** The shelf in the worker, the pages, whole texts, the mover, and the scene. | 1 to 6; pieces 0, 3, 4, 2, 5; L1 to L5 | The skeleton of the Inbox and its part of the two routes. Its journal rows, overlay and engine. `made`, `said_yes` and `Stance`. |
| 8 | The asks | 7 | `Asks` in the journal, and the record of refusals beside the asks for the places that moved. |
| 9 | Topics and their aliases | 8 | The same for the topics. |
| 10 | Lines | 9 | The lines' part of `ownlines.ts`. Its lock is the journal's too, so that stays until 11. `Outdated`, if no rule needs it then. |
| 11 | The chains of todos | 10 | `journal.ts`, `decisions.ts`, the lock, `journal.rs`, `writes.rs`, `Taps` in `pile.rs`, `Why::Unmade`. |
| – | The mover goes | 7, and the rule of 60 days | The mover. |

The work stops before 7 until the reviewer says that the library has its pieces.

The move is still large, and I looked for one more cut. Whole texts could go first. But that changes the form of the log,
so every phone would move its taps twice, and a phone that skips a release would need both movers. So it is one pull
request in a series of commits: the wire, the part, the worker, the pages, the mover, the deletions, the scene.

`docs/design/writepath.md` describes the journal. Each step takes out the part that is no longer true.

## Laws

The library tests its own. Here:

- **The scene**, in Prosopon's simulator, with this app's events, its judge and its page. It has a phone, a laptop and
  the box; a network that loses, repeats and reorders; a card that changes while it is on the screen; a box that is
  restored; and a phone that is not trusted yet.
- **The named test**, `a_tapped_card_never_waits_for_a_tap_again_unless_the_box_said_no`. At every step, in all three
  places: a card with a tap on this device that was not taken back is not drawn as one that waits. "The box said no" is
  a `Refused` tap, or a response that asks again. It runs once at 20,000 cases.
- **A mail is handed to the server at most once** if Sent shows it within the bound, for any history of the box, also one
  that goes back, and for any order in which taps arrive.
- **A tap is kept somewhere, or the person is told.**
- **What was signed was on the screen:** the closure of a tap's `deps` is the closure of what the card was drawn from,
  with this device's own taps on it.
- **The mover loses nothing:** for every state of the old journal and the old log, what was not sent before is sent
  after, once, and nothing that was let go comes back.
- The journeys of the gate, over a copy of the served stores.

## What the person sees

Nothing new, on purpose. The words are today's.

| State | What is on the screen |
|---|---|
| Before | The card with its buttons. |
| Just tapped, within 100 ms | The card leaves the list. The notice says "Answered: …" (or "Sending: …" for a mail) with Undo, and the pile's line says "sends in a moment". |
| On its way | The line in the pile says "on its way". |
| Kept, and the box is out of reach | The same line. After five seconds the mark says "1 not sent yet". |
| This phone is not trusted yet | The same line, and "This device is not trusted yet." with "Trust it →". |
| Refused | The card is back, with "Not taken by the box: …" and the box's words. |
| It did not work | The card is back, with the box's reason. |
| Settled meanwhile from another device | The card shows how it ended. |
| Done | "Done" and the time. |
| Undone | The card is back in its place, as before the tap. |
| The device could not keep it | Nothing new: the page sends it. |
| The device could not keep it, and the box is out of reach | "This phone cannot keep your answer. Leave this page open until it is sent." |
| The box drew a newer card than this phone can read | The old drawing, and after five seconds "This card changed. The new version is not here yet." |
| Just after the box started | A mail stays "on its way" for some minutes, while the box looks in Sent. |

What no longer happens: a card that comes back after a tap that took, "this phone could not write your answer" with its
button "Let it go", and a card that waits because its store does not read.

## Two simplicities

- **For the person:** a tap takes, or it says why not. "Kept but not written yet" is a state that nobody can explain, and
  it goes.
- **In the code:** five copies of a tap and the four rules between them become one object and two holders. The new parts
  are the field `over`, the judge in the library's shape, and a mover that goes away.

What an author can no longer write: a tap that rests on something that was not on the screen; a card on the screen that
cannot be answered; two objects for one tap; a page that knows of a tap which the store does not have. What the next
author must learn is one word, *holder*, and it comes from the library.

**The one new thing here is `over`.** It means "the heads of the proposal in the state that was drawn". The library has
heads, but a row of this app did not carry them. Its law is the third in the list above. By construction, a page can
seal a tap only from a drawn row. The word is the one that the Prodrome's users say already: a change is *over* what it
saw.

## How they would go about it

- **Conal Elliott** asks what a tap means. It is an event over what was seen. `standing` is a function of that event and
  a holder, so five copies are five approximations of one function.
- **Edward Kmett** wants joins alone: objects and reports only grow. Taking back does not grow, so it stays at one holder,
  before anybody else has heard of it.
- **Alexis King** puts the check where the card arrives. A drawn row whose heads are not held does not reach the page, so
  the page has no case for it.
- **Mark Miller** asks whose key it is. The phone's key says "I said yes to this". The box's key says "I did it". Neither
  can say the other's sentence, and a restored box believes its own signature.
- **Evan Czaplicki** reads the page and finds no word about sending.
- **Justin Le** writes the part's type first and lets the readings fall out of it.
- **The Rust maintainers** would not land the move before the library's pieces, and would want the deletions in the same
  pull request.

## What was decided

1. **The tab holds the Inbox whole.** Yes, with the growth beside it (section 3).
2. **`over` on the drawn row, and the tap rests on it.** Yes. The library's rule stays for what a page folds itself. A
   value that came from elsewhere brings its own heads.
3. **A card settled meanwhile is not a refusal**, and the judge does not compare what the writer saw. Yes.
4. **The Inbox waits for piece 5.** Yes.
5. **The move is one pull request.** Yes, after the six that make it smaller (section 8).
6. **When the mover goes:** the rule of 60 days (section 6).
7. **The price with the drawn card.** Yes, as its own pull request.
8. **The executor.** Yes, first of all, and simpler than I had it: always look before a mail is sent (section 3).

Changed by the answer: a device that cannot keep a tap (section 2), a moved tap whose card nobody has (section 6), and
what a card says when its `over` does not come (section 2). L1 is decided: a rewrite begins a new genesis.
