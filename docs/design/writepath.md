# Every write of a device goes through the journal

Task `journalall1`. A card's answer, a question, an act on a todo, a change of a topic and a line of a
conversation go through the journal of decisions. A device has no other way to write.

## What a decision is

A **decision** is what a person chose on this device, at an instant: a card's answer, a completion,
a line. Its id is the hash of its canonical print, so a decision kept twice is kept once. The event
an answer or a question becomes depends on the decision alone, so spelling it again gives the same
event.

The journal is a database of the device's own, `suzatary-decisions`, apart from every replica. A
replica can be reset, or its reading can fail, and the decision is still there. A typed secret is
sealed to the card's key before it is kept, so the journal never holds the value.

## Where a decision stands

`Standing` in `app/store/src/replica/journal.rs` names it: `Held` (Undo still drops it), `Kept`,
`Unmade` (the last try to spell it failed, with why, since when and how many tries), `Sending`,
`AwaitingTrust`, `Refused` and `Taken`. The card, the mark "1 not sent yet" and the device's report
to the box all read this one value.

- `keep` writes one row and answers. It reads no replica and fetches nothing.
- `settle` runs in the store's turn. It spells each decision that no object spells yet, and hands the
  store over. A failure is written on the row, and the next turn tries again.

A decision leaves the journal in three ways only: the box took it (its object then stands in the
store until the box's rows hold it); the box refused it, and its card no longer asks or has a later
decision; or the person let it go.

## The laws

One property test holds them, over sequences of keep, settle, crash, reload, reset, receipt and
landing.

1. **Keep reads nothing.** `keep` answers when every replica's reading throws.
2. **At most one object for each decision.** No two objects of a replica carry one decision's event.
3. **Nothing lost.** At the end, each decision is taken, refused, let go, or still in the journal.
4. **A reset costs nothing.** A decision whose unsent object a reset dropped is `Kept` again, and the
   next `settle` spells it over the new heads.

## What is built

| Part | Where |
|---|---|
| The journal, and its rules in the core | `web/src/prodrome/journal.ts`, `app/store/src/replica/journal.rs` |
| Card answers, vouches, questions, acts on todos, changes of topics and lines as decisions | `web/src/stores/decisions.ts`, `app/wasm/src/decision.rs` |
| The card and the mark drawn from the standing | `app/pages/src/card.rs`, `app/pages/src/outbox.rs` |
| The device tells the box of an `Unmade` decision, by its class and never its words | `POST /api/devices/report`, `SourceKey::Device`, `app/health/src/health/failure.rs` |
| The deploy's journeys over a copy of the served stores | `app/tooling/src/deploy/journeys.rs` |

## The acts, the topics and the lines

Every other write joined the journal in two pull requests: first the topics and the acts, then the
lines. This section is the design of both.

### The sum

A decision is the write a person chose, with its instant and its actor. `Decision` in
`app/wasm/src/decision.rs` keeps the choice as `Chose`, a sum of six:

| Constructor | What the person chose | What its event needs beside the decision |
|---|---|---|
| `Answer`, `Ask` | a tap on a card; an ask of the box | nothing |
| `Write` | a write of one todo: add, update, edit, level, a lifecycle event ("Did it", `Tended`, included), confirm, undo or redo | the chain's reading: an added todo's id is one no todo has, and an undo inverts the last event |
| `Topic` | add, remove or rename a topic | the topics' reading: no event where it already holds the write |
| `Vouch` | a device card answered by vouching for its key | the first chain's reading, whose registration of the key is what the device signs |
| `Line` | a rename, a question, a stop, an erasure or `Again` | the lines' reading, and random bytes for the seal |

So the sentence "the event depends on the decision alone" holds for two of the six, and nothing
may rest on it. The journal finds a decision's objects by their names, and never by an event's id.

### A row knows its objects by name

A row keeps the **names** of the objects it was spelled as. A write can be several events, so it is
a list. The names are written on the row before the store appends the objects:

1. plan the events over the store's reading;
2. seal and sign them, which gives their names;
3. write the names on the row;
4. append the objects in one transaction.

A crash after step 3 leaves names that no store holds. `Objects::seen` answers `Nowhere` for them,
and the next `settle` spells the decision again. No second object stands, because the first never
did. A crash after step 4 leaves names the store holds, so nothing is spelled. `seen` also reads the
rows the box landed, so a decision the box took before a reset is known as taken after it.

A row reads as the least advanced of its names: it is taken when each of them is. When some stand
and others do not, `settle` seals only the missing events. The lines are the exception: an edit is
two lines and the second rests on the first, so `settle` lets go of those that stand and seals the
whole decision again. For a chain the row therefore keeps each event beside its name. An added todo keeps the id it was first given, and an undo inverts the event
it inverted when it was first spelled, whatever has landed since. If another device took that id
meanwhile, the todo has two creations: a conflict, as when two phones add it at once.

A topic write is planned again from the decision, and so is a line. A topic's plan gives no event where
the reading holds the write, and a line's events name lines of the epoch the box left. A plan with
no event drops the row.

### One settling at a time, in the order of the taps

- **A lock of the device.** Each tab has its own worker, and `exclusive` orders the work of one tab.
  Two tabs that settle one row at the same moment would each spell it. The settling of a store
  therefore runs under `navigator.locks`. The lock covers the
  work on the device alone: read the rows, plan, seal, write the names, append. No request to the box
  runs under it, so a slow network never holds it. A tab waits two seconds for the lock, then leaves
  the rows as they are and tries again at its next turn.
- **A tab frozen with the lock.** A phone can freeze a tab between two of those steps. Every other tab
  then still keeps what a person taps, still pulls, and still posts what is sealed. Its new rows wait,
  and the mark counts them as "not sent yet". The lock is free again when the frozen tab wakes and ends
  its few steps, or when the browser throws the tab away. No tab takes the lock by force: the frozen
  one would wake in the middle of its steps and append a second object.
- **An order.** A second write to a topic rests on
  the first, and a question on the one before it. `keep` gives each row the next serial number in
  its own transaction, and `settle` goes in that order. A row that fails holds back the later rows
  of its own todo, topic or conversation, and no others.

### The laws, with every constructor

The four laws above stay, and three of them say more.

1. **Keep reads nothing.** An act on a chain is kept first. No network, a chain that has not landed
   and a key the box does not trust yet become the row's standing.
2. **At most one object of a decision stands.** An object stands while its answer is not `LetGo`.
   The earlier wording, "carry one decision's event", is false for a line, whose seal differs each
   time.
3. **Nothing lost.** A decision leaves in the three ways above, and in a fourth: the core refuses to
   spell it for a reason that no later try cures (a text too long, an id that is taken, a todo that
   is not there). The form that made it is told, and keeps what the person typed. So a
   form waits for the first settling, and a tap does not.
   *A form before the first copy.* Settling needs no network, so with no connection a form is saved as
   it is with one. On a chain that has not landed, the first settling cannot say yes or no. It answers
   "kept", and the form closes as it does when it is saved. The mark then says of it that the change
   waits for this device's first copy. The words are in the row, so a reload loses none of them. If the
   core refuses the row once the copy is there, the mark says why and shows the words, until the person
   lets the row go.
4. **A reset costs nothing**, after a reload too. The rows are on the disk, so a reload between the
   box's new epoch and the next write loses none of them.

**A write given again (#651).** That change gives an object that was let go and written again a new
*turn*. Two of these laws depend on it. A decision whose stranded object was let go, spelled again
over the same heads, has the same name. Without the turn the device takes that name for the one it
let go and never sends it, and law 4 is false. With the turn, law 2 still holds: the same name in a
later turn is one object. The row keeps no turn, because `seen` answers `Nowhere` for a name that
was let go. The rule about when a write is let go stays: only when it is stranded, and `reseal` runs
each time the lines move.

The one property test (`a_decision_is_spelled_once_and_never_lost`) has, in its generator: a
decision of several events, a crash between the names and the append, two tabs that settle at once,
a write let go and spelled again over the same heads, and a late receipt of an earlier turn. It ran
once at 20,000 cases. It is in two halves: the core's (`app/store/src/replica/journal.rs`) holds the rule
of a row over any sightings, turns and receipts, and the device's (`web/test/decisions.test.ts`) holds the
real journal and its settling over two tabs, with crashes, frozen locks and resets.

### The stored shape

`suzatary-decisions` is at version 3: a row has its serial and its spelled objects. The
`upgrade` hook that gave version 2 its `hold` rewrites the rows, and no reader of the old shape
stays.

A version 2 row has no names, and the hook cannot read another database to find them. A row lives
from a tap to its receipt, so on the day of the update a device holds none or a few. Such a row is
spelled once more. The choice is to accept that second object: it carries the same event, and an
inbox card or an ask that already took its answer does not take another. An asking
writes no register, so the answer stands whatever asking rests on it:
`an_asking_handed_over_again_keeps_its_answer` in `app/stores/tests/executor.rs` holds this for each
`Ask`.

A line's words are in the journal's row, which goes when the box takes the line. What empties a record of `own/lines` at
an erasure empties the line's row too. A typed secret is sealed before it is kept, and its row goes
once its card is answered.

Version 3 is the last change of the shape: the lines need no more of a row. A line whose refusal was
acted on is a row that is dropped, so no field says so.

What a device posts does not change, so `CLIENT_MIN` stays.

### What goes

The first pull request took these away:

| What | Held by |
|---|---|
| The unsent topic writes held in memory, and `rebase`, which wrote them again after a reset | law 4 |
| `holds_event`, which found a decision's object by its event | the row's names |
| "nothing was recorded", and the waits before an act is kept | law 1 |
| "this device holds no copy of this chain yet", for a write, an undo and a vouch | law 1: the row waits for the first copy |
| `appendAct`, `reviseAct`, `writeAct` and the vouch's own path | one `decide` in `web/src/stores/storesync.ts` |

`tap` stays beside `decide`: it seals the value a tap types, and keeps one answer for each card. `decision_event` stays for the two constructors whose event needs no reading.

The second took these away:

| What | Where | Held by |
|---|---|---|
| `asked`, `askedOf`, and their Rust | `web/src/stores/ownlines.ts`, `app/wasm/src/own_row.rs` | the row of the line |
| `seal` | `web/src/stores/storesync.ts` | `decide` |

The keys and seen marks of `own/lines` stay: they are not writes. The names of the refused lines a
person dismissed stay too (`acted`), because a dismissal also lets go every line that rests on them.

### What a person sees

- An act made with no network, or before the chain has landed, is kept and counted in "1 not sent
  yet". The mark, opened, says what the act waits for.
- A person opens a todo on a new device and taps Done before the first copy is there. The tap is kept, and the todo is done once the copy has landed. A browser scene
  holds the first pull back, taps once, lets the pull go, and reads the todo as done.
- A vouch for a new device is kept in the same way. Its signature is made when the row settles, over
  the registration that the first copy holds.
- A change that could not be written is said in one place, the mark, with the reason and the words
  that were typed. A hand-over to the box that fails keeps its notice.
- "Did it" is held for five seconds, with an Undo in the notice of the act on every page, and on
  its item in the pile "Settled today", where the todo goes at the tap ([`stillpage.md`](stillpage.md)). The hold is the only Undo it can have: the
  chain cannot undo a `Tended`. A later act on the same todo ends the hold, because that act rests on
  the one before it.
- A line that an older build kept on the device, and that the box's new epoch leaves behind, has no
  row to spell it from. It is posted, the box refuses it, and the page shows it with its words.

### A departure: the composer's draft stays a draft

The first plan made the composer's draft the row of its line. A draft is what a person has not
chosen yet: it changes with each key, and two devices' drafts meet as a conflict to settle. A
decision is chosen once and never edited. They are two ideas. The draft is emptied when its line is
kept, and from then the row holds the words.

### The order of the work

Steps 1 to 3 were one pull request and steps 4 to 6 the next. The stored shape changed in the first
alone.

1. The rows' names, serial and lock, with `Answer` and `Ask` on them, and the property test.
2. `Topic`, and `rebase` goes.
3. `Write` and `Vouch`, and the waits of `chainsync.ts` go.
4. `Line`, and the lines' second journal goes.
5. The device's report names a chain as it names a store (`StoreName`).
6. The hold of "Did it".

The journal names no Suzatary type. It belongs in the Prodrome's replica module, and moves there
with the rest of `web/src/prodrome/`.
