# The pressed control is busy until its effect is answered: the pages

Row W4, stage 2 of `docs/action-states.md` section 8. Prosopon 809c75de marks the control a press
came from `aria-busy="true"` until every ask of that press is answered or let go. The pages kept
their own sets of presses in flight for the same fact. This change pins Prosopon there and deletes
the sets, so the host owns the fact once.

## How the roster would tackle it

- **Conal Elliott, what it means.** "Busy" is a fact about a press: it was taken and its asks are not
  all answered. It is not a fact about a todo or a card. The host knows it exactly, because it makes
  the ask handle and hears the answer or the let-go. A page that also keeps a set of its own
  presses has the same fact twice, and the copies can disagree (a set that is never emptied
  leaves a button dead).
- **Alexis King, the types.** A set of `Write` or `Act` values that only means "pressed, not
  answered" is a state a page could forget to clear. The host's mark cannot be forgotten: a node
  that leaves the view loses it with the node. We delete the set and the `insert`/`remove` pairs
  that kept it, and no new type takes its place.
- **Justin Le, composition.** `kit::button` is the one button of the pages. It lost its `busy`
  argument, so a button has one shape. The pair-code button is disabled for another reason (an empty
  field) and is drawn directly as that.
- **Edward Kmett, one general piece.** The one piece is the host's mark, already in Prosopon. Nothing
  generic is added here, and nothing here is generic over a schema, so nothing moves to Prodrome.
- **Evan Czaplicki, the architecture.** The model holds what the person decided and what the world
  answered. "The button is pressed" is the view's, and the runtime's, not the model's.
- **The Rust maintainers.** A removed field leaves no `_ =>` arm and no unused import; the compiler
  lists every reader.

Order: pin; fix the two changed signatures; delete each set after reading its readers; draw the
shots; changelog.

## Which sets go and which stay

| Set | Meaning | Decision |
|---|---|---|
| `todo.rs` `running: BTreeSet<Write>` | A button of this page was pressed and its write is not kept. Its readers: the guard in `begin`, `disabled` on the verb, Defer, Set level, Set moves and Save buttons, and the optimistic flip of a checklist line | Goes. The host marks the pressed button. |
| `todo.rs` `building: bool` | Two facts: the Build button was pressed and the write is not kept (covered by the host), and the page owes a jump to the conversation once the box files the card, and shows "Building…" until then | The second fact stays, as `filing`, with its doc. The first fact goes with `running`. |
| `todos.rs` `running` | The list's row button was pressed and its write is not kept | Goes. |
| `message.rs` `running` | The message card's Done was pressed | Goes. |
| `settings.rs` `running` and the `busy` of `leading` | A button of Settings was pressed | Goes. `Pairing::Asked` stays: it is the box's answer awaited (a code, or a card), and it draws "Trusting this device…". |
| `card.rs` `sealing` | A tap was sent and the tab has not kept it | Goes. |
| `card.rs` `following` | A fix is followed to the place the box serves once it performed it | Stays: it is a held answer, not a press in flight. `sending` is now only this. |
| `Pending::or`, `Heard` | The box's asks store | Stay. They read a state that lives beyond the press. |
| `Availability::Pending` | Prosopon's `Button` component | The pages draw no `components::Button`, so there is no use to delete. A later Prosopon stage removes the variant. |

Not touched: `answer.rs`, `held.rs`, `outbox.rs`, `web/src/shell/*`.

## What the person sees

One changed control: Done on a todo, at phone width (390 px).

| State | What the person sees |
|---|---|
| Before | "Done", pressable. |
| Just tapped (within 100 ms) | The button takes `aria-busy`, looks dimmed and takes no second press. The tab keeps the write at once. |
| On its way, past 300 ms | The dimmed button shows a spinner. The person knows the tap took and waits. |
| Kept on the device, box out of reach | The write is kept by the tab, so the button is answered and free again; the card of the outbox says the rest (not this change; W2). |
| Refused | The host takes the mark off with the answer; the toast says the refusal in its words; the button is pressable again. |
| Done | The mark leaves with the answer and the row reads done; Undo is in the toast. |

Behavior: simpler for the person. One wait, drawn the same on every button, where five pages drew
five waits (disabled, "sending", a flipped checkbox, a swapped row). One thing is more complex: a
checklist line no longer flips at the tap but when its write is kept (a few milliseconds; the line
is busy meanwhile). Code: simpler, five sets and their insert/remove pairs removed.

## What the e2e lanes found

The host's busy mark is not part of a view: `Runtime::fresh` draws none, so the patch law compares a painted tree
with the mark left out (`web/e2e/painterlaws.ts`). The mark also ends when the tab keeps the write, which is often
within milliseconds, so it is a wait and never the answer to a press. `answered` in `web/e2e/harness.ts` therefore
reads the page's words, not the mark; the Send tap on the secretary's page shows its answer (the question's turn)
a little after the press, as it did before this change, and the mark covers the gap. Putting busy into the page state
would bring back the set this change deletes.

## Departures

The note was written after the code in this session, because the sets' readers had to be read first
to know which stay. The picture lanes are named in the pull request.
