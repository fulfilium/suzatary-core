# The device write path as one thing

Task `writepath3`. This document is a design and changes no code. Its last section is the work as
rows that can run in parallel where their files do not overlap.

## What went wrong

From 12-14 05:50 to 12-16, no device could write to the Inbox store. A reader lost a field of an old
stored act, so that act's literal printed again to another name. The tab's reading of the inbox then
failed. `storeset.tap` reads the inbox (`inbox.whole()`) inside the inbox's turn before it spells the
tap, so it threw before `writes.own` kept anything. `acts.keep` rejected, the page showed a toast for
4 seconds, and the card was drawn again from the replica, which held no tap. The card looked as if
nobody had tapped it.

Four facts made the failure silent:

1. **The decision was kept after the store was read**, so a store that does not read loses the
   decision. Nothing on the device held it.
2. **The card draws from the replica's objects** (`ProposalRow.tapped`, a `TapDrawn`). A decision
   that never became an object is invisible to it.
3. **The toast was the only sign.** It went away, and nothing stood in its place.
4. **The box heard nothing.** Reads worked, so the device was in reach, but no path carried "I could
   not write" to the box. The live journeys were green because the scratch store holds no old object.

The reader's fix and the library's fix are other tasks (`tapsland1`, `admittedbytes2`). This design
makes the next failure of this kind visible on the card, on the device's mark and on the box, and
makes it delay a decision, never lose it.

## The design note: how the roster would tackle it

**Conal Elliott: what it means first.** A *decision* is a value the person chose at an instant: what
it is about, the answer, `at`, and the actor. Its meaning on the device is the set of objects in a
replica that *spell* it, and that set holds zero or one object. Every state the person can see is a
function of three things: the decision as the device keeps it, the replica's writes, and whether a
post of it is in flight. No state is stored twice.

**Alexis King: parse, do not validate.** The page makes a `Decision` once, at the tap, from what the
card drew. Everything that comes after reads that value. `Standing` is a closed sum. The two states
that exist only in the page are constructors of that sum, not flags. The decision's event is a total
function of the decision (`Decision::event`), so "is it spelled?" is a lookup, not a guess.

**Justin Le: pieces that compose.** The journal is generic over what a decision is (`D`) and over how
a store spells one (`spell: (D, Reading) -> Events | Unmade`). The inbox, the asks, the topics, the
chains and the lines are each one instance. The card, the mark and the report are three readings of
one `Standing`, and each one maps it to what it shows.

**Edward Kmett: one combinator with laws.** One operation, `settle`, runs after every change: a keep,
a landing, a load, a reset, a receipt, a pacer tick. It spells each kept decision that no object
spells yet. Its laws are below. Idempotence lets it run anywhere and as often as needed.

**Evan Czaplicki: the Elm architecture.** The card is `view(row, standing)`. It has no memory of its
own of what was tapped. The `sealing` set, `Follow::Sealing`, the toast and `tapped_line` go away.
The page's update makes a decision and asks the worker to keep it. The worker answers with readings.

**The Rust maintainers.** `Standing` and `Unmade` live in Rust (`app/pages`, wire generated). The
journal row is the decision's canonical print. The decision's id is the hash of that print. The
TypeScript holds rows and calls the core. Nothing new is `pub` outside its crate.

**What is deleted.** `TapDrawn` and its four constructors. `tapped_line` and the "Tapped … · not at
the box yet" line. `Cards::sealing` and `Follow::Sealing`. The fetch of the card key at tap time in
`acts.ts`. The "kept unsigned" and "were not handed over" toasts in `storeset.ts`, which a standing
and the report replace. In row 5: `storeset`'s in-memory `unsentWrites` and `rebase`, which are the
same journal kept in memory for the topic stores only.

**Order of the work.** The journal and `Standing` come first, then the card and the mark, which read
it. The report and the live journeys over a copy can start at once, against named interfaces. The
other stores join last.

## The one owner: the decision journal

A database of the device's own, `suzatary-decisions`, beside `suzatary-keys`. No replica's reset,
epoch change or compaction touches it, because the journal must survive anything that happens to a
replica. One object store holds one row per decision, keyed by the decision's id:

```
Row = { decision: <canonical print of Decision>, tried: Tried }
Tried = Untried | Failed { why: Unmade, since: Instant, tries: u32 }
```

`Decision` is one sum over the acts a person makes on this device. In the first rows it covers a card
answer and an ask. `Decision::event(&self) -> Event` is total and depends on the decision alone.
A typed value is sealed to the card's key when the decision is made, so the row holds the sealed
bytes and never the value. The entropy is drawn once, at that moment. This makes the event
deterministic and keeps the value out of every store in the clear.

### Who writes what

| Fact | Owner | Written by |
|---|---|---|
| What was decided | the journal row | `keep`, once, at the tap |
| The last failed try to spell it, and why | the journal row's `tried` | `settle` |
| The object that spells it, and its receipt | the replica's `Writes` (#412's `Writes::held`) | `writes.own`, `answered`, `refuse` |
| A post of it is in flight | `written.ts`'s lane for the store, in memory | `handOver` |
| A decision made in the page and not yet answered by the journal | the card's `Cards`, in memory, for one IndexedDB write | `update` |

A decision leaves the journal in three cases only. It is taken and its store has landed the box's
copy. It is refused, and the card it was about no longer asks, or a later decision on the card is
kept. The person lets it go (see "undone" below).

### `Standing`, named once

```rust
/// Where a decision made on this device stands: what the card, the mark and the report read.
pub enum Standing {
    /// Made in the page; the journal has not answered. Page only, for one IndexedDB write.
    Made,
    /// The journal holds it; no object spells it, and no try has failed yet.
    Kept,
    /// The journal holds it; the last try to spell it failed. `settle` tries again.
    Unmade { why: Unmade, since: Instant, tries: u32 },
    /// An object spells it, not signed yet.
    Spelled,
    /// Signed, and no post of it is in flight.
    Signed,
    /// A post of it is in flight.
    Sent,
    /// The box keeps it until this device is trusted.
    AwaitingTrust,
    Taken,
    Refused { why: String },
}

/// Why a decision could not be made into an object.
pub enum Unmade {
    /// The device's storage refused the journal: nothing is kept. Page only.
    Unkept(String),
    /// The store's reading failed: the store, and the core's error, which names objects by hash.
    Unreadable { store: StoreName, error: String },
    /// No signing key: the browser keeps none, or the one it keeps does not read.
    NoKey(String),
    /// The core refused to spell it. This is a bug, so it is reported at once.
    Spelling(String),
}
```

The brief's seven words map as follows. *Made* is `Made`. *Kept* is `Kept`. *Signed* is `Spelled`
and `Signed`. *Sent* is `Sent` and `AwaitingTrust`. *Taken* is `Taken`. *Refused* is `Refused`.
*Could not be made* is `Unmade`. `Unmade::Unkept` is the one case where nothing is kept, and the
person must tap again.

`Standing::of(row, writes, in_flight)` is a total function. It looks up the object whose event prints
as `row.decision.event()`. With no such object, the result is `Kept` or `Unmade` from `tried`. With
one, the result is the object's place in #412's `Writes::held` standing, or `Taken`.

### `keep` and `settle`

`keep(decision)` writes one row and answers. It reads no replica, fetches nothing and waits for no
store's turn. Its answer is `Kept`, or `Unmade::Unkept(why)` when IndexedDB refuses the write.
`acts.keep` resolves on that answer, so the page knows within one write that the device holds the
decision.

`settle(store)` runs in the store's turn after each keep, landing, load, reset, receipt and pacer
tick. For each row about that store whose event no object spells, it reads the store, calls `spell`,
and keeps the object through `writes.own`. Then it hands the store over as today. A failure writes
`Failed { why, since, tries }` to the row and stops for that store until the next trigger. The pacer
is `written.ts`'s: one second, doubling to a minute.

The laws (one property test over sequences, AGENTS.md §8: it orders events and guards against data
loss):

1. **Keep reads nothing.** `keep` answers `Kept` when every replica's reading throws.
2. **At most one object per decision.** For any sequence of keep, settle, crash, reload, reset,
   receipt and landing, no two objects of a replica carry the same decision's event.
3. **Nothing lost.** At the end of any such sequence, each decision is `Taken`, `Refused`, let go by
   the person, or still in the journal.
4. **A reset costs nothing.** A reset drops the replica's unsent objects. Each decision they spelled
   reads `Kept` again and is spelled over the new heads by the next `settle`. This is what makes
   `storeset.rebase` a special case in row 5.

The law runs at 20,000 cases before the row that adds it is ready. A failing seed goes into the
regressions file.

### The cases that read outside the device at the tap today

- **A typed value** reads the card's key from the box (`cardKey`, `acts.ts:58`). The page instead
  fetches the key when it draws a card that asks for a value. The person types before they tap, so
  the fetch has time. If the key is not on the device at the tap, the tap is `Unmade::Unkept` with
  "This answer is sealed for the box, and this phone has not reached the box since the card came.
  Try again with signal." The value is never kept in the clear. A card key carried as an inbox object
  would remove this case, but it needs a new stored kind and a migration for a state that needs a
  card drawn with no signal at all. It is not worth that.
- **Endorse** signs with the device key in the page. A failure is `Unmade::NoKey`, drawn on the card.
- **A fix** goes on to a place the box makes. Its `Follow` stays, keyed on `Taken` and the card's
  move. `Follow::Sealing` goes, because `Made` replaces it.

### Is this #412's path?

It is the same path. #412 is its lower half, and it merges as it stands. #412 reads the objects that
replicas hold and have not handed over (`Writes::held`, `Standing = Sending | AwaitingTrust |
Refused`), and shows one mark for the device. It cannot see a decision that never became an object,
which is the case of 12-14. The journal is the upper half. Its `Standing` is #412's standing, with
`Made`, `Kept`, `Unmade` and `Taken` added in front of it and after it.

After #412 merges, one change is made to it, in row 2 and not in #412: the mark reads
`Standing` over the journal joined to `Writes::held`, not `replicasync.held` alone. With that change,
an `Unmade` decision shows in the mark. #412's store law, its wasm export and its `Outbox::step` stay.

## What the person sees

A card answer, at phone width. The simple behavior is that the tap takes at once, and only a refusal
or a loss speaks.

| State | What the person sees |
|---|---|
| before | The card with its buttons. |
| just tapped (within 100 ms) | The card leaves the open list. (`Made`, then `Kept` within one IndexedDB write.) |
| on its way | Nothing more. (`Kept`, `Spelled`, `Signed`, `Sent`.) |
| kept on the device, box out of reach | The card stays gone. After 5 s the mark reads "1 not sent yet" (#412). Its list names the card, with Open. |
| waits until this device is trusted | The card stays gone. The mark reads "1 not sent yet" at once, and its list says "waits until this device is trusted, in Settings". |
| could not be made (kept) | The card comes back into the open list within one second, with "Not sent yet: this phone could not write your answer (the Inbox on this phone does not read). It is kept here and goes by itself when it can." and one button, "Let it go". The mark reads "1 not sent" at once. The box is told (below). |
| could not be made (not kept) | The card keeps its buttons, with "This phone did not keep your answer (<why>). Tap again." |
| refused, with its words | The card comes back into the open list with "Not taken by the box: <the door's words>" and its buttons. |
| done | The card stays gone. It is under "Settled today" once the box performs it. |
| undone | "Let it go" on a card that could not be made drops the kept decision, and the card shows its buttons again. A decision that is spelled cannot be undone: no act un-taps a card. |

What the person must know is one rule: a tap takes. They must act in only two cases: the card came
back with words, or the phone did not keep the answer. Both cases speak on the card, where the
person tapped, and not in a toast.

The pictures belong to row 2, which changes the page. This document changes no page, so it has none.
Row 2 plays each state at phone width with the e2e harness. It holds `Unmade` with a store whose
reading throws, and holds `Kept` by blocking the post route.

## The device tells the box

**What.** A report, signed by the device key:

```
DeviceReport {
  build: { version, build },           // newbuild.About
  at,
  holding: { kept, unmade, spelled, signed, sent, awaiting_trust },   // counts
  unmade: [ { class, store, since, tries, error } ],                    // at most 8, oldest first
}
```

`class` is the `Unmade` constructor. `error` is the core's error text, cut to 300 characters. It
names objects by hash. A report never carries a decision's fields, a note, a value or a card's
words. A standing test pins that a report made from decisions that hold a note and a sealed value
contains neither. That boundary is a privacy boundary, so AGENTS.md §8 asks for the test.

**When.** From the worker, when the counts change (after 2 seconds of quiet), on each load, and every
15 minutes while any count is not zero. One report of zeros follows the last non-zero one.

**How.** `POST /api/devices/report`, a route of its own. It does not go through a store, because the
report must not share the fate of the store that failed. The route asks `Trust::admits` as every
write does (the guard `Device`), and `app/cli/tests/writes.rs` names it. An untrusted device's decisions are
`AwaitingTrust`, and the device-trust card in Settings already speaks for those. Android is a
WebView. Its own code calls only `/api/portal` and the OAuth consent routes, so the APK needs no
change.

**On the box.** `SourceKey::Device(PublicKey)` is a new source in `app/health`. Its register is the
latest report from that device. Settings draws one line per device that holds something, in the
group "This box", for example "Device abcd1234…: 2.1.499 (abcd123): 3 answers it could not make, the
oldest since 2026-12-14 05:50 UTC: the Inbox store: the inbox does not read". A device whose report reaches the box is in reach, so a decision it holds
past a bound is a fault, not a lack of signal. Two bounds file an agent todo on the upkeep chain, by
the existing `failuresaretodos` path: any `Unmade` for 10 minutes (`Spelling` at once), and any
`Kept`, `Spelled` or `Signed` for 30 minutes. The todo names the device, the build, the class, the
store and the error, and never the person's words. A report of zeros marks the source healthy. A
device that never reaches the box again tells it nothing. Its mark still speaks on the device.

## The live journeys over a copy of the real stores

The deploy's journeys (`app/tooling/src/deploy/journeys.rs`) run `web/e2e/journeys.test.ts` against
the fixture server over a scratch store. That store holds no old object, so it was green throughout.

A third fixture world, `copy`, is added beside `proposed` and `before`:

1. The deploy copies the served stores into the run's own `Scratch` directory on the box: the inbox,
   the asks, the topic stores and the chains' object files. The lines are copied without their keys,
   so their words do not read in the copy. A reflink copy is used where the file system has one. The
   `Scratch` is removed when the run ends.
2. The fixture binary serves the copy on loopback with the fixture's whois, the scripted model and the
   recorded transport. A tap performs nothing outward. The copy's trust registry gets the journey
   device's key appended, in the copy only.
3. The writing journeys file their own card into the copy through the fixture's seam and tap it, so
   that no real card is answered even in the copy. The device must still read every old object of the
   store to spell the tap, and that is the case of 12-14.
4. Each journey must end with every decision `Taken`, and with no `Unmade` in the report the box
   recorded. A report with `Unmade` names the journey red with the class and the error.

**No real data leaves the box.** The copy, the browser and the server are on the box, over loopback.
The copy world writes no screenshots (`SUZATARY_E2E_SHOTS` is unset for it). Its failure lines print
the journey, the step, the class and the core's error, which names hashes, and never page text. The
verdict goes to the deploy's terminal on the box. The copy world runs only in the live half (the
deploy and the nightly gate), which already reads the owner's stores. GitHub's tree half never runs
it.

## Two simplicities

**Behavior, simpler.** Today a card answer can show six states: the button, a spinner, the toast
"Tapped", the buttons back, "Tapped HH:MM · at the box", and the outcome. With this design the person
sees the card leave, and rarely the card back with words. The person cannot reach a state in which
the device dropped a decision, and the box sees what the person sees. One thing is new for the
person: "Let it go" on a card that could not be made. It is the only way to drop a kept decision.

**Code, simpler in shape and larger at first.** The journal is new: about 150 lines of TypeScript,
generic, and about 200 lines of Rust for `Decision`, `Standing` and the law. The report adds a route,
a source key and a page line. The deletions are the card's own memory of taps (`sealing`,
`Follow::Sealing`, `tapped_line`, `TapDrawn`), three toasts, the card-key fetch at tap time, and in
row 5 `unsentWrites` and `rebase`. After row 5 every store writes through one path, where today each
store has its own (`tap`, `ask`, `write`, `seal`, `writeAct`).

## Where each piece belongs

- `journal.ts` (keep, settle, the row) and `Standing`'s object half are generic over a schema. They
  belong in the Prodrome, beside `replicasync` and `Writes`: `web/src/prodrome/journal.ts` here,
  with no Suzatary type, so that it can move up to the Prodrome's replica module. `Writes::held`
  (#412) joins the Prodrome's store crate in the same move.
- `Decision`, `Unmade`'s words, the report, `SourceKey::Device` and the card are Suzatary's.

## The rows

Each row lands as a series of commits and is one pull request.

**W1. `journal`: decisions kept before any store is read.** Moves: add the `suzatary-decisions`
database and `web/src/prodrome/journal.ts` (`keep`, `settle`, the row). Add `Decision` and
`Decision::event` for card answers and asks, and `Standing::of` in the wasm. Add
`holds_event(print)` on the object stores, indexed by event print. `acts.keep` keeps first, then
`settle` spells. Typed values are sealed at keep time. The card key is fetched when the card is drawn.
The two toasts in `storeset.tap` and `storeset.ask` go. Proof: the four laws above, one property test
at 20,000 cases once (the committed count is what the suite affords), and an e2e scene in which the
inbox's reading throws: the tap is `Unmade`, survives a reload, and is `Taken` once the reading is
mended. Files: `web/src/prodrome/journal.ts` (new), `web/src/stores/decisions.ts` (new),
`web/src/stores/acts.ts`, `web/src/stores/storeset.ts`, `web/src/stores/written.ts`,
`app/wasm/src/decision.rs` (new), `app/wasm/src/object_rows.rs`, `app/wasm/src/tap_event.rs`,
`app/pages/src/standing.rs` (new), `web/e2e/offline.test.ts`. It needs #412 merged first.

**W2. The card and the mark draw from `Standing` alone.** Moves: replace `ProposalRow.tapped:
TapDrawn` with `decided: Decided` (`Undecided | Decided(Standing)`), joined in the worker's `Taps`
reading. Draw the table above. Delete `TapDrawn`, `tapped_line`, `Cards::sealing`, `Follow::Sealing`
and the "Tapped" toast. Feed #412's `Outbox` from the decision reading, so that `Unmade` shows in the
mark. Proof: `Cards` tests that the card's view is a function of `(row, standing)`, and the shots at
phone width, one per state, read before and after (WEB-SPEC's laws). Files: `app/pages/src/card.rs`,
`app/pages/src/pending.rs`, `app/pages/src/outbox.rs`, `app/topics/src/wire/topics.rs`,
`app/wasm/src/` (the `Taps` reading), `web/src/stores/storesync.ts`, `web/e2e/shots.test.ts`. It runs
after W1.

**W3. The device reports, and the box files a todo.** Moves: `DeviceReport` in `app/api/src/wire.rs`.
`POST /api/devices/report` in `app/server/src/serve/devices.rs`, behind `Trust::admits`.
`SourceKey::Device` in `app/health/src/health/source_key.rs`, its line on the source health page, and
the two bounds to an upkeep todo. `web/src/stores/report.ts` (new) sends from the worker. Proof: the
privacy test above (a report carries no field of a decision), `writes.rs` names the new route, and an
e2e scene in which a held `Unmade` reaches source health. Files: those named, and
`app/cli/tests/writes.rs`. It can start at once against the interface `decisions.counts()` and
`decisions.unmade()`. It touches no file of W1 or W2 except one call where the worker starts.

**W4. The live journeys over a copy of the real stores.** Moves: the `copy` fixture world. The deploy
copies the served stores into its `Scratch` and passes the path. The fixture server takes a
`--copy-of` directory and appends the journey key to the copy's trust registry. The writing journeys
file their own card into the copy and require every decision `Taken`. Shots are off for this world.
Proof: a deploy rehearsal on the box, and the same run with a store that holds an object which
reprints to another name (made by the test from the copy), which must go red and name the class.
Files: `app/tooling/src/deploy/journeys.rs`, `scripts/web-e2e.sh`, `web/e2e/journeys.test.ts`,
`web/e2e/harness.ts`, the fixture's seam in `app/server` (its `fixture` feature only). It is
independent of every other row and can run now. With only this row, the deploy of 12-14 would have
gone red and reverted.

**W5. Every other write joins the journal.** Moves: the chains' acts (`writeAct`, `appendAct`,
`reviseAct`), the topic writes and the lines become `Decision` constructors. A topic write's events
depend on the reading, so the topic `Write` itself is its decision, and its event print names the
write. Delete `storeset`'s `unsentWrites` and `rebase`, which law 4 now covers, and the per-store
`failed` toast. The composer's kept draft becomes the line's journal row. Proof: the same law, with
the new constructors in its generator, at 20,000 cases. Files: `web/src/stores/storeset.ts`,
`web/src/stores/sync.ts`, `web/src/stores/chainsync.ts`, `web/src/stores/topics.ts`,
`app/wasm/src/decision.rs`. It runs after W1 and W2.

W1 must come first. W3 and W4 can run beside W1 and W2. W5 runs last.
