# Kept readings of a chain: one principled way, or none

Roadmap ask `fewercaches`, step 2. This document is a plan and changes no code. It is written as if
#484 has merged: `chain_set/nexts.rs`, the memo counter (`Memo.id`, `static MADE`) and the witness
list are gone. The main session reads this plan before any of its code is written.

## What is kept today

Four pull requests added kept readings to the chain set:

| PR | What it keeps | Where | Lines |
|---|---|---|---|
| #441 | A chain's member reading, by the instant of the last event it saw | `chain_set.rs`, `Remembered` | +79 −21 |
| #444 | The chain's rows and noted words, beside that reading | `chain_set.rs`, `Memo.rows`, `Memo.noted` | +127 −46 |
| #453 | Each row's next change between folds | `chain_set/nexts.rs` | +258 −18 (removed by #484) |
| #461 | The tab's own chain through the `Remembered` of the entry of its name | `app/wasm/src/chains.rs`, `todos.rs` | +57 −12 |

The idea of #441 is sound: a fold reads only the events dated at or before its instant (SPEC §1), so
its answer is the same at every instant from one event to the next. Two things are wrong with how it
is kept:

1. **The key is the instant alone.** `Remembered::memo` compares the last event instant it saw
   (`chain_set.rs:69–91`). That the value belongs to these objects and this policy is a comment
   ("hold it beside exactly the objects it read", `chain_set.rs:35`), and a second comment carries
   it into the tab ("`own` must hold the objects the chain was held with", `app/wasm/src/chains.rs:153`).
   A `Remembered` held beside other objects answers for the wrong chain, and no type stops it.
2. **It is mutable state beside an immutable value.** `read.rs`'s `Chain` is already a value made
   from content: its name, its policy, its heads, its DAG and its sides. `Read::moved` keeps an
   `Arc<Chain>` whose heads and policy did not move and reads every other chain again. The
   `Remembered` inside it is a `Mutex<Option<…>>` that each request overwrites.

The number #461 measured shows that the kept reading earns its place in the tab: on a fixture of
130 000 objects, the second `List` ask at a new instant fell from 4.0 s to 0.53 s. So the plan keeps
the reading and changes how it is kept. It does not delete it.

## What a kept reading means

**A kept value is a pure function of its key, and the key is content.** For a chain's reading, the
key has three parts:

- the hashes of the events read: the chain's objects whose event is dated at or before the instant;
- the policy: the chain's untrusted actors;
- the function: `fold::member`, `view::entries` without the price, or `context::own`.

The instant is not in the key. Two instants between the same two event dates read the same events,
so they have the same key and the same value.

**A fact that holds only for a while is a value paired with the instant it holds until.** A chain's
reading at instant `t` holds until the next event date after `t`, or for ever where no event is
dated after `t`. Two such facts compose by the earlier instant: a reading of the whole set holds
until the first of its members' instants. This is `NextChange::sooner`, which is a meet and is
already law-tested (`sooner_is_a_meet`, `chain_set.rs`).

From the meaning, two consequences follow:

- **Nothing is invalidated.** A new event makes new objects, so it makes a new key and a new value.
  The old value stays correct for the old objects.
- **Stale is not a state.** A value that is made from its content and that owns its content cannot
  disagree with that content. The only way to read a stale value is to pair a value with other
  content, so the plan gives no function that takes the two apart.

## The shape: an immutable value with lazy parts

The owner's words are "General Laziness is for instance". The chosen shape follows them.

**`Readings`** is one chain's readings at every instant. It is made from the chain's content and
owns it:

```rust
/// One chain's readings at every instant, made from its objects and policy and owning them. Each
/// stretch between two event dates is read at most once, when first asked.
pub struct Readings {
    held: Arc<Content>,                  // name, policy, DAG, sides: what `read.rs`'s `Chain` holds
    knots: OnceLock<Vec<Datetime>>,      // the distinct event dates, ascending
    stretches: OnceLock<Box<[OnceLock<Memo>]>>, // one per stretch, `knots.len() + 1`
}

impl Readings {
    pub fn of(held: Arc<Content>) -> Readings;
    /// The memo in force at `at`, and the date at which the next stretch starts.
    fn stretch(&self, at: Datetime) -> (&Memo, Option<Datetime>);
}
```

`Memo` keeps its lazy parts (`reading`, `rows`, `noted`), which already work this way: `rows` and
`noted` are `OnceLock`s of an immutable value. The new part is that the memo is found by position in
a sequence of stretches, not by a mutable slot that remembers one instant.

**Time is a lazy sequence of stretches.** Stretch `i` is the half-open span from knot `i − 1` to knot
`i`. `stretch(at)` is `knots.partition_point(|k| *k <= at)`, the same search as the Prodrome's
`Linked::stretch` (`fpl/src/link.rs:161`), which answers the standing in force and the knot at which
the next one starts. So "next change" from the events is the end of the current stretch, read off
the value. There is no reason for a witness or a counter: the memo is part of a value, and it cannot
be shared with a value that read other events.

**One door into the set.** `ChainSet::hold` takes `&Readings` and nothing else. `hold_remembered`
goes, and the bare `hold(Held)` becomes `hold(&Readings::of(…))` for the callers that read once
(`ChainSet::of`, the CLI's one-shot reads). A caller cannot pass objects and a memo separately,
because no function takes both.

### Chains that refer to each other

A `ChainSet` at instant `t` is a value over its members' readings at `t`. It keeps nothing of its
own:

- Each member contributes `Readings::stretch(t)`: its memo and its end.
- The set's prices, links and next changes read the instant inside a stretch (a `Decay` moves
  between two events), so they are computed per request, as today. #484 measured this: the set's
  next changes kept between folds saved at most 9 ms on any route.
- The set's own end is the earliest of its members' ends. This replaces the scan in
  `ChainSet::next` that walks every member's events for the first date after now
  (`chain_set.rs:446–456`).

**What holds memory alive.** A `Readings` lives as long as the value that owns it:

- On the box, the process's last `Read`. `Read::moved` keeps the `Arc` of every chain whose heads
  and policy did not move, so that chain's filled stretches stay. A moved chain gets a new
  `Readings`, and the old one is freed when the last request that holds it ends.
- In the tab, the entry of `Chains` for the chain's name, replaced at `Chains::hold`. `Todos` holds a
  `Readings` of its own replica, made at `Todos::new`, so the comment at `chains.rs:153` goes with
  the cross-object pairing.

Within one value, only asked stretches are filled. A request asks at the time now, which is in the
last stretch unless an event is dated in the future, so a value on the box fills one or two
stretches. A page at a past instant (`store_at`, the pictures) fills the stretch it asks. The empty
slots cost `knots.len() + 1` empty `OnceLock<Memo>`s, a few tens of bytes each; stage 1 prints the
figure for the live shape.

**What an appended event shares with the value before it.** The objects: the store layer keeps its
DAG and graph by the head set (`app/io-chains/src/objects.rs:52–58`), and that key is content. The
readings: nothing. By meaning, every stretch before the new event's date has the same key as before,
so it could be shared. In practice the new event is dated now, every stretch before it is in the past,
and no request asks there again. Sharing them would need a key per stretch (the hash of the events
read), which is the next section's alternative. The cold fold after an append stays the cost it is
today: 113 ms for `fold life` at depth 20 on the measured shape (#484's table), 4.5 s on #461's
fixture of 130 000 objects.

## Laziness or `memo::fold`: keep one

The Prodrome's `memo::fold` (`prodrome-memo`, `fold.rs`) is the combinator its AGENTS.md names for
every cached fold. It tabulates a pure function: an algebra over a tree, keyed by (algebra name, node
name), into a `Holder` (memory, file, or memory in front of a file). Law 51 says `memo f = f`
whatever entries were dropped. This repository already uses it where the input is a tree that
changes a little at a time: `app/lines/src/secretary/held_lines.rs`, and the store's
`store/memoised.rs` through a `Cache` keyed by the store's version.

For a chain's readings, the two shapes compare as follows:

| | Lazy `Readings` | `memo::fold` over the events |
|---|---|---|
| Key | None: the value owns its content | (function hash, name of the events read), per stretch |
| Stale | Not expressible | Not expressible (law 51), if every input is in the name |
| Shared across an append | Nothing | Every stretch before the new date |
| Needs | A sorted list of dates | A name per stretch: a hash over the events up to each date, and a `Holder` with an eviction policy |
| Fits | One value, asked at a few instants | A tree that is folded again after small changes |
| Code | About 40 lines here | The `Tree`/`Algebra` instances, the names, a holder, its lock |

The chain fold `registers::fold` is not a tree fold over the dated prefix: a member at instant `t`
filters by date, and the event DAG is ordered by ancestry, not by date. A `memo::fold` would first
need a balanced tree of the events ordered by date. That tree would buy the sharing in the third
row, which no request uses.

**Chosen: laziness.** `memo::fold` stays where it is used and gains no use here. Nothing of the
chain set uses both.

**What would move to the Prodrome.** The stretch sequence is generic: any fold that reads only the
events dated at or before its instant has one value per stretch between event dates. A
`Stretches<V>` (the knots and the lazy slots, with `stretch(at)`) belongs beside `fold::member` in
`prodrome-reading`, where `Linked::stretch` already uses the same search. It moves when a second
user appears (a tab reading of the inbox or the lines). Until then it lives in `chain_set.rs`, and
this plan does not add an upstream change.

## What goes

Counted at origin/master `d492a57` with #484 applied.

| What | File | Lines today | After |
|---|---|---|---|
| `Remembered`, its doc and derive | `app/signatures/src/chain_set.rs:35–37` | 3 | 0 |
| `impl Remembered` (the `seen` scan, the lock, the compare) | `chain_set.rs:69–91` | 23 | 0 |
| `hold_remembered` | `chain_set.rs:264–268` | 5 | 0 |
| The fresh `Memo::of(Ok(None))` arm and its comment | `chain_set.rs:286–288` | 3 | 1 |
| The event scan for `stamped` in `next` | `chain_set.rs:446–456` | 11 | 4 |
| `Chain.remembered` and its init; the match in `Read::set` | `chain_set/read.rs:28, 54, 132–146` | 17 | 6 |
| `Remembered` in `Chains`' tuple, the `own` match in `Chains::set`, the pairing comment | `app/wasm/src/chains.rs:17, 28, 52, 153–185` | 18 | 8 |
| `Held` built per ask in `Todos::fold` | `app/wasm/src/todos.rs:273–284` | 12 | 4 |
| `Memo` | `chain_set.rs:39–67` | 20 | 16 (the slot type of a stretch) |
| `Noted` | `chain_set.rs:54` | 1 | 1 (a type alias of a value, not a cache) |
| The counter and the witness | gone with #484 | 0 | 0 |
| **Removed** | | **113** | **40** |
| `Readings`: the type, `of`, `stretch`, docs | `chain_set.rs` | 0 | 38 |
| `Todos`' own `Readings` field and its making | `app/wasm/src/todos.rs` | 0 | 6 |
| **Source total** | | **113** | **84 (−29)** |

Tests: the law `a_kept_memo_reads_each_instant_as_a_fresh_one_does`
(`app/stores/tests/chain_set.rs:526`) stays and grows to cover the orders of asks below (about
+15 lines). `a_write_to_one_chain_rereads_that_chain_alone` stays as it is. Net over source and
tests: about −14 lines.

`app/io-chains/src/objects.rs`'s `Remembered` (the store's DAG by head set) is a different layer and
stays: its key, the head set, is content. It is named here so that nobody counts it twice.

## Laws

Each law is a property test over generated chains (the generators of `app/stores/tests/chain_set.rs`:
`pricing`, `begun`, `legacy`, a history of ten rewrites per todo), at the default case count.

1. **Kept equals fresh, at every instant and in every order of asks.** For a generated `Read` and a
   generated sequence of instants and of asks (`entries`, `noted`, `env`, `next`, in a generated
   order per instant), every answer of the kept `Read` equals the answer of `Read::of_objects` made
   fresh for that ask. This extends `a_kept_memo_reads_each_instant_as_a_fresh_one_does` with the
   order of asks.
2. **One stretch, one reading.** For instants `s` and `t` with the same count of knots at or before
   them, `stretch(s).0` and `stretch(t).0` are one value (`std::ptr::eq`), and the two ends are
   equal.
3. **The end is the next event date, exactly.** For every `t`, the end of `stretch(t)` is the least
   event date after `t`, or `None` where there is none. A fresh fold at every instant in
   `[t, end)` equals the fold at `t`.
4. **The set's end is the meet of its members' ends.** `ChainSet::next(name, &[], _)` (no rows)
   equals the `sooner` of every member's end, marked exact. With law 3, this is the scan it
   replaces, so the test compares the two before stage 3 deletes the scan.
5. **An append shares what did not move.** For a generated append to one chain, `Read::moved` keeps
   every other chain's `Readings` (`Read::shares`, the test-only `Arc::ptr_eq`), and every answer of
   the moved `Read` equals a fresh one (law 1 over the new objects). This is
   `a_write_to_one_chain_rereads_that_chain_alone`, made a property.

**Stale cannot be expressed in the types.** `Readings::of` is its only constructor; it takes the
content and keeps it. `ChainSet::hold` takes `&Readings` and reads the content from it. No public
function takes a `Readings` together with objects or a `Held`, and `Memo` has no public constructor.
The pin is the public interface of `chain_set`, which stage 1 checks with a `compile_fail` doc test
of the removed form (`set.hold_remembered(held, &remembered)` and `Memo::of` from outside the
module).

## What the person sees

Nothing changes in any state of any page. The times stay where #484's table and #461's table put
them: each stage reruns those measurements and states both. The code loses a mutex per chain and the
two comments that carried an invariant no type held.

## Stages

Each stage is one pull request of about 100 steps, buildable and tested on its own.

**Stage 1. `Readings` on the box.** Add `Readings` to `chain_set.rs`. Make `read.rs`'s `Chain` hold a
`Readings` in place of its `Remembered`. `ChainSet::hold` takes `&Readings`. Delete `Remembered`,
`impl Remembered` and `hold_remembered`. The tab still compiles through a temporary
`Readings::of` per ask in `app/wasm/src/chains.rs`, which reads every ask again, so stage 1 and
stage 2 land together on one deploy.
Proof: laws 1, 2, 3 and 5; the `compile_fail` doc test; `route_cost.rs` at depths 20 and 60 within
noise of #484's table; the printed size of the empty slots for the live shape.

**Stage 2. `Readings` in the tab.** `Chains` holds `(ChainName, Result<Readings, String>)`. `Todos`
makes its own `Readings` at `Todos::new` and passes it to `Chains::set(at, Some(&own))`. Delete the
pairing comment and the `own` match.
Proof: law 1 over the wasm `Chains` and `Todos` (a native test in `app/wasm`); #461's table rerun
on the same fixture (`life=3000,depth=40`): the second `List` ask stays near 0.5 s.

**Stage 3. The set's end from the stretches.** `ChainSet::next` takes the earliest member end in
place of the event scan.
Proof: law 4, first with both forms side by side in the test, then with the scan deleted; the
existing laws `next_is_the_meet_of_every_rows_answer` and
`between_two_observed_changes_every_row_reads_the_same` unchanged.

A fourth stage is not planned. `Stretches<V>` moves to `prodrome-reading` when a second reader needs
it, by a pull request to the Prodrome.

## Decisions this plan follows

`nokeptreading` (nothing here is kept on disk), `constructivemodel` and `nodefensiveguards` (the
type makes stale unexpressible, so no check guards against it), `fewerconcepts` and `oneowner` (one
value owns its readings), `movetonew` (no deprecation shim for `hold_remembered`),
`upstreamplacement` (what moves to the Prodrome, and when), `preferexistingtools` (the stretch
search of `Linked::stretch`, `NextChange::sooner`, and the existing law tests).
