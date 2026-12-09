# One owner per fact: the device's replica, and the box's readings (2026-11-02)

Status: open. Roadmap `coreskeleton` (stage 3's timing target, measured at 843cc94, the lines' take: a node's
text form is spelled when asked for and `Outlines::hold` copies a key only on a miss, which cuts the take's mean
by 122 ± 46 ms (579 to 457) over 18 loads of each build. The stream answers a median 1.3 s from asked, not under
1 s, and the first draw is a median 2.4 s, under 2.5 s in 10 of 18 loads. The core module, measured at 34ddff0,
cannot reach 1 s on the present design and its cut is not made. The names' `Hash` is now 32 bytes (Prodrome
62d9f5e): in the browser the take falls by 170 ± 40 ms (612 to 442 over 18 loads of each build), the stream answers
a median 1.45 s from asked (1.70 before) and the first draw is a median 2.84 s (3.08 before), under 2.5 s in 3 of 18
loads. The content's read by name (the stream's 61 names no longer scan the store's 17,396 keys) holds the stream's
content 257 ± 70 ms sooner; the stream answers a median 1.31 s from asked and the first draw is a median 2.40 s, under
2.5 s in 12 of 18 loads. Neither target is met at that host. The wait for the worker's `ready` is the core's compile (0.32 to 0.42 s of 500 to 690 ms from the worker's start) and the stream waits on it 0.09 to 0.19 s, not 0.29 to 0.50; starting the worker as the loader names the build is not kept (the answer falls 56 ± 81 ms, the first draw rises 172 ± 132 ms). On another host master's medians are 0.93 s and 1.81 s, so the targets are not claimed. The page's own compile of the same module is cut: the worker compiles the module once and hands it to the page, which makes its core from it. On a third host, in 20 alternating runs of 3 loads, the stream answers a median 1.11 s from asked (master 1.41 s) and the first draw is a median 2.30 s (master 2.64 s), under 2.5 s in 18 of 30 loads (master 11 of 30). The first draw's target is met at that host and the stream's is not, so the timing stage is not done: the largest cause left is the lines' restore (0.33 s, 30 % of the answer). The next causes are the module's size, the lines' restore, the decode's per-line strings and key names
(123,055 allocations) and a one-child index for `Outlines::hold` (its allocations fall by 58 % and its time by less than
the spread, so it is not kept), §5 item 3). Stages 6 to 9
have no roadmap task of their own yet; stage 6's writes meet `localwrites`.

The decision is `oneowner`. Each fact has ONE owner, and everything else is a
view of it, never a copy with a life of its own. On the device the core's
worker owns every replica (skeleton or objects, keys, the prints it holds, the
box's word and the frontier), persisted as the core's own snapshot plus
appended frames (`app/store/src/snapshot.rs`, `web/src/prodrome/replicalog.ts`).
The JavaScript side holds no replica state, and every reader asks the core.

Two rules follow:

1. **A form a build does not read is a miss, never a migration.** The device
   stores the core's bytes under a form number. A build that does not read that
   form pulls again from the box, as a cold load does. The only bytes that
   cannot be pulled again are this device's own unsent objects, kept as object
   literals (an `Own` frame), which every build reads.
2. **A store addressed by content is a cache, not a copy.** A name holds one
   literal, so the `content` store and the browser's HTTP cache can never hold a
   wrong value for a name. They can disagree only about *presence*, and presence
   is the core's to answer, never a JavaScript set's.

## 1. What is still held twice

The names below are the audit's (2026-11-02); the rows not listed here are gone.

| # | Where | Fact | Also in |
|---|---|---|---|
| D8 | IndexedDB `chain`: `objects:<chain>` | each chain's whole replica, as one JSON row (`holdRow`, `heldRow`) | P1, P2, W1, C6, C7 |
| D9 | IndexedDB `chain`: rows of earlier shapes | old builds' rows | none read them |
| L1 | localStorage `suzatary.fold.<chain>` | the box's last fold of a chain, for the first paint (`web/src/app/cache.ts`) | P5, the core's fold |
| W1 | the worker's `chains` (`questions.serve`) | each chain's objects, its policy, a version, from `remote.hold` | D8, P1, P2 |
| C6, C7 | the core's `Chains` set and `Todos` per chain | each chain read into the core | W1 |
| P1 | `sync.source.state().replica` | the open chain's replica | D8, W1 |
| P2 | `sync.others` | every other served chain | D8, W1 |
| P3 | `remote.sent` | the names the worker holds per chain | a *shadow* of W1 |
| P5 | `store`, `boxFolds`, `http.kept`, `primed` | the fold drawn, the box's folds by heads, a fold primed before load | L1, the core's fold |

| Fact | Places | Owner in the target |
|---|---|---|
| F6 a chain's objects | D8, P1, P2, W1, C6, C7 (P3 shadows W1) | the core |
| F8 the box's fold of a chain | L1, P5, and the core's fold of F6 | the core's fold, a view of F6 |
| F9 the form of each store | D9 | the snapshot's form alone (rule 1) |

### F6: a chain's objects

**Owner:** the core, one replica per chain, of the same generic kind as the
lines', the inbox's and the topics' (`app/store/src/replica/`).

**Deleting P1, P2, W1, D8 and P3**: the page's `source` becomes a view of the
core's answers (the fold is already asked of the worker), and every write goes
through the core (LOCALWRITES stage 7 moves authoring into the worker). Readers
to move: `sync.commit`, `restoreReplica`, `heldNow`, `otherHeld`, `pullServed`,
`resetRow`, `signedOwn`, `showFold`'s identity check and its "fresh" test
(`unsynced`, `said`), `orderOf`, and the todo row's "sending" (which reads
`unsynced`). Each becomes a question: `Chain.unsent()`, `Chain.standing(actor,
key)`, `Chain.since()`. `remote.hold` and its delta go: the core holds the chain,
so nothing hands it over.

**Laws:** a refused object leaves every reading with what rests on it (the
existing rollback law, now over the core); an unsent object survives every
reload and every build update (§2.3).

**The type:** the page holds a `Reading` of a chain, tagged with the heads it
was read at, which the page draws and cannot write; the only `Replica` of a
chain is the worker's. `remote.Holding` (a delta between two copies) has no
type left to describe.

### F8: the box's fold

**Owner:** the core's fold of its chain replica; the box's fold is the same
reading made elsewhere.

**Deleting L1, `primed` and `boxFolds`** is possible once the core's warm load of
the chains draws the list within the first-paint budget. L1 exists because the
core was not warm in time. If the chains' warm load is not under the budget, L1
stays, and the plan says so.

**The type:** a fold on screen is a `Reading` carrying its heads; the page's
"fresh" is a comparison of those heads with the box's, a view, not a stored
flag. If stage 8 deletes L1, no fold without heads exists.

### F9: forms

**Owner:** the snapshot's form number alone (rule 1). Storage holds only
frames of a form, and a frame of another form has no path into the model but
`Own`, which is always readable. Deleting D9 is stage 7: the last upgrade of
the `suzatary` database keeps the unsent literals of every row and deletes every
other store and row. From then on the database's schema never changes again; a
form change is a cold load of the stores whose form moved.

## 2. The target, for the chains

### 2.1 The worker as one model

- **Model.** The core's replicas, one per store (the lines, the inbox, the two
  topic stores, each chain): the single source of truth on the device.
- **Messages.** A closed sum: `Restored(snapshot, frames)`, `Pulled(store,
  answer)`, `Fetched(literals)`, `Wrote(store, literal)` (the tab's own object),
  `Heard(store, seq)` (another tab appended), `Compacted(store, generation)`,
  `Erase(keys)`, `Quiet(store)`, `Budget(bytes)`.
- **Update.** One pure function in the core, `update(model, message) -> (model,
  effects)`. The effects are a closed sum too: `Append(store, frame)`,
  `Compact(store, snapshot, blocks to delete)`, `Fetch(names)`, `Ask(store,
  since)`, `Evict(names)`, `Tell(moved)` (to the page).
- **Runtime.** The worker's JavaScript performs each effect (IndexedDB, HTTP, a
  `BroadcastChannel`, `postMessage`) and turns each result back into a message.
  It holds no state of the replica: its queues and lanes are traffic.
- **Views.** Every reading, rendered block, page reading and plan of what to
  keep is computed from the model. Kept readings are a memo keyed by the
  model's version.

**Laws:** the model is `frames.reduce(update, snapshot)`, so a warm load equals
a cold load whenever the frames are the cold load's deltas; an `update` that
moves nothing answers no `Append`; two models that took the same set of join
messages in any order are equal.

### 2.2 Two tabs

Each tab has its own worker and so its own core (the owner, §4). Joins are
appended by either tab at any time and announced on a `BroadcastChannel` named
for the store, which only wakes; the log is the data. Compactions run under a
Web Lock of the same name. **Law:** after any interleaving of two tabs' pulls,
own writes, erasures, compactions and reloads, with any broadcast lost, each
tab's core holds what a core handed the union of their objects cold holds, less
every erased key (`web/test/warmload.test.ts`).

### 2.3 A build update

A new build reads `snapshot/<store>/<its form>`. If none is there, it reads the
log's `Own` frames, pulls the store cold, and appends the own literals again as
its own deltas. A page of the old build still open keeps writing frames of its
form; the new build skips them except `Own`, so nothing either build wrote that
the box lacks is lost. A compaction deletes snapshots of a lower form than its
own.

### 2.4 The tab's own objects (`localwrites`)

- **Never drop an unsent object.** An own object is an `Own` frame in the log
  and part of the replica, so a compaction keeps it in the snapshot, and a form
  change keeps it as a literal.
- **Own nodes.** `core.append_own(store, literal)` computes the node with the
  store's header function and joins it; the node the tab computes equals the
  box's, since it is the same function.
- **Eviction keeps own objects** until the box's word names them: `plan` keeps
  every unsent name.

The exchange that posts unsent objects asks `core.unsent(store)` for literals.
Acceptance arrives as the box's word in the next pull. A refusal marks the
object refused, and `standing` leaves it out of readings.

## 3. The box: one memo by version (stage 9)

The box keeps its stores in one process, so each fact has one owner already
(the store on disk). What it repeats is *work*: readings that are pure functions
of stores, made again on every request.

| Reading | Made again on | A pure function of | Per request, 2026-12-06 |
|---|---|---|---|
| The context `Reading` (`Reading::of` over the digests) | every session opening, the agent's `context` verb, the secretary's `record`, `GET /api/secretary/record`, each round's `Compactor::take`, `waiting` | the heads of lines, digests, memory, topics, topic-aliases | ~~0.3 ms~~ at 7,000 turns (the disk store keeps `excluded` per heads) |
| The memory read (also `heading`, `GET /api/secretary/memory`) | each of those | the memory's heads | ~~0.75 ms~~ at 200 facts, the cap |
| The topics reading | each session opening | the heads of topics and topic-aliases | ~~1.4 ms~~ over 400 targets |
| The inbox fold (`Fold::of(nodes())`, `GET /api/waiting` among its callers) | each | the inbox's heads | ~~2.8 ms~~ over 300 cards |
| One conversation's transcript, per round | each round | the lines' heads and the conversation | ~~0.03 ms~~ warm |
| The fold's rows (`routes::fold`) | every `GET /fold`, `/todo`, `/api/waiting` | the chains' heads and the instant | ~~17 ms~~ at 1,500 todos; no version, since each request names its own instant |
| The overview's checks (`serve/settings.rs`) | every `GET /api/overview` | partly heads; partly files that have none | the inbox's asks go through the memo; ~~the build~~ reads `now`, so its version would hold the instant and never hit |
| Mail's maps (`load_messages`, `load_state`) | every mail list, search, message, thread and queue | the notmuch database's revision and the two files' bytes | ~~a list of 50 over 3,000 messages: 58 ms, 209 kB read~~; notmuch's two calls are 59 ms of it, so the 50 file reads are under the noise, and the revision check (`notmuch count --lastmod`) alone costs 3.5 ms; no memo (see stage 9) |

The lines' fold and the digest fold are already memoised over their
content-addressed objects (`memoisedfold`; 2.1.106, 2.1.111); the table is what
the plan found per request on 2026-11-02, to check against the code before
stage 9 starts.

**The target is `store::memoised` alone**, its key a `store::Version`: named stores
at their heads and an argument. Two rules:

- **What has no version is not memoised.** The overview's health registers, git
  reflog and plugin schemas stay per request until one becomes a store. The
  memo never guesses a key.
- **Erasure reaches the memo.** A reading that holds opened words keeps one
  entry (the newest version only), and the sweep that deletes a key file drops
  every entry of the readings that opened it in the same lock. *Law:* after an
  erasure, no memo entry holds a word the erased key opened.

**Where the generic pieces belong.** The replica, the persistence form
(`snapshot`, the frame, the delta) and the memo by version name no Suzatary
concept and belong in the Prodrome, free of any Suzatary type: the replica
beside `store::frontier`, the form in `prodrome_core::snapshot`, the memo in
`prodrome_core::memo` beside `Cache`. The IndexedDB adapter of the log stays in
`web/src/prodrome/`, since the Prodrome ships no TypeScript, and names no store.

## 4. The owner's answers (2026-11-02)

1. **An erasure also deletes the ciphertext prints of the erased slots** from the
   `content` store, in the same transaction as the keys, the blocks and the
   snapshot, and the core drops them too. The HTTP cache, which no page can
   reach, is outside the law. A print that seals an erased slot and a live one
   is kept until every slot of its line is erased, and a line whose print is
   gone reads from its husk.
2. **Each upgrade downloads the skeleton again once**, with no converter of old
   rows (rule 1).
3. **One path for all browsers: one core per tab**, converging through the log.
   There is no `SharedWorker` path.

## 5. Stages

Each stage is one PR, a series of commits, each buildable and tested. Each
DELETES a copy or a recompute, names its law, and measures the lines it removes
(`scripts/size.sh`) and the capped `bigstore` warm first draw
(`web/e2e/bigstore.test.ts`'s last scene with `SUZATARY_E2E_BROWSER_CPU=0.67`,
three warm loads after the snapshot is written; the target is under 2.5 s).

- Stage 0 (dead code and the yardstick): landed in 2.1.55.
- Stage 1 (the core answers what the tab counted): landed in 2.1.55.
- Stage 2 (the core reads its own skeleton): landed in 2.1.56.
- Stage 3a (the core holds the lines' replica; snapshot and log): landed in 2.1.59.
- Stage 3b (the erased slots' prints deleted at an erasure; husks): landed in 2.1.63.
- Stage 3c (the `BroadcastChannel` wake and the Web Lock): landed in 2.1.76.
- Stage 4 (the inbox and the topics into the same form): landed in 2.1.64.
- Stage 5 (rendered blocks beside the replica): landed in 2.1.81.

3. **The lines' timing (`coreskeleton`).** The structure is built (3a to 3c): a
   warm load reads no node row and the tab keeps no copy of the skeleton's rows.
   The target is open: the capped warm first draw under 2.5 s, and the stream
   answered under 1 s from asked.

   *Measured at 2.1.83* (`bigstore`, `SUZATARY_E2E_BROWSER_CPU=0.67`, the wasm
   without `wasm-opt`, three warm loads a run):

   | | first draw | the stream answered, from asked |
   |---|---|---|
   | alone | 3.30, 3.46, 4.10 s | 1.59, 1.89, 2.19 s |
   | in a four-shard run | 3.46, 3.56, 4.00 s | 1.80, 1.99, 2.10 s |

   Where the time goes, from the stream asked: the four stores' log reads end by
   0.11 to 0.20 s; the lines' `Lines.load` takes 0.63 to 0.80 s more (the topics
   wait behind it); reading the stream's prints takes 0.55 to 0.66 s; reading
   the stream, 0.03 to 0.09 s. The page then draws 1.0 to 1.4 s after the
   answer. The prints' share, split at 2.1.84 (marks `lines First scoped`,
   `content First read`, `content First held`): the core's scope of the stream,
   0.18 to 0.28 s; the content's one transaction, 0.09 to 0.50 s, whose first
   request waits on the worker, not on IndexedDB: the worker answers the inbox's
   `Proposals`, asked after the stream, while the stream waits on the read,
   holding it 0.21 to 0.29 s. So the core dominates: its scope of the stream and
   the inbox's reading answered in the stream's wait.

   *Measured at 2.1.239* (the same scene, two runs of three warm loads, the wasm
   as the web build ships it): the first draw 2.61, 2.47, 2.31, 2.27, 2.42, 2.42 s
   (five of six under 2.5 s); the stream answered 1.59, 1.52, 1.50, 1.40, 1.51,
   1.59 s from asked. Not met: from the stream asked, the lines are restored by
   0.53 to 0.73 s, the stream's content is read by 0.82 to 1.11 s, the worker has
   read the stream by 0.92 to 1.29 s, and its answer goes 0.3 s later.

   *Measured at 2.1.358* (master at `94b5f85`; the same scene, two
   runs of three warm loads, the wasm as `build-web.sh` ships it, the server a debug fixture build, on a
   4-core cloud container, so the host is not the 2.1.239 one): the first draw 3.61, 3.10, 3.11, 3.30,
   4.19, 3.20 s (median 3.25 s; none under 2.5 s); the stream answered 2.13, 1.89, 1.84, 2.03, 2.70,
   2.02 s from asked. Not met on either figure. From the stream asked: the lines are restored by 0.70 to
   1.13 s (2.1.239: 0.53 to 0.73), the stream's content is held by 1.22 to 1.60 s (0.82 to 1.11), the
   worker has read the stream by 1.30 to 1.70 s (0.92 to 1.29), and its answer goes 0.39 to 0.71 s later
   in five loads and 1.38 s in one (0.3). Every step is later by 0.2 to 0.5 s; no one step grew out of
   proportion, so these figures cannot tell a slower host from slower code. The step holding most of the
   answer is the lines' restore, 0.70 to 1.13 s of the 1.30 to 1.70 s the worker needs. The inbox,
   topics, aliases and asks restores end 0.08 to 0.12 s before it, so taking them out of its turn would
   save at most that much: not under 1 s. The one change left is to the lines' restore itself
   (`log.read` and `log.take` of the lines' 13,000-line log), which is alone near 1 s. Its inside is not
   marked, so the next measure is a mark between the two. The chains' restores (2.2 to 2.6 s) start after
   the stream is drawn and are not in its path. The change is not made here.

   *Measured at 72b0457 plus the two marks, inside the lines' restore* (master at `72b0457`; the same
   scene, two runs of three warm loads, the wasm as `build-web.sh` ships it, the debug fixture build,
   a 4-core cloud container; the first run shared the host with the end of a build, so it is slower
   than the second): the first draw 5.11, 5.09, 5.40 s in the first run and 3.59, 4.00, 2.76 s in the
   second (median 4.5 s; none under 2.5 s); the stream answered 3.52, 3.70, 4.19 and 1.93, 2.70,
   1.82 s from asked. Not met on either figure, and the spread between the runs is larger than any
   step below, so the figures show where the time lies, not whether it is 2.1.358's. The lines'
   restore is cut by the new marks `lines restore read` and `lines restore taken`. In seconds, per
   load, first run then second: the log read (`log.read`, IndexedDB) 0.11, 0.29, 0.20 and 0.49, 0.62,
   0.11; the take (`log.take`) 0.99, 0.73, 0.94 and 0.42, 0.81, 0.51; after the take (the
   `Restored` report and `own.restored`) 0.19, 0.19, 0.19 and 0.12, 0.09, 0.11. The take holds most:
   0.42 to 0.99 s (median 0.77) of a restore of 0.72 to 1.53 s. The read is the next, 0.11 to 0.62 s
   (median 0.25). The cause of the take is not in the page's log code. The scene's log has a
   snapshot kept and no frames after it, so `take` makes one `reader.load` call, whose TypeScript
   side is `framed` over no frames and one call into the wasm, and the call is
   `LineRows::load` in `app/wasm/src/line_rows.rs`, which decodes the snapshot with
   `snapshot::from_snapshot` and replaces the replica. Nothing in `web/src/prodrome` applies frames
   one by one or reads more than the snapshot and the frames after it. The change that remains is
   to `from_snapshot` and the core's `load` of 13,000 lines (`app/store`, `app/wasm`), a change
   outside `web/src/prodrome`, and it is not made here. The next measure is a mark or a timing inside
   that load, in two parts: the snapshot's decode, and the replica's indexes built from it.

   *Measured at a6880fb, inside the core's load* (master at `a6880fb`; the same scene, four runs of
   three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the wasm as `build-web.sh` ships it, the debug
   fixture build, a 4-core cloud container with nothing else running; `performance.mark` calls
   added inside `LineRows::load` for the measure and removed again, so no run-time cost stays): the
   first draw medians 3.3, 2.9, 2.7 and 3.4 s (none under 2.5 s). In
   milliseconds, per load, the first two runs then the last two: the decode of the snapshot
   (`snapshot::from_snapshot`) 311, 385, 383, 222, 307, 215 and 216, 228, 193, 133, 298, 408;
   the replacement (`HeldReplica::load`) 308, 222, 232, 284, 335, 271 and 295, 278, 219, 276, 300,
   386; the JSON of what moved (`moved`) 0 to 2; from the end of the take to the next mark, 1. The
   decode was split in the last two runs: the postcard read (`snapshot::read`) 84, 11, 81, 11, 9, 93
   (median 46), and `Held::of_given`, which builds the rows and husks, 132, 217, 112, 122, 289, 315
   (median 175). So the take, about 0.5 s at the median, is the replacement (median 287) and then
   `of_given` (median 175); the postcard read (median 46) and the JSON of what moved (under 3) are
   not it, and the page's handling of the answer is not it. No fix is made, because both causes are in
   `app/lines`, outside the files this step may change: `LineReplica`'s `of_given` in
   `app/lines/src/secretary/line_form.rs` (`row_of` and `husked`, which reads each husk's print with
   `Husk::read`) and `held_replica.rs`'s `load` (`self.moving(|held| *held = rows)` and `hold_husks`
   over every husk). The next measure is a mark inside each, in that crate: whether `moving`'s
   comparison of the old and new rows or `hold_husks` holds the 0.29 s of the replacement, and
   whether `row_of` or `husked` holds the 0.18 s of `of_given`. Not met on either target.

   *Measured at 90da803 plus marks, inside app/lines* (master at `90da803`, then the fix at `ffd4994`;
   the same scene, three runs of three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the wasm as
   `build-web.sh` ships it, the debug fixture build, a 4-core cloud container with nothing else
   running; `performance.mark` calls added through a wasm-bindgen import for the measure and removed
   again, so no run-time cost stays). In this scene the husks are none (`hold_husks` and the
   husks' `Husk::read` took 0 to 7 ms per load), so they are not it. Per load, in milliseconds, the
   nine loads of the three runs in order, before the fix: `row_of` of the landed row (the part of
   `of_given` that holds it) 312, 318, 387, 323, 393, 204, 231, 236, 399 (median 318), of which
   `node_of` 28, 33, 162, 28, 108, 83, 95, 95, 26 (median 83) and `Parsed::of` 112, 180, 121, 191,
   175, 32, 91, 49, 140 (median 121); in `moving`, the clone of the nodes that came 10 to 77
   (median 11), `Outlines::hold`'s loop 183, 224, 129, 129, 279, 200, 179, 119, 217 (median 183)
   and its `restand` 24, 21, 74, 81, 28, 24, 23, 19, 68 (median 24), the keys 12 to 80 (median 22).
   So the replacement's 0.29 s is `Outlines::hold` (median 210 with `restand`), not the comparison
   of old and new rows: a load into an empty replica compares nothing, but `hold` collected a set
   of every name it touched (two clones and a set insert for each line and each parent) only for
   `restand` to place them again. The fix is `Touched::Everything` in `Outlines::hold`, for a hold
   into an empty skeleton, which places each line as a head unless a line rests on it and each
   unheld parent as lacking, with no set (`app/lines/src/secretary/outlines.rs`, 73 lines added,
   18 deleted; the frontier law covers the first move into an empty skeleton). After it, the same
   nine loads: the loop 39, 44, 131, 115, 92, 159, 98, 100, 97 (median 98), `restand` 72, 67, 22,
   76, 18, 19, 19, 23, 22 (median 22), the two together a median of 119 against 210: 91 ms less
   per load. `row_of` is unchanged, 229, 414, 315, 414, 393, 325, 233, 276, 207 (median 315). The
   first draw medians per run were 3.29, 3.80 and 3.39 s before and 3.50, 3.18 and 3.31 s after
   (the spread of a run is wider than the 0.09 s the fix takes), so **the targets are not met**:
   the first draw is still over 2.5 s, and the stream's answer is not measured again. The next cause
   is `row_of`, a median of 315 ms of the 0.46 s left in `app/lines`: `node_of` (median 76) writes
   each name, parent and key as a hex string, `Parsed::of` (median 114) parses each back into a
   `Hash` and keeps both forms, and the remaining 125 or so is `form::row_of`'s `Held::of` in
   `app/store`, which clones every name into a map. A direct `Parsed` from the form's bytes needs
   a public `Hash` of 32 bytes in the Prodrome (`Hash::of_digest` is `doc(hidden)`), and
   `Held::of` is outside the files this step may change.

   *Measured at b758678, row_of* (master at `ba70c4f` for the figures before; the same scene, three
   runs of three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the wasm as `build-web.sh` ships
   it, a 4-core cloud container; one `performance.mark` pair through a wasm-bindgen import around
   `row_of` of the landed row, in both builds and removed again). The change: `Held` keeps its
   nodes in a vector sorted by name, so `Held::of` and a join clone no name, and `line_form::parsed`
   builds each node from the form's bytes, taking each distinct name and key through `Interned`
   (a clone after the first parse) in place of `node_of`'s hex text and `Parsed::of`'s parse of
   it. Per load, in milliseconds, the nine loads in order: `row_of` before 296, 297, 123, 100, 176,
   127, 285, 287, 209 (median 209, range 100 to 297), after 226, 134, 216, 304, 214, 280, 214, 215,
   198 (median 215, range 134 to 304): **no change the scene can resolve**. A native release run of
   `from_snapshot` over 20,000 generated lines (seven loads, the minimum) fell from 56.9 to 46.4 ms:
   `Held::of` about 8 ms, the repeated names and keys about 2 ms. First draw medians per run were
   2.70, 2.29 and 3.22 s before and 2.36, 2.61 and 2.19 s after (the spread of a run, 1.98 to 3.88 s
   before and 2.08 to 2.80 s after, is wider than the change), so **the first draw target (under
   2.5 s) is not met in every run** (two of three after, one of three before), and the stream's
   answer from asked, a median of 1.58 s before (1.13 to 2.89) and 1.42 s after (1.21 to 1.81), is
   not under 1 s. The next cause: building a `Hash` is about half of what is left of `row_of`.
   Natively `Hash::new` over hex text, `hex_words` included, takes 23 of the 46 ms for 20,000 lines
   (about 1.1 µs a name), where `Hash::of_digest` over the same 32 bytes takes 3 ms at its
   warm best (0.15 µs); `of_digest` is `doc(hidden)`, so the core cannot call it. The Prodrome needs a
   public `Hash::of_digest(digest: [u8; 32]) -> Hash` (or `Hash::from_bytes`): with one name built per
   distinct name it would save about 0.4 µs of each, 8 ms of the 46 natively, about a sixth of
   `row_of`. And `row_of` is not the stream's whole wait: the 1.4 s from asked to answered holds
   what this step did not mark (the page's handling and the worker's order of answering), so the
   next measure is a mark pair around each of them. Not met on either target.

   *Measured at 65f633f, the stream's answer* (master at `65f633f`, after core #119 and #120; the same scene,
   three pairs of three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the pairs alternating a build without
   the change and a build with it, the wasm as `build-web.sh` ships it, a 4-core cloud container, slower than
   #120's: its first draw medians were 2.2 to 2.6 s; `performance.mark` calls in the worker and on the page
   for the measure, removed again). First draw medians per run were 3.11, 3.62 and 3.40 s before (all nine
   loads 2.92 to 5.51) and 2.98, 3.40 and 3.40 s after (2.70 to 3.71). The stream answered, from asked, a
   median of 2.23 s before (per run 2.21, 2.23, 2.39; 1.71 to 3.40) and 1.82 s after (1.70, 2.21, 1.82; 1.43 to
   2.29). **Neither target is met.** The page's handling is not a cause: the worker's post reaches the page
   in 0 to 3 ms and the page's first painter step comes a median 66 ms later (7 to 100). The worker's order
   of answering is: two things stood before the stream's answer that it did not need first, and a third
   waited for the core. Per load, in milliseconds, median and range of the nine loads, before then after:
   - A question asked after the stream, `Fold`, ran its synchronous part (the decode of the page's early
     body) in the same slice as the stream's start, so the lines' restore began after it: from the stream's
     start to the restore's start 96 (0 to 106), after 0.3 (0 to 3). `questions.listen` now ends a task after
     each question it starts, so the reads that question began are issued before the next question's work.
   - The read of the lines' log from IndexedDB (`log.read`) began when the core had loaded, though it needs
     no core: 201 (97 to 405), after 0.1 (0.1 to 0.9). `replicalog.prepare` begins it when the worker starts,
     during the core's load, and the lines' engine takes that read (`linesync.ahead`).
   - The stream's HTML blocks were read in a read-write transaction that also stamped each row used, and the
     answer waited for the stamps: from the stream's drawn to the blocks held 228 (93 to 802), after 87 (7 to
     202). The stamps are written after the read (`rendered.ts`, `touch`).
   From the stream's start to the answer posted the worker took 1927 (1712 to 3396) and now takes 1613 (1295
   to 1997). What is left, after: the lines' `take` 637 (501 to 967), unchanged (the decode of the snapshot in
   `app/lines` and `app/store`, and the core's `load`); the time from the take's end to the restore's end 385
   (296 to 399), up from 181 (108 to 413): the worker has one thread, so work that no longer waits for the
   read or the core falls in this span, and its inside is not marked; the scope of the stream 164, its content's
   read 278, its read 84. The stream also waits for the core's load: the page asks while the worker is still loading it, a median 203 ms
   (0 to 403) of the answer, 289 before. The next cause is the lines' `take` (0.64 s), which is a change to
   the snapshot's decode and the core's `load` (`app/store`, `app/wasm`), outside this step, and the core's
   load (0.5 s from the worker's start). The next measure is a mark inside the tail after the take.

   *Measured at 511a1bc, the lines' take* (master after core #125; the same scene, three pairs of three warm
   loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, a build without the change and a build with it alternating, a
   4-core cloud container; `performance.mark` calls inside the take and the tail, and a sum of timers inside
   the node decode, in separate builds, removed again). Medians in milliseconds with the range of the loads,
   from 21 loads at master unless said. **The take is 808 (599 to 1100) and splits so.** The postcard read of
   the snapshot is 20 (9 to 103). The nodes' decode, `row_of`'s map over the 13,000 nodes, is 422 (205 to 627):
   in it the name's `Hash` 21 (17 to 168) and the parents' 36 (20 to 110), the key names 88 (17 to 170),
   `Parsed::named` 112 (33 to 261), of which the date's parse 23 and the conversation's name 5, the step 6; the
   timers add about 4 each and the sums vary more than the parts, so these order the parts and do not add up.
   The rest of the landed row (`Held::of`, the keys, the words) is 80 (20 to 179). Then, in the core's load:
   the copy of every node for the outlines (`came`) 15 (12 to 77), `Outlines::hold` 142 (119 to 262), the
   rekey of the lines 57 (10 to 83). **The tail from the take's end to the restore's end is 397 (118 to 599)
   and splits so:** the read of the aside records 98 (24 to 176), the `Restored` report 76 (10 to 100), and the
   own lines' settle, in which the read of the rows is 96 (1 to 217), the told keys 23, the taken lines' prints
   11 and `core.releasable` 10. From the restore's end to the stream's first scope is 109 (88 to 405).
   **The change:** `Outlines::hold` copied each line's parent names into a second map, `parents`, beside the
   line's node, which holds them. The map now holds structure nodes only (`outlines.rs`, 5 lines added, 5
   deleted). `hold`: 182 (113 to 288, 30 loads) before, 116 (106 to 216, 9 loads) after; with the children's
   sets also made vectors, 112 (96 to 207), which is no gain the loads resolve, so that is not kept. The core's
   load, 260 before and 191 after. The whole take cannot show it: 805 (497 to 1100) before and 796 (696 to
   1090) after. **Whole scene, two sets of nine loads in three runs each, before then after** (unmarked builds; the
   first set's build also began the aside read early, the second's also made the children's sets vectors): the first draw medians were 3.30, 3.40
   and 3.41 s before (2.90 to 4.68) and 3.11, 3.78 and 3.59 s after (2.99 to 3.91); and 3.10, 3.21 and 2.71 s
   before (2.58 to 4.69) and 3.31, 2.79 and 4.59 s after (2.65 to 4.60). The stream answered, from asked, a
   median of 2.11 s before (1.63 to 3.39) and 2.12 s after (1.71 to 2.49); and 1.99 s before (1.51 to 3.09) and
   1.80 s after (1.65 to 3.49). The take: 705 (518 to 816) before and 712 (512 to 817) after; 614 (542 to
   799) before and 603 (403 to 795) after. **Neither target is met, and the change is under what the scene
   resolves:** the spread of one run, 1 s on the first draw, is far wider than the 66 ms the change takes.
   **A change that was tried and is not kept:** the read of the aside records begun before the take, so that
   it waits beside it. The tail was 407 (178 to 609) with it against 396 (184 to 485) without: no gain. With
   the browser held to 0.67 cores, the device's reads and the worker's wasm share the one cap, so a wait on a
   read is the cost of the read and not idle time to hide. The same holds for the own lines' reads.
   **The next causes, with their figures.** (1) The node decode, 422 of the 808: each node is held as
   text three times over (the row's node, the outlines' `given` and the outlines' `nodes`, which `came` copies
   from the row), and each name is a `Hash` made from hex text. A `Hash` from its 32 bytes needs a public
   constructor in the Prodrome (`Hash::of_digest` is `doc(hidden)`); the timers of the name's and the parents'
   `Hash` are 57 of the 422. That is a change to the Prodrome and is not made here. (2) The outlines hold
   each node more than once: `Parsed` shared by `Rc` makes `came` (15) and the copies in `hold` (116) go, a
   change to `outlines.rs`, `held_replica.rs` and `line_form.rs`. (3) The tail, 397: the
   own lines' settle and the report are CPU work on a capped device, so only a shorter settle (it reads the
   rows, then the told keys, then writes) helps. The stream's first answer is still a median of 2.0 s from
   asked, and the first draw 3.1 to 3.4 s.

   *Measured at 5974ea0, one node held once* (master at 1ea5b4c against this branch; the same scene, three pairs
   of three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the two builds alternating, a 4-core cloud container
   that runs faster than the one of the figures above, so compare the pairs and not the earlier medians;
   `performance.mark` calls inside the tail, in separate builds, removed again). Medians in milliseconds with
   the range of the nine loads. **The change** is three commits. (1) `Parsed` is shared by `Rc`, and
   `Outlines` keeps one map of nodes by name where it kept each node in `given`, `nodes` and `parents`;
   `came` copies a pointer. In a native release build (13,000 nodes, 21 runs) `came` and `hold` together took 33.8
   (29.8 to 46.2) before and 24.3 (23.2 to 31.7) after. (2) `own_taken` scanned every held line for keys an
   erasure or a reseal retires before it looked at its first own line, and the settle called it twice with no own
   line held: in the marked build `releasable` took 63 (5 to 76) and the kept prints 10 (9 to 78), and 1 (0 to 1)
   each after. (3) The settle read the told set after the row and the kept prints, a third device read in
   sequence at 82 (4 to 91); it is read beside the row now. **Whole scene, before then after:** the take 535
   (396 to 724) and 431 (383 to 596); the tail from the take's end to the restore's end 299 (280 to 395) and 204
   (116 to 221); the restore's end from its start 919 (695 to 1022) and 618 (512 to 809); the first draw 2693
   (2411 to 3111) and 2474 (2111 to 2895), per run of three 2913, 2481 and 2692 before and 2782, 2474 and 2172
   after; the stream answered from asked 1623 (1219 to 1803) before and 1610 (1106 to 1699) after, per run 1719,
   1617 and 1492 before and 1688, 1610 and 1319 after. Two earlier sets of three pairs agree on the tail and
   not on the rest: with only (1), the take 521 (389 to 726) and 494 (339 to 1393) and the tail 301 and 355; with
   (1) to (3) before the merge, the take 536 and 602, the tail 284 (194 to 410) and 194 (99 to 492), the first
   draw 2687 and 2689. **Neither target is met in all three runs:** the stream answers in 1.6 s, not under
   1 s, and the first draw is under 2.5 s in two of three runs after the change and in one before. The
   spread of one set, about 1 s, is wider than the gain in the take, so the take's change rests on the native
   figure; the tail's rests on the marks. **The next causes, with their figures.** (1) The take, 431: the node
   decode is 422 of the 808 at 511a1bc, and the name's `Hash` from hex is 57 of it; it needs the Prodrome's
   `Hash` from 32 bytes. (2) The restore still waits on two device reads one after the other, each about
   90 ms under the cap: the aside read 92 (71 to 106) and the own lines' row 84 (11 to 101); they are
   independent of each other, and a read of the row begun with the aside read is the next step. (3) From the
   restore's end to the stream's first scope about 100, and from there to the content's first read about
   200: the stream's own work after the lines' load, outside this step. The stream still waits for them
   after the restore, which is why its answer did not move with the tail.

   *Measured at 1c57408, the stream's wait* (master at 50e594e against this branch; the same scene, three pairs of
   three warm loads at `SUZATARY_E2E_BROWSER_CPU=0.67`, the two builds alternating, a 4-core cloud container
   slower than the one above, so compare the pairs and not the earlier medians; `performance.mark` calls in
   separate builds, removed again). Medians in milliseconds with the range of the nine loads. **What the stream
   needs.** Its first scope is chosen from the lines' outlines and the topics' reading, so it needs the lines
   whole, the own lines put back among them (a stream that answered before `take_own` would lack a line the
   device wrote and the box has not served), and the two topic stores. It reads nothing of the inbox or the asks,
   which it waited for, and the inbox is the last store to restore, about 90 after the lines. **The change** is
   one commit: the stream waits for the restore of the lines, the topics and the topic aliases (a readiness
   scope, `Stream`, beside `Inbox` and `All`). **Whole scene, before then after:** the stream answered from
   asked 2103 (1606 to 3005) before and 1603 (1423 to 1906) after, per run of three 2402, 2103 and 1999 before and
   1603, 1527 and 1698 after; the first draw 3667 (2683 to 4356) and 2870 (2566 to 3004), per run 3996, 3667 and
   3106 before and 2895, 2805 and 2870 after. Both are lower in every pair. The scene's spread is wide (the
   before runs differ by 400 ms), so the size of the gain is not resolved, its sign is. **Changes tried and not
   kept.** (1) The aside read begun with the log's read: it broke the law over two tabs' acts in
   `web/test/chains.test.ts` (seed 14), since the log's read can move a part aside. (2) The lines' own row read
   begun before the log's read and taken after the restore is reported, so that its device read hides in the
   take. Held under the device's lock it kept the lock across the restore; read under a short hold and taken with
   no lock, with the usual settle after it, it measured the answer at 1823 (1240 to 3409) against 1803 (1513 to
   2019) and the first draw at 2896 (2520 to 5206) against 2978 (2765 to 3281): no gain. **Neither target is
   met:** the stream answers in 1.6 s, not under 1 s, and the first draw is 2.9 s here, over 2.5 s in every run.
   **Where the answer's time goes** (marks, median of three loads, from the stream's first mark in the worker):
   the lines' log taken 427, the restore of the topics and the inbox 600, the topics' reading 14, `chosen` 94,
   the first read of the content from the device about 200, the stream's read 90, the read of the blocks the
   stream drew 110 (5 in one load), and the answer is posted at once after it. The page's question also waits
   about 310 before that first mark, while the worker loads the core. **The next causes, with their figures.**
   (1) The core's load before the stream is answerable, about 310 (`app/wasm`, the worker's start). (2) Two
   device reads in the stream's own path that wait on names known only after the step before: the content, 200,
   and the blocks, 110; the blocks' keys are known once `stream` has read, so only a copy of the last stream's
   keys, begun with the content's read, can overlap them. (3) The lines' take, 430, and the stream's two wasm
   reads, `chosen` 94 and `stream` 90, which are CPU on a capped device.

   *Measured at dd8cfdf, the stream's reads* (master at `dd8cfdf`; the same scene at
   `SUZATARY_E2E_BROWSER_CPU=0.67`, builds alternating, a 4-core cloud container, so compare the pairs and not the
   earlier medians; `performance.mark` calls in separate builds, removed again). Medians in milliseconds with the
   range of the loads. **Where the time goes** (marks, from the stream's first mark in the worker, one load; the
   others agree within 100): the restore ends at 695, `chosen` 96 later, the content's read about 300 under the
   cap, `stream` 100, and the blocks' read 90 (90 blocks; no join, since every drawn block is held). The question
   arrives about 310 before the first mark, and the core's load is that wait: the worker's script starts at 110
   from the worker's creation, the glue is in at 210, and the module of 7 MB is compiled and instantiated at 700.
   The stream needs the whole module, since one module holds the lines, the topics and the blocks. **Tried and not
   kept.** (1) The blocks' read begun with the content's read. The keys are the `memo` names of the words, known
   only after `stream` has read, and the device keeps no copy of the last stream's keys (a copy is a stored
   format). The nearest read that needs no keys is the 90 rows last used, by the `used` index: it took 1100 and
   ended after the blocks were needed, and the answer was 1903 (1323 to 2417) against 1707 (1213 to 2592), two
   pairs of three loads, the first draw 2997 (2360 to 3695) against 2703 (2189 to 3774). (2) The module compiled
   in parallel with the glue (`WebAssembly.compileStreaming`, the glue given the module): the compile still ends
   about 500 after the script starts, and over three pairs of three loads the answer was 1690 (1417 to 2892)
   against 1503 (1301 to 2409), the first draw 2879 (2170 to 4194) against 2563 (2275 to 3894). Neither gains; the
   spread of one set, about 1 s, is wider than any gain that a 90 or 100 ms step could show. **Neither target is
   met.** **The next causes, with their figures.** (1) The core's compile, about 500 from the script's start, of which
   the question waits 310: a smaller module for the stream's first answer, which `measuremodulesize`
   says to measure before it is cut. (2) The lines' restore after its take: the take ends at 502 and the restore
   at 695, 190 of the aside's read and the own lines' row, each about 90 under the cap and the second begun when
   the first has ended; both need only the log's read, and the aside's read begun with the log's read broke
   `chains.test.ts` (seed 14), so a read of the row alone begun with the aside's is the step to try.

   *Measured at 34ddff0, the core module* (master after core #156; no code kept. The module is
   `suzatary-wasm` built with the `wasm-release` profile with symbols kept, then `wasm-bindgen` 0.2.127 and the
   flake's `wasm-opt -Os`: 6,987,523 bytes, against 6,975,830 for `.#suzatary-wasm`. Sizes by `twiggy` on a
   named copy. A smaller module is the same build with the exports of other classes removed before `wasm-opt`,
   which drops what they alone reach. Loads: Chrome for Testing 158, one new browser per load, the module and
   the glue served by Brotli from loopback, `WebAssembly.compileStreaming` in a worker, then the glue's `init`
   with the compiled module, a cgroup of 0.67 cores as `SUZATARY_E2E_BROWSER_CPU=0.67` sets it, a 4-core cloud
   container whose background build was paused, the builds alternating in each round.) **What the module is.**
   Of the 6.99 MB, `twiggy` puts 6.25 MB in function bodies and 0.75 MB in data. The largest crates by bodies
   are `core` 1.38 MB and `alloc` 0.74 MB (the generics that the other crates instantiate), the `wasm-bindgen`
   shims 1.04 MB, then `suzatary_lines` 0.28, `prodrome_term` 0.26, `suzatary_wasm` 0.24, `prodrome_data` 0.21,
   `prodrome_dag` 0.19, `regex_automata` 0.17, `suzatary_store` 0.17, `suzatary_inbox` 0.14 and `prodrome_fpl`
   0.13. **What the stream's first answer needs.** The worker builds every class at its start (`storeset.ts`,
   `questions.ts`), but the first answer reads `Lines` (the restore, `chosen`, `stream`), `Memberships`,
   `TopicAliases`, `TopicReading`, `Blocks`, `Fetches` and `Asks`. The table gives the module that holds only
   what the exports of those classes reach, and a floor that keeps only the calls the restore and the stream
   make (14 `Lines` methods, 7 each of `Memberships` and `TopicAliases`, 2 of `TopicReading`); the floor
   cannot serve the page, so it is a lower bound.

   | Module | Exports | Bytes | Brotli | Compile and instantiate, 0.67 cores, ms |
   |---|---|---|---|---|
   | the present module | 378 | 6,987,523 | 1,681,525 | 200 ± 8 (median 198, 119 to 287; 60 loads) |
   | the seven classes whole | 193 | 4,903,704 | 1,238,342 | 140 ± 10 (median 118, 100 to 193; 60) |
   | the same without 8 `Lines` methods of other readings (`window`, `search`, `talks`, `listing`, `list`, `conversation`, `seal`, `whole_of`) | 180 | 4,352,475 | 1,114,839 | 140 ± 16 (median 127, 94 to 185; 20) |
   | the floor | 48 | 3,564,351 | 956,705 | 106 ± 8 (median 99, 31 to 188; 60) |
   | the other classes and functions, left over | 188 | 4,949,045 | 1,262,375 | 147 ± 15 (median 148, 107 to 187; 20) |

   The figures are means with the 95% half-width of the mean; the instantiate step is 1 to 2 of each. The loads
   of a small build fall in two groups (the seven classes: 34 at 100 to 139, 26 at 160 to 199; the floor: 52
   under 120, 8 over 160), probably because the cap's period is 100 ms and a compile of about 70 ms of CPU
   either fits in one or waits for the next; this was not checked. The present module's loads are mostly one
   group, 180 to 219. The spread of one build (sd 30 to 38) is under the differences, which the 60 loads
   resolve: **the seven classes save 60 ± 13 ms and the floor 94 ± 11 ms** of the 200. With the four cores
   open the same loads are 73 ± 6, 51 ± 4 and 39 ± 3 (10 loads each), so the cap makes the compile 2.7 times
   as long. **The largest parts the seven classes do not reach** (the crates' bodies in the present module
   against those in the floor): `core` and `alloc` 1.24 MB between them (generics; the floor still holds
   0.88), the shims 0.76, `suzatary_wasm` 0.18, `prodrome_term` 0.15, `prodrome_dag` 0.13, `prodrome_fpl` 0.13
   (the evaluator; 1 KB in the floor), `suzatary_store` 0.10, `prodrome_data` 0.09, `suzatary_topics` 0.08,
   `prodrome_store` 0.06 and `suzatary_signatures` 0.05, the last two none in the floor. By export, what leaves
   the present module with a class: `Todos` 0.49 MB, the free functions 0.24, `Session`, `Readings`, `Telling`
   and the other readers 0.20, `Proposals` 0.19, `Chains` and `Chain` 0.18, `Asks` 0.14. What the first answer
   does reach and does not need as such: the regex crates, 0.40 MB, which stay in the floor, and the 8 `Lines`
   methods, 0.55 MB. **Most of the size is shared:** the floor is 51% of the module, and the seven classes
   are 70%.
   **What the figures leave out.** In the scene the module arrives at about 700 from the script, 490 after the
   glue; this harness, which has no service worker, no box and no page in the cap, takes 200 for the compile
   and the instantiate, and the gap is not explained here. If the scene's whole 490 grew with the module like
   this harness's 200, the seven classes would save 147 and the floor 230; the question's wait of 310 is the
   most any cut can take.
   **(a) A module that holds only what the stream's first answer needs saves 60 ± 13 ms (the seven classes) to
   94 ± 11 (the floor, which no page can use) in the harness; 147 to 230 is the most the scene could take, if
   it all scaled, and 310 the most any cut could.** **(b) With the lines' restore, about 190, the answer cannot
   reach 1 s.** The answer is 1.5 to 1.7 s from asked (1.6 at `1c57408` and at `5974ea0`). 60 + 190 leaves
   1.35 s, 94 + 190 leaves 1.32 s, 230 + 190 leaves 1.18 s, and a module that costs nothing, 310 + 190,
   leaves 1.1 s from 1.6 s (1.0 s from the best 1.5, which is not under). After the measured saving 350 ms
   more is needed, and what is left is outside the module: the take 430, the content's read 200, `chosen` 94,
   `stream` 90 and the blocks' read 110, device reads and CPU on a capped device. **The cut that this implies,
   not made:** a second wasm module (a new crate beside `app/wasm`, a second `wasmModule` in `flake.nix`, a
   unit in `context.toml`, `build-web.sh`) that holds `Lines`, `Memberships`, `TopicAliases`, `TopicReading`,
   `Blocks`, `Fetches` and `Asks`. A class cannot be split between modules, since its state is in one module's
   memory, so the 8 methods cannot leave `Lines` and only the 60 ms is available. `Fetches` serves the inbox
   too and would be in both. Ten files of `app/wasm/src` name the seven classes (`asks`, `bars`, `fetches`,
   `lib`, `line_rows`, `memo`, `object_rows`, `seal`, `secretary`, `topics`; `secretary.rs`, 800 lines, also
   holds `Proposals` and is split); 20 files of `web/src` name them by a word search, six name `loadCore`, which
   would load two modules, and 36 files of `web/test` and `web/e2e` load the glue: about 70 files. The two
   modules ship 2.50 MB in all, 0.82 MB (49%) more than the 1.68 MB, since the shared code is in both; the
   second module's compile, 147 ± 15 ms at the cap, is CPU in the same cap as the restore, so the compile work
   grows from 200 to about 290. **Neither target is met, and the cut is not worth its cost:** about 70 files
   and 0.82 MB shipped for 60 ms of an answer that stays near 1.3 s. The next causes are the take and the
   stream's two reads of the device, above; none of them is in the module.

   *Measured at 843cc94, the lines' take* (master at `843cc94` against this branch; the same scene at
   `SUZATARY_E2E_BROWSER_CPU=0.67`, six runs of three warm loads for each build, the two builds alternating
   with the order of each pair swapped from the fourth run on, the wasm as `build-web.sh` ships it, a 4-core
   cloud container with nothing else running; `performance.mark` calls and a clock in separate builds, removed
   again). Milliseconds, from the mark `lines restore read`. **Where the take goes** (master with the marks,
   three loads, then six with sums of a clock over the steps): the snapshot's postcard read 15, 81, 7; the
   decode of the nodes (`of_given`) 393, 510, 308; the replacement (`HeldReplica::load`) 191, 120, 181. In the
   decode, medians over six loads: the names and the parents' names (`Hash` from hex, through `Interned`) 68
   (25 to 199), the keys' names 56 (13 to 169), `Parsed::named` 91 (20 to 156), the header's text 7 and the
   node's text form 6. In the replacement: `Outlines::hold` 105 (86 to 238), of which `restand` 23, the rekey
   65 (11 to 72), the copy of the nodes `came` 1, the swap of the rows 0. A sum is wall time under the cap,
   and the cap's pauses of 33 ms land in whatever step is running: in four of six loads one step holds an extra
   80 to 150 ms and it is not always the same step, so the order of the steps is a reading and no one figure is
   exact. No one step holds more than a third of the take, and the largest, the names, is the
   `Hash::new` of 13,000 hex texts, which needs the Prodrome's `Hash` from 32 bytes (`Hash::of_digest` is
   `doc(hidden)`; the core does not call it).
   **The change** is two commits. (1) `Parsed` kept each node twice, as parts and as the text the box serves
   (name and parents as hex, keys as text, the header); a snapshot read made both for every node, and nothing
   on the warm path reads the text. `Parsed` keeps the parts and the print's length and spells the text the
   first time `given()` is called; the snapshot prints from the parts, so it spells none. The stored form is
   the same bytes, so no snapshot is read again and none is made again; the test in `snapshot.rs` pins that the
   spelled text is the text the node was parsed from. (2) `Outlines::hold` made an owned conversation id and
   parent name for every line to look them up with, and dropped them when the lookup hit; it looks first now.
   A native release run over 13,000 generated lines (nine runs, the minimum) makes 170,233 allocations in
   `from_snapshot`, where it made 248,234, and 84,901 in `HeldReplica::load`, where it made 110,638; `from_snapshot`
   took 43 to 63 ms (median of nine 53) and takes 41 to 50 in two runs of three, a gain the native clock does not
   resolve either. **Whole scene, 18 loads of each
   build, before then after:** the take median 601 (318 to 982, mean 579, sd 165) and 466 (304 to 704, mean
   457, sd 106), a fall of 122 ± 46 ms of the mean (one standard error of the difference), lower in six of six
   runs (the medians of a run: 600, 603, 637, 615, 523, 425 and 534, 420, 501, 413, 488, 344); the stream
   answered, from asked, 1570 (1013 to 2494) and 1317 (1011 to 1725), lower in five of six runs; the first draw
   2956 (1915 to 4550) and 2406 (1986 to 3102), lower in five of six runs, and under 2.5 s in 5 of 18 loads
   before and 10 of 18 after. The take's fall is what the change makes; the answer's and the draw's fall are
   larger than the take's (the answer 198 ± 97, the draw 469 ± 177) and are not credited to it, since a 120 ms
   cut of one step does not make a 470 ms cut of the draw, and the spread of one run, 0.5 to 1 s, is wider
   than the take. **Neither target is met:** the stream answers in 1.3 s, not under 1 s, and the first draw
   median is 2.4 s, under 2.5 s but over it in 8 of 18 loads. **The next causes, with their figures.** (1) The
   names: the `Hash` of each node and parent, about 70 of the 466, needs a public `Hash` from 32 bytes in the
   Prodrome, a change outside this repository. (2) The replacement, 120 to 191 before the change: the rekey (median 65; the clone and union of
   the landed row's keys, and `rekey`) is not split further here, and `hold` makes a `BTreeSet` of children for each
   parent, a 640-byte node for one child in a chain of lines (about 8 MB for 13,000, by the node's size), which a one-child case in place of the set would drop. (3) `Parsed::named`'s checks of the conversation id and the instant, 91.

   *Measured at b340689, the replacement* (master at `b340689` against this branch's cut; the same scene at
   `SUZATARY_E2E_BROWSER_CPU=0.67`, six runs of three warm loads of each build, the builds alternating with the
   order of each pair swapped from the fourth run on, the wasm as `build-web.sh` ships it, a 4-core cloud
   container with nothing else running; the marks are `performance.mark` calls in a separate build of master,
   removed again). **Where the replacement goes** (six loads, milliseconds, median and range): `Outlines::hold`
   110 (99 to 198); the keys made for the rekey 1 (1 to 51); `rekey` 4 (3 to 9); `naming`, which the take's
   `touched.extend` runs after the rekey, 34 (9 to 61; three loads at 57 to 61 and three at 9 to 15); the
   copy of the nodes `came` 1; the swap of the rows and the husks 1. The decode before it, `from_snapshot`, is
   325 (225 to 490). The paragraph above counted the rekey at 65; the rekey is 4, and the rest of that
   figure is `naming`. **The cut** was two commits, not kept: (1) `naming` copied the conversation id of
   every line that names a key (13,000 copies) and a set dropped all but one for each conversation (300); it
   collected the ids by reference and copied each once. (2) `Outlines::hold` made a `BTreeSet<Hash>` for each
   parent, a 640-byte node for the one child most parents have, and copied the child's name into it; a
   `Children` index held one child as the shared `Parsed` and many as a set of shared `Parsed` found by name
   (an `Rc` copy, no name copied), and the three readers of it read lines from it, not names looked up in
   `held`. A native release run over 13,000 generated lines in 300 conversations with 6,000 keys (nine runs
   of `HeldReplica::load` with a counting allocator, not committed): 112,664 allocations and 21.7 MB before,
   61,596 and 10.2 MB after; 56 to 98 ms (median 82) before and 49 to 70 (median 52) after, and with the
   step clocks in, 60 to 83 (median 65) before, so the native gain is 13 to 30 ms. The laws over `hold`
   (`frontier` and `line_replica` at 20,000 cases, `sequence` at 20,000) passed on it. **Whole scene, 18 loads
   of each build, before then after:** the take mean 582 (median 534, 410 to 813, sd 121) and 545 (median 519,
   411 to 794, sd 104), a fall of 38 ± 38 ms (one standard error of the difference), lower in four of six
   runs by the median; the stream answered, from asked, 1688 (1497 to 2013) and 1784 (1311 to 3196), higher
   after by 96 ± 100; the first draw 2874 (2501 to 3206) and 2980 (2495 to 4554), higher after by 106 ± 119.
   **The gain is under the spread and the cut is not kept:** one standard error of the take's fall is the
   fall, and the answer and the draw did not move. The scene's first draw here is 2.9 s, not the 2.4 s of the
   paragraph above, on a container that was not the same one; the two builds ran in this one, so the
   difference between them stands and the level does not compare. **The next causes, with their figures.**
   (1) `Outlines::hold`, 110, is the largest step left in the replacement, and the 61,596 allocations that
   remain, 4.7 for a line, are copies of a name into the collections that key by it (`held`, a conversation's
   lines and heads, the parent's entry of `children`): a `Hash` owns its 64-byte text, so each copy is an
   allocation. They go only where a name is shared and not copied, which is a change to the Prodrome's `Hash`
   (the same change as the names' `Hash` from 32 bytes), or an index of `Outlines` by position in place of
   by name, which is a rewrite of its readers and is not made here. (2) `naming`, 34 median with a spread of
   9 to 61, is a scan of every line for a key: a lookup per line, which a key's index to its lines would end.
   (3) The decode before the replacement, 325, is the larger and is the names' `Hash` and `Parsed::named`
   of the paragraph above.

   *Measured at the Prodrome's `Hash` of 32 bytes* (master at `a7e8f40` against master at `c1dbc2b`, the first of
   this plan's two pull requests; the Prodrome at `955b744` and at `62d9f5e`). **In the browser:** the `bigstore`
   scene at `SUZATARY_E2E_BROWSER_CPU=0.67`, the web as `build-web.sh` ships it from each tree and the debug fixture
   server of each, three warm loads a run; six runs of each build, the builds alternating, the old build first in
   the first three pairs and second in the last three, on a 4-core cloud container with nothing else running. The
   take is the span between the marks `lines restore read` and `lines restore taken`; the answer, from the stream
   asked to the stream answered. Eighteen loads of each build, milliseconds, before then after, mean with the
   standard deviation and median: **the take** 612 (133), median 594, and 442 (104), median 488, a fall of 170 ± 40
   (one standard error of the difference), lower in six of six runs by the median; **the stream's answer** 1,678
   (151), median 1,695, and 1,521 (343), median 1,452, a fall of 158 ± 88, lower in five of six runs; **the first
   draw** 3,067 (303), median 3,076, and 2,908 (388), median 2,844, a fall of 159 ± 116, lower in six of six runs
   and under 2.5 s in 0 of 18 loads before and 3 of 18 after; the lines' restore end (`lines restored`) 883 and 746.
   The take's fall is what the change makes, well over its spread; the answer's and the draw's falls are of the
   take's size (the fall of the take is 170) and each is 1.4 to 1.8 times its standard error, so they are
   consistent with it, and not proved apart from it. **Neither target is met:** the stream answers in a median 1.45 s, not
   under 1 s, and the first draw is a median 2.84 s, over 2.5 s in 15 of 18 loads. (The scene's later test, the
   rehearsal's, failed in two of the six runs of the old build with `the rehearsal compiled nothing: the page was
   handed a views module an earlier page compiled and ran`; it runs after the loads above and does not touch them.)
   **In Rust, natively:** a test that is not committed: 13,000 generated lines in 300 conversations and 6,000 keys, a snapshot of 2.28 MB, then
   `snapshot::from_snapshot` (the decode) and `HeldReplica::load` (the load, `Outlines::hold` and `naming`
   in it), with a counting allocator. Six runs of each build, each the median of nine loads, three pairs with
   the old build first and three with it second, on a 4-core container. **Before then after, milliseconds, mean
   of the six medians with the standard deviation:** the decode 46.9 (5.6) and 24.6 (1.1); the load 43.3 (5.6) and
   31.1 (4.4); the two together 90.2 and 55.7, a fall of 34.5 ± 3.7 (one standard error of the difference), lower
   in every one of the six pairs. **Allocations:** the decode 175,079 and 123,055; the load 86,552 and 21,849.
   The fall is what the change makes: a `Hash` of 32 bytes is copied where it was cloned (the copies counted
   in the paragraph above), and the replica's forms make it from its 32 bytes, with no hex. The browser's take
   falls by 170 ms where the native one falls by 35 ms; the two runs differ in the host, the allocator and the
   core cap, and this plan does not say which of them makes the difference.
   **The cut, not kept.** After the change the load's 21,849 allocations are a node of `BTreeSet<Hash>` for each
   name that has children (about 13,000: one child each in a chain of lines). A `Children` index that holds one
   child as the name itself and makes a set for the second takes the load to 9,149 allocations. The load's time
   did not move beyond the spread: the least of 30 loads, six runs, 25.5 and 23.8 ms (1.7 lower), the median
   29.4 and 31.7 ms (2.3 higher), and the decode, which the cut does not touch, differed between the same two
   binaries by 5.3 ms in the median and 1.4 ms in the least. The cut is not kept. **The next causes.** (1) The
   decode, 24.6 of 55.7 ms, is 123,055 allocations, each seventh sampled with its stack: the header form's
   strings (the conversation, the instant's spelling, the kind) 33 %, the parents' vector 22 %, a `KeyName`
   cloned out of `Interned` for each key of each line 18 %, the keys' vector 11 %, the form's own vector 11 %.
   The last two and the parents are a `Vec` for each line, which a node of at most two parents and one key would
   hold in place. (2) The load, 31.1 ms, has no allocation left to cut that a sample names but the tree nodes
   (`held`, a conversation's lines, `children`). The key index for `naming` is not made: the allocation sample
   names `naming` in no cause of the load, and a mark for its time (34 ms median at #166, in the browser) has not
   been taken since. (3) The stream's answer, 1.45 s median from asked, and the first
   draw, 2.84 s, are still far from 1 s and 2.5 s. The lines' restore ends a median 0.71 s after the stream is
   asked (`lines restored`), the take 0.44 s of it; what the rest of the answer waits on, after the restore, is
   the next mark to take.

   *Measured at the content's read by name* (master at `0ded80e` against master with that one change). **The marks
   (taken, then removed):** the scene's marks in milliseconds from the worker's mark `stream asked`, with temporary
   marks in `stored` (`web/src/prodrome/content.ts`), in `dressing` and where the answer is posted, three warm loads of
   each of three runs. After `lines restored` (500 to 700), the core's scope of the stream (`lines First scoped`)
   takes 100 to 115; the content's read (`content First read`) takes 205 to 308 and **its time is one call**: in
   `stored`, `getAllKeys` over the range the 61 names span returns 17,396 keys and takes 180 to 215 (a `count` of
   the same range took 100 to 200 in the load and 41 to 79 alone, so the cost is the browser's walk of the range,
   not the keys' transfer), then the reads by name, which the 61 names of 17,396 rows allow (`present` 61 of 17,396),
   take 8 to 13; `content First held` follows by 5 to 85; `streamOf` (`stream drawn`) by 20 to 100; the dressing's
   `blocks.get`, its join and the post of the answer by 2 to 190 in all. So the largest step after the restore is the
   content's key scan, and it is inside `web/`. **A second finding, not cut:** the worker's mark `stream asked` is
   set 285 to 500 ms (six loads) after the page's question reaches the worker, the question waiting on `ready` in
   `worker.ts` (`loadCore` and the stores `questions.serve` makes); the scene's answer is measured from the question,
   so this wait is in the answer's 1.4 s, and the plan's 0.74 s "after the restore, with no mark" is partly before the
   mark, not after the restore. **The cut:** `stored` chooses its read by the lane, in one match: the lane `First` (the stream's
   and a conversation's lines) reads each name by name and scans no range; `Behind` (the whole store) keeps the keys
   and rows of the range in one read; `Ahead` (the prefetch), which wants the names present and no rows, keeps its
   scan of the keys. The choice from the keys' count, which needed the scan, is gone. Read by name in a throwaway scene on the same store (17,629 rows, rates 1 and 0.67, one run
   each): 64 names took 3 to 4 ms, 1,024 took 110 to 170 ms, 4,096 took 470 to 510 ms, 13,000 took 1.59 to 1.60 s and
   17,000 took 1.80 to 2.01 s, where a scan of the range's keys and rows took 1.11 to 1.40 s. So a read of most of the
   store is slower by name, by 0.2 to 0.4 s at 13,000 names and 0.6 to 0.7 s at all of them, and a sparse read is cut
   by the whole of the scan; that is why `Behind`, which a search waits on, keeps its range read, and the cost is not
   taken on. The break-even is at names of about 0.65 of the rows.
   **In the browser:** the `bigstore` scene at `SUZATARY_E2E_BROWSER_CPU=0.67`, the web as `build-web.sh` ships it
   from each tree and the debug fixture server, three warm loads a run; six runs of each build, the builds
   alternating, the old build first in the first three pairs and second in the last three, on a 4-core cloud
   container with nothing else running. Eighteen loads of each build, milliseconds, before then after, mean with the
   standard deviation and median: **the content held** (`content First held`, from the stream's mark) 1,041 (207),
   median 1,003, and 784 (212), median 717, a fall of 257 ± 70 (one standard error of the difference), lower in six
   of six runs by the median; **the take** 411 (90), median 406, and 403 (104), median 399, a fall of 8 ± 32, as it
   should be, the change not touching it; **the stream's answer** 1,574 (359), median 1,509, and 1,410 (348),
   median 1,312, a fall of 164 ± 118, lower in five of six runs; **the first draw** 2,743 (505), median 2,642, and
   2,496 (491), median 2,402, a fall of 246 ± 166, lower in five of six runs and under 2.5 s in 7 of 18 loads before
   and 12 of 18 after. The content's fall is what the change makes, 3.7 times its error; the answer's and the draw's
   falls are 1.4 and 1.5 times theirs and about the content's size (257), so they are consistent with it and not
   proved apart from it, as at the Prodrome's `Hash` of 32 bytes. **Neither target is met:** the stream answers in a
   median 1.31 s, not under 1 s, and the first draw is a median 2.40 s, under 2.5 s in 12 of 18 loads, not in all.
   **The next causes**, from the marks above, of the answer's median 1.31 s: (1) the wait for `ready` before the
   stream's mark, 0.29 to 0.50 s, which is not marked inside (the core's fetch and compile, and the stores
   `questions.serve` makes); (2) the lines' restore, 0.60 s from the mark, the take 0.40 of it, a Prodrome decode and
   a stored format; (3) the core's scope of the stream, 0.11 s, and `streamOf`, 0.09 s. The next mark to take is the
   wait for `ready`, split into `loadCore` and `questions.serve`.

   *Measured at the `ready` wait* (master at `67db7e1`, the same scene, on another host than the paragraphs above). **The marks (taken, then removed):** the
   worker's marks from its start, in `worker.ts`, in `loadCore` and in `questions.serve`, and the page's marks where
   it makes the worker and posts the stream; three warm loads. From the worker's start to the core's load: the
   module's response headers 8 to 105 ms, the glue's import 98 to 186 ms (beside the headers), then the compile and
   instantiate of the 8 MB module 319 to 418 ms, ending 500 to 690 ms after the start. `questions.serve` makes its
   stores in 3 ms, and the stream is asked 3 to 5 ms after that. **A correction to the finding above:** the 0.29 to
   0.50 s matches a count from the worker's first message, which is not the stream's question: the page asks `Events`,
   `Shown` and others 80 to 100 ms after it makes the worker, and posts the stream 317 to 506 ms after it makes the
   worker, when the page's own work ahead of the question is done. So the stream waits on `ready` 94 to 187 ms, of the
   core's 500 to 690 ms; the largest step is the module's compile (0.32 to 0.42 s), and `serve`'s stores are no part of
   the wait. **The cut:** the loader (`boot.ts`) started the worker as it names the build, before `app.js` is fetched,
   and the app took it at its first question (as `primed` hands over the first read), keeping what the worker said
   before then. **In the browser:** the `bigstore` scene at `SUZATARY_E2E_BROWSER_CPU=0.67`, six runs of each build,
   three warm loads a run, the builds alternating, the old build first in the first three pairs and second in the last
   three. Eighteen loads of each, before then after, milliseconds, mean (standard deviation) and median: **the
   stream's answer** 1,022 (226), median 931, and 966 (260), median 905, a fall of 56 ± 81 (one standard error of the
   difference), lower in three of six runs by the median; **the first draw** 1,921 (318), median 1,811, and 2,093
   (462), median 1,998, a rise of 172 ± 132, under 2.5 s in 17 of 18 loads before and 14 of 18 after. The answer's
   fall is under its spread and the draw is slower. The new build was slower in the three pairs where the old ran first
   (first draw medians 2.68, 2.77, 2.21 s against 1.88, 2.11, 1.80 s) and level in the three where it ran first (1.81,
   1.91, 1.60 s against 1.78, 1.77, 1.81 s), so the order matters and no run shows a gain. A likely reason, not
   measured: with the browser held to 0.67 of a core, the worker's compile ahead of the page's own start takes the
   page's time. **The cut is not kept.** On this host master's medians
   are 0.93 s for the answer (under 1 s in 12 of 18 loads) and 1.81 s for the first draw; they were 1.31 s and 2.40 s
   on the host of the paragraphs above, so the host's speed moves them by more than any cut here, and this paragraph
   does not say the targets are met. **The next causes:** (1) the page compiles a second copy of the same 8 MB module
   on its main thread (`loadCore` in `pages/local.ts` and `typst/page.ts`, begun at about 0.9 s on the page's clock,
   while the worker's compile ends); a `WebAssembly.Module` can be handed to the worker, so one compile serves both;
   its cost is not measured; (2) the worker's own compile of the module, 0.32 to 0.42 s, which falls with the module's
   size (`measuremodulesize`); (3) the lines' restore and the core's scope, as above. The next mark to take is the
   page's `loadCore` on its main thread.

   *Measured at the page's `loadCore`* (master at `446fdcc`, the same scene, on a third host). **The marks (taken, then
   removed):** the page's marks where `loadCore` starts, where the response arrives and where the module is instantiated,
   and where the reading of the local decisions asks for the core and gets it; three warm loads at
   `SUZATARY_E2E_BROWSER_CPU=0.67`. `loadCore` starts 0.99, 1.29 and 1.12 s into the page's clock, when the first
   reading of the local decisions asks for the core, and nothing asks earlier. The response arrives 99 to 109 ms later and
   the compile and instantiate of the module take 400, 595 and 903 ms, so the second copy is ready at 1.49 to 2.12 s and
   the decisions reading waits on all of it. The typst page and the typst editor did not ask in these loads. That compile
   runs when the worker's has long ended (the worker's ends 0.5 to 0.7 s after its start) and takes the browser's
   0.67 of a core while the worker restores the lines. **The cut:** the worker compiles the module (`compile`, then
   `instantiate` over it, in `core.ts`) and posts it to the page as soon as it is compiled, before its own instantiate;
   the page makes its core from that module (`remote.core`), which starts the worker if no question has. The worker
   compiled first and ends before the page asks, so the page takes the module and compiles none. A worker that stops
   before it hands the module over fails the page's core with its words (`web/test/worker.test.ts`). The worker's
   own `ready` is as before, a compile and an instantiate of the same module; the worker's first answer is covered by
   the `bigstore` scene below and by `web/test/worker.test.ts`'s channel tests. **In the browser:** the `bigstore`
   scene at `SUZATARY_E2E_BROWSER_CPU=0.67`, twenty runs, ten of each build, three warm loads a run, the builds
   alternating in pairs: the old build first in the first three pairs, second in the next three, then two pairs of each
   order. Thirty loads of each, before then after, milliseconds, mean (standard
   deviation) and median: **the stream's answer** 1,487 (326), median 1,407, and 1,254 (374), median 1,112, a fall of
   233 ± 103 (one standard error of the difference, over the runs' means); **the first draw** 2,773 (503), median 2,642,
   and 2,488 (511), median 2,300, a fall of 285 ± 131. The first draw is under 2.5 s in 11 of 30 loads before and 18 of
   30 after; the answer is under 1 s in 0 of 30 before and 4 of 30 after. Each fall is 2.2 to 2.3 times its standard
   error and lower in 6 of the 10 pairs by the runs' medians; it is smaller than the standard deviation of single loads,
   so one load does not show it, and the order did not decide it (the new build was lower in 3 of 5 pairs run second and in 3
   of 5 run first). The cut is kept on the standard #183 used, the fall against its standard error; a reader who holds
   it to the spread of single loads can drop `remote.core` and the module's handover, which are one change. **The
   targets:** on this host master's medians are 1.41 s for the answer and 2.64 s for the first draw, and the final
   build's are 1.11 s and 2.30 s. The first draw's target is met at this host, the answer's is not, so coreskeleton's
   timing stage is not done. **The largest cause left:** the lines' restore, 0.33 s in the median (the worker's marks
   from the stream's start to `lines restore taken`, 30 loads), 30 % of the answer's 1.11 s. The wait for the core
   to be ready is the next, about 0.2 s (18 %; six loads, from the stream's arrival to the start of its serving). The
   stream's own work from its start to its draw is 0.78 s in the median, and the answer is posted 15 to 90 ms after the
   draw.

6. **The chains into the core.** The chains become replicas of the generic kind
   in the worker; the page's `source` becomes a view; `remote.hold` and P3, P1,
   P2 and W1 go; writes seal through the core (with or after LOCALWRITES stage
   7). *Laws:* the rollback law over the core; an unsent act survives every
   reload and build update. *Measure:* lines removed (most of `sync.ts`,
   `remote.ts`'s delta), the todo list's warm draw.
7. **The last upgrade.** The next database version (12 and 13 went to stages 4
   and 5) keeps every unsent literal of the `chain` rows and deletes the `chain`
   store and every D9 row. The other upgrade branches went in stages 3a and 3b,
   by the owner's direction of 2026-11-03: each stage deletes the old shapes it
   leaves unused, and a device on an old format takes its stores again. From
   here the schema is fixed.
8. **The local fold goes, if measured.** With the chains warm from the core,
   measure the todo list's first draw from the core alone. If it is within the
   first-paint budget, delete L1, `primed` and `boxFolds`. If not, L1 stays, and
   the PR records the numbers instead.
9. **The box's memo by version.** `store::memoised` takes a version; the context
   `Reading`, the memory and topics readings, the inbox fold, a round's
   transcript and the fold's rows go through it; `Graph::reading` becomes an
   instance; mail's maps are keyed by notmuch's revision and the two files'
   hashes. *Laws:* a memoised reading equals the reading made fresh, over
   generated store histories; after an erasure no memo entry holds a word the
   erased key opened. *Measure:* a session opening's time on the live shape
   before and after; lines removed (the per-call rebuilds).

Stages 6 to 8 follow stage 4's pattern for the chains, in order. Stage 9 is
independent of the rest and can go in any order.

**State on 2026-12-05** (master at `1838cce`, release 2.1.347; each line is read from the code, not from
a changelog). The history before `9b4cfcf` (2026-11-30) is one squashed commit, so a stage that landed
before it is named by its file.

- **Stage 6 (the chains into the core): landed**, before `9b4cfcf`. `web/src/stores/chainsync.ts` holds
  each chain as a replica in the worker, through the engine every store uses
  (`web/src/prodrome/replicasync.ts`). The page's `web/src/stores/sync.ts` holds no replica: it asks the
  worker (`Unsent`, `Order`, `Elsewhere`, `Reading`), and `appendAct` hands an act to the worker, which
  seals it. `remote.hold`, `prodrome/replica.ts` and `handover.ts` are not in `9b4cfcf`. The page's
  `sync.ts`, `objects.ts` and `remote.ts` are now 559 lines, against 1,629 for the five files the
  page-thread plan counted. The law "no page module holds a chain" is `web/test/bundle.test.ts`; the law
  "an unsent act survives a build update" is `web/test/stored14.test.ts` (`a2bb135`). The part of the
  stage that moves authoring into the worker is `localwrites` stage 7: **moved to `localwrites`**.
- **Stage 7 (the last upgrade): landed in part.** `web/src/stores/objects.ts` is database version 14. It
  deletes every store of an older shape, and it moves each chain's row to a `carry:<chain>` key, which
  the worker reads into the chain's core as the tab's own writes once and then deletes (`carried`,
  `dropCarried`). Left: the `chain` store still exists. It holds the `own/lines` row
  (`web/src/stores/ownlines.ts`) and the carry rows, so the schema is not yet fixed. The own lines' row
  is a tab's own write: **moved to `localwrites`** (§2.4). When it has gone from the store, the version
  that deletes `chain` is the one line left of this stage.
- **Stage 8 (the local fold goes, if measured): measured 2026-12-06, the three stay.** L1
  (`web/src/app/cache.ts`, the key `suzatary.fold.<chain>`, read by `restoreFold` in `stores/sync.ts`),
  `primed` (`app/primed.ts`, started by `boot.ts`) and `boxFolds` (`stores/sync.ts:138`) still exist.
  The plan names no budget in milliseconds for the todo list's first draw, so the measure is the draw
  with the three in place against the draw without them.
  Scene: `scripts/web-e2e.sh bootbench`, the first row of `#/` from the navigation's start, at a CPU
  throttle of 4 over Fast 4G, three runs of three starts each per condition, on a 4-core cloud
  container (Chromium 154, debug fixture server, nothing else running). Tree: `746e577` (release
  2.1.361). "Off" is an uncommitted patch of three lines: `boot.ts` does not start `primed`,
  `restoreFold` does nothing, and `refetchFold` returns at once, so the rows are the core's
  `List` alone and the box's fold is never fetched.

  | First row, ms, per run | In place | Off |
  |---|---|---|
  | Warm (worker holds the chain) | 704, 820, 761 | 1502, 1424, 1123 |
  | Cold (nothing held) | 2380, 2251, 2347 | 2805, 2448, 2392 |
  | Warm, first API request | 64, 66, 62 | 271, 224, 156 |

  The core alone draws the warm list about 1.9 times later (median 761 ms against 1424 ms) and the cold
  list no sooner (2347 ms against 2448 ms, inside the spread of the runs). The stage's condition fails,
  so L1, `primed` and `boxFolds` stay. Not measured: the throttle at 1, and the bigstore chains (the
  bench's fixture is the small `bootbench` chain). It reopens when the core's warm `List` answers the
  first row in under 800 ms on this scene. Page-thread stage 2 is unchanged by this: `boxFolds`
  stays, so the page still decodes the box's fold, and that stage keeps its place for moving the
  fetch into the worker. Deleting `boxFolds` also needs the views module's `local_decisions` to read
  the core's fold, which lives in `app/`.
- **Stage 9 (the box's memo by version): done.** `store::Version` is the
  key of `store::memoised`: named stores at their heads and an optional argument; the two readings
  of `serve/settings.rs` used it, and the build's went: its rows are folded at `now`, so a version holding the instant never hits. The figures above strike every other reading, since the stores
  already keep a reading per heads, so no reading that opens erasable words goes through the memo,
  and `memoised`'s doc says why none may. `Graph::reading` stays: its entries die with one graph.
  Mail's maps stay unmemoised, measured on a generated maildir of 3,000 messages (a debug build;
  `measure_one_list_over_a_generated_maildir`, run by hand). A mail list loads only the newest
  `limit` files, not every message: a list of 50 takes 58 ms and reads 209 kB, and the two notmuch
  calls that name and show those 50 take 59 ms of it, so the file reads, parses and PDF-kind lookups
  are under the run-to-run noise. Memoising the rows by notmuch's revision would add a 3.5 ms
  `notmuch count --lastmod` to save under 1 ms. Deriving the rows from notmuch's headers cannot
  give the same rows: the `held` flag scans the whole file and its PDF text layers. The only reads of
  every file are `summaries`, the queue and `locate_all` (359 ms and 12.6 MB for 3,000 messages),
  which the triage run makes after a sync has moved the revision, so a memo would not hit. `load_state`
  reads a file the ledger holds in 25 µs. The cost of a list is the two notmuch calls (28 ms and 31 ms).
