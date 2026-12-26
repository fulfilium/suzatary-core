# Every write of a device goes through the journal

Task `journalall1`. A card's answer and a question already go through the journal of decisions. This
design guides the rest: the acts on todos, the writes to topics and the lines of a conversation.

## What a decision is

A **decision** is what a person chose on this device, at an instant: a card's answer, a completion, a
line. Its id is the hash of its canonical print, so a decision kept twice is kept once. The event it
becomes depends on the decision alone, so spelling it again gives the same event.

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
| Card answers and questions as decisions | `web/src/stores/decisions.ts`, `app/wasm/src/decision.rs` |
| The card and the mark drawn from the standing | `app/pages/src/card.rs`, `app/pages/src/outbox.rs` |
| The device tells the box of an `Unmade` decision, by its class and never its words | `POST /api/devices/report`, `SourceKey::Device`, `app/health/src/health/failure.rs` |
| The deploy's journeys over a copy of the served stores | `app/tooling/src/deploy/journeys.rs` |

## What is open

Every other write joins the journal, in one pull request.

- The chains' acts (`writeAct`, `appendAct`, `reviseAct`), the topic writes and the lines become
  constructors of the decision sum. The events of a topic write depend on the store's reading, so
  its decision is the write itself.
- `unsentWrites` and `rebase` in `web/src/stores/storeset.ts` go, because law 4 covers them. So does
  the notice each store shows when its own write fails.
- The composer's draft becomes the row of its line.
- "Did it" gains the hold, and with it an Undo ([`stillpage.md`](stillpage.md)).
- The same law runs with the new constructors in its generator, once at 20,000 cases.

The journal names no Suzatary type. It belongs in the Prodrome's replica module, and moves there with
the rest of `web/src/prodrome/`.
