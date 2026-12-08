# The TypeScript cut: what stays, what moves into Rust, what is the framework's (2026-11-28)

Status: stages 6 and 7 are done. Roadmap `frameworksplit`. This note is a measure and a plan, with no code. Section 6
gives the stages, and each stage is one pull request. It was written from the code of 2.1.295
(`8b93883`), and every figure below is measured on that tree unless it says "estimated". Up to
2.1.297 (`f265923`), `web/src` changed in two files: `view/toast.ts` grew from 101 lines to 120
and `pages/program.ts` kept its 447. Both are class (a), so no class or stage moves.

The roadmap task `frameworksplit` wants the web framework in a public repository of its own, with
one command that builds and serves a small local-first app with no deployment behind it.
`docs/FRAMEWORK-PLAN-2026-11-02.md` made every page a Rust program over `app/viewtree`, and the
program kinds plan (2.1.273 to 2.1.287, now in the project's memory) added subscriptions, the two
program kinds and the desk as the one application. All its stages have landed. This note asks what
is left in `web/src`, and what each part becomes.

## 1. The answers

- **`web/src` holds 19,703 lines of TypeScript in 184 files**, and the generated wire adds
  3,115 more (`web/src/wire/generated`, git-ignored, §2.5). The brief's 22,700 counts both.
- **By class** (§3, each mixed file divided by function):

  | Class | Lines | Share |
  | --- | ---: | ---: |
  | (a) the view framework's runtime | 4,687 | 24% |
  | (a/P) the replica's device runtime, which is Prodrome's and not the framework's | 2,531 | 13% |
  | (b) this application's shell and ports | 5,573 | 28% |
  | (c) logic that a Rust program should own | 4,428 | 22% |
  | (d) dead, or a second copy of what Rust or another file owns | 2,434 | 12% |
  | (e) generated, in the tree | 50 | 0% |

- **In the bundles** (§2.4), the same classes are 29%, 10%, 29%, 22%, 10% and 0% of the 369,297
  minified bytes of `web/src`'s own code (128,566 after brotli). In the core's worker, logic is
  the largest class, at 31%.
- **The framework needs about 2,400 lines of TypeScript** (§5), out of the 4,687 of class (a).
  The rest of (a) is this application's, after its Suzatary names are made data, or it goes with
  a later stage.
- **The replica on the device is not the framework's.** The 2,531 lines of (a/P) touch IndexedDB,
  the network, WebCrypto, Web Locks and the worker, and name no Suzatary concept once their store
  names are data. By AGENTS.md rule 11 they belong to the Prodrome as its device host. The
  framework's example app keeps its model through one generic persistence effect and needs no
  replica (§5).
- **Two defects were found while measuring** (§4): the device's own-lines row is joined by a
  TypeScript order that is not commutative, and the bar's Briefing destination differs from
  Rust's `Route::destinations`.
- **Seven stages** (§6) remove about 7,000 lines of TypeScript for about 3,200 lines of Rust,
  estimated: every line of classes (c) and (d). They leave about 2,400 framework lines, about
  2,500 lines of the Prodrome's device host and about 7,800 lines of this application's own.
  Stage 6 is the last stage before the split, and stage 7 is the split. The first stage to do is
  stage 1, the deletions with no change of behaviour (§7).

## 2. How it was measured

### 2.1 Lines and importers

`wc -l` over every `.ts` file of `web/src`. The importers come from a scratch script that reads
each file's `import … from`, `export … from` and `import("…")` with a relative path, and walks
the graph from the six build entries of `scripts/build-web.sh`: `main.ts`, `boot.ts`, `sw.ts`,
`typst/worker.ts`, `prodrome/worker.ts` and `pages/rehearse.ts`. Two files are reached from no
entry: `typst/intent.ts` and `chat/marks.ts`. A grep of `web/test`, `web/e2e`, `app/` and
`scripts/` finds their only importers in tests. An export that the graph reaches can still be
unused, so each export named "unused" below was searched by name in `web/src` and found nowhere
outside its own file.

### 2.2 Whether Rust already holds a rule

For each rule called a second copy, the Rust owner was found by name and read: the route grammar
(`app/pages/src/route.rs`), the destinations (`Route::destinations`), the own-lines answer order
(`app/store/src/replica/writes.rs`, `Answer`'s `Ord`), the reference grammar
(`suzatary_base::reference`), the held-value grammar (`suzatary_held`), the zone arithmetic
(`app/pages/src/zone.rs`), the todo's parts (`todoparts.rs`, `todos.rs`), the verbs of a round
(`conversation.rs`), and the chain verifier of the Prodrome's wasm exports.

### 2.3 The class of a mixed file

A file with lines of two classes is divided by function, and the lines are counted per class
(`program.ts`: 255 framework, 192 this application's). These divisions are estimates to about
ten lines a file. The totals in §1 add up to the 19,703 lines exactly.

### 2.4 The bundle's bytes

esbuild's metafile, with every entry of `scripts/build-web.sh` built by the flake's esbuild with
the script's flags, and the generated wire left external, so the figures count `web/src`'s own
files only. Each input's `bytesInOutput` is divided between classes in the same proportion as its
lines. An input that two bundles hold (the page's and the worker's) counts in both, since a device
fetches both. Brotli is not additive over inputs, so it is given for the whole only.

| Class | All bundles | Share | The page's bundle (`app.js` and chunks) | The core's worker (`prodromework.js`) |
| --- | ---: | ---: | ---: | ---: |
| (a) | 108,015 | 29.2% | 65,805 | 20,939 |
| (a/P) | 38,083 | 10.3% | 8,311 | 29,772 |
| (b) | 105,598 | 28.6% | 76,645 | 21,902 |
| (c) | 81,443 | 22.1% | 43,382 | 36,038 |
| (d) | 35,233 | 9.5% | 25,573 | 8,564 |
| (e) | 830 | 0.2% | 409 | 421 |
| **All, minified** | **369,297** | | **220,134** | **117,688** |

The six bundles are 370,776 bytes minified and 128,566 after brotli at quality 11. In the core's
worker, class (c) is the largest class: 30.6% of its bytes are logic that the core's own module,
in the same thread, could hold.

### 2.5 The generated wire

`scripts/wire.sh`'s two generators, run into a scratch directory: `wire.ts` 1,705 lines (the
wire's types), `pages.ts` 1,220 (the pages' host contract, with `TAGS`, `EVENTS` and `OP` at its
end) and `payload.ts` 190 (the decoders), 3,115 lines. Of `pages.ts`, the framework's own part is
`Reading`, `Input`, `Slot`, `SubPatch`, the three tables and the patch's opcodes, about 30 lines;
the rest is this application's, generated from `app/pages`. Today the framework's part is
printed by `app/pages/tests/boundary.rs`, and `viewtree` has no generator of its own (stage 6).

## 3. The measure, file by file

Each table gives the lines, what the file does, who imports it, and its class with the reason.
Files under about 40 lines with the same class are grouped. "Shell" means `main.ts` and
`web/src/shell`; "host" means `pages/program.ts`, `local.ts` and `parts.ts`; "worker" means the
core's worker, `prodrome/worker.ts` and `questions.ts`.

### 3.1 By directory

| Directory | a | a/P | b | c | d | e | Lines |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| prodrome | 0 | 2,513 | 1,149 | 2,078 | 680 | 0 | 6,420 |
| app | 1,257 | 0 | 766 | 448 | 119 | 0 | 2,590 |
| shell | 899 | 0 | 400 | 652 | 320 | 0 | 2,271 |
| view | 228 | 0 | 500 | 80 | 401 | 38 | 1,247 |
| pages | 560 | 0 | 610 | 39 | 25 | 0 | 1,234 |
| typst | 0 | 0 | 785 | 237 | 51 | 0 | 1,073 |
| algebra | 476 | 18 | 261 | 75 | 115 | 0 | 945 |
| todo | 0 | 0 | 160 | 327 | 434 | 0 | 921 |
| chat | 0 | 0 | 182 | 467 | 240 | 0 | 889 |
| painter | 700 | 0 | 14 | 0 | 0 | 0 | 714 |
| wire | 382 | 0 | 280 | 0 | 41 | 0 | 703 |
| root files | 185 | 0 | 466 | 0 | 8 | 12 | 671 |
| inbox | 0 | 0 | 0 | 25 | 0 | 0 | 25 |
| **Total** | **4,687** | **2,531** | **5,573** | **4,428** | **2,434** | **50** | **19,703** |

### 3.2 `web/src/prodrome` (6,420 lines): the replica on the device

All of it runs in the core's worker or talks to it. About 2,500 lines must stay TypeScript because
they touch IndexedDB, `fetch`, `postMessage`, WebCrypto, Web Locks or `BroadcastChannel`. About
2,100 lines are logic: a sync state machine, a hand-over policy, a reading cache, and rules and
sentences. About 680 lines are dead or copies.

| File | Lines | Does | Importers | Class |
| --- | ---: | --- | --- | --- |
| `core.ts` | 808 | the wasm core's interfaces, a decoder of each answer, `loadCore` | 22 files | a/P 763, c 45: `framed` is a second reader of the u32-LE frame layout of `store/src/snapshot.rs` |
| `questions.ts` | 640 | the worker's protocol (`Table`), `serve`, `listen` (the lanes) | worker, remote, the syncs, `chat/dressed`, host | a/P 430, c 210: the reading cache (`KEPT = 4`), the price memo, the Conversations re-fetch loop, `drawnByTheBox`, `receiptsOf`. Owner: a reading session in `app/wasm` |
| `linesync.ts` | 628 | the lines store: pull, content, purge of erased keys, prefetch plan | storeset, storesync | a/P 250, c 180, d 198: about 200 lines repeat `replicasync.ts` (`Landing`, `QUIET_MS`, `AGAIN_MS`, `startOver`, `pullNow`, compaction) |
| `replicasync.ts` | 366 | one store's engine: restore, pull by pieces, epoch start-over, land, compact, reset | chainsync, storeset, linesync | a/P 150, c 216: the pull machine, generic over a schema. Owner: beside `store/src/replica/pulling.rs`, in the Prodrome |
| `storeset.ts` | 356 | every store but the chains: wiring, readiness, pull order, topic write, seal | questions, storesync | b 200, c 156: the pull order, `readyOf`, the seal's one retry |
| `replicalog.ts` | 344 | a store's snapshot and framed log, its identity and floor, compaction | the three syncs | a/P 250, c 94. **Stored format** (§3.9) |
| `content.ts` | 323 | content by name: IndexedDB first, then the box in three lanes, admitted by hash | linesync | a/P 153, c 170: the lane scheduler; `MOST_HASHES` and `MOST_BYTES` copy `api/src/query.rs` and `api/src/routes.rs` |
| `sync.ts` | 312 | the chains on the page's side: the fold on screen, the box's fold cache, act, reset | 7 files | b 200, c 112. **Stored format**: the box's fold in `localStorage` |
| `chainsync.ts` | 289 | each todo chain in the worker | questions | b 170, c 119: `trusted()`, and `signaturesMade`, a string test where `store/src/replica/objects.rs` has a predicate |
| `storesync.ts` | 286 | the stores on the page's side, the store events stream | chat, main, host | b 230, c 56 |
| `written.ts` | 257 | the hand-over of every written store: sign, post, receipts, refusals | chainsync, storeset | a/P 110, c 147: the status table (`failed`), the dated-ahead rule (`due`), the told-once sets. Owner: `store/src/replica/writes.rs` |
| `ownlines.ts` | 223 | the own-lines rows, the device's Web Lock and channel | linesync, storeset, written | a/P 120, c 103: `rank` and `join`, a second copy of `writes::Answer`'s order, which differs from it (§4.1). **Stored format** |
| `prodrome.d.ts` | 186 | a hand declaration of the core's glue | core (resolution only) | d: `loadCore` casts the import through `unknown`, so it checks nothing, and it has drifted from `app/wasm` |
| `objects.ts` | 180 | the device database, schema 14, its upgrades, the join-row helper `Rows` | 7 files | b 170, a/P 10. **Stored format** |
| `verify.ts` | 175 | `sha256Hex`, and a chain verifier | content (`sha256Hex` only) | a/P 10, d 165: the verifier runs only in tests and copies the Prodrome's own (its sentence is the same) |
| `excluded.ts` | 129 | what a reading left out (SPEC law 44): a join and its sentences | 14 files | c: the join is the core's; the sentences are `chrome.rs`'s |
| `intents.ts` | 101 | the set of asks the history does not hold yet | intentsync, host | c 55, d 46: `shown`, `about` and `fold` are unused; `app/pages/src/intents.rs::about` is the live copy |
| `asks.ts` | 101 | the closed vocabulary of acts and how each reaches the box | host, intentsync | b 20, c 40, d 41: `signature` repeats `card.rs::signature`, `about` is unused |
| `intentsync.ts` | 94 | the asks' effects | main, host, `todo/acts` | b 55, c 39 |
| `signer.ts` | 93 | the device's Ed25519 key in WebCrypto, kept in its own database | 9 files | a/P 85, c 8. **Stored format** |
| `progress.ts` | 71 | how far a sync has come, and its words | 4 files | c: `chrome.rs` |
| `folds.ts` | 60 | the box's fold of a chain, kept while its heads hold | sync | a/P 25, c 35 |
| `remote.ts`, `lanes.ts`, `worker.ts`, `phases.ts` | 155 | the worker's transport and its priority lanes, the entry, timeline marks | many | a/P |
| `pieces.ts`, `heads.ts`, `keep.ts`, `topics.ts` | 120 | a pull piece by piece, heads as a set, the content budget, a topic's store | many | c (14 of `topics.ts` is b) |
| `lines.ts` | 44 | `Scope`, `Sealing`, `Asking`, `Sealed` | 5 files | d: hand copies of `lines/src/secretary` types, which ts-rs can print |
| `copies.ts`, `vouch.ts`, `readings.ts`, `stores.ts`, `said.ts` | 79 | the copies' names, a vouch, the leavings by reader, the store names, a lazy toast | many | b |

### 3.3 `web/src/app` (2,590 lines)

| File | Lines | Does | Importers | Class |
| --- | ---: | --- | --- | --- |
| `rendered.ts` | 252 | Typst's HTML on the device: memory, worker and IndexedDB tables, eviction | 9 files | b 170, c 82: `evict` and the finding rule are the core's (`app/wasm/src/memo.rs`) |
| `app.ts` | 243 | the tab's `App` value: the route log, who it is, the stream, the reach | 20 files | c 210, b 33: `step`, `reach`, `unsigning`, `live`. Owner: the desk's model |
| `newbuild.ts` | 207 | the offer of a newer build, the service worker's registration | main | a 190, b 17 |
| `worker.ts` | 206 | the service worker: each build's files from that build's cache | sw | a |
| `shell.ts` | 147 | which files are one build, their names and caches | 8 files | a 110, b 37: `FILES`, the fonts and the cache names are this application's manifest |
| `wipe.ts` | 142 | a revoked or lapsed device deletes what it holds | main | b |
| `time.ts` | 141 | instants, the owner's days through `Intl`, the zone's offsets for Rust | 30 files | a 80 (the `Intl` reads), d 61: `ms`, `instant`, `daysBetween`, `nextDay` repeat `zone.rs` |
| `asked.ts` | 138 | one register per question asked of the box | chat, main, host | a |
| `idb.ts` | 132 | the IndexedDB door | 10 files | a |
| `ui.ts` | 119 | the ui registers over `localStorage`, heard across tabs | 9 files | a (its prefix is this application's) |
| `store.ts` | 92 | the fold on screen, and which reading replaces which | 10 files | c 80, a 12: `replaces` is a decision with no Rust copy |
| `beacon.ts` | 72 | a tab's failure told to the box | main, prodrome | a 60, b 12 |
| `pushtoken.ts` | 67 | the Android portal's push token | boot, main | b |
| `richkeep.ts` | 61 | a fold's rich fields filled from the blocks | sync | c 50, b 11: a projection over `Entry`, `app/wasm/src/rendering.rs` |
| `cache.ts`, `blocks.ts`, `device.ts`, `lease.ts`, `registers.ts`, `presence.ts`, `ownerzone.ts`, `chain.ts` | 276 | the last fold kept, the blocks, persistence, the lease, the registers, presence, the zone, the chain | many | b (`chain.isChainName`, 10 lines, repeats `ChainName`: d) |
| `primed.ts`, `loader.ts`, `kv.ts`, `perf.ts`, `inflight.ts`, `bfcache.ts`, `theme.ts` | 239 | the first read, the build order, storage, timing, writes in flight, the back/forward cache, the theme | many | a |
| `sweep.ts` | 48 | moves the storage keys of older builds | main | d: a migration shim (AGENTS.md §10) |
| `due.ts`, `login.ts` | 26 | when the fold next moves, who `/api/me` says the tab is | main, app | c |

### 3.4 `web/src/shell` and the root files (2,942 lines)

| File | Lines | Does | Importers | Class |
| --- | ---: | --- | --- | --- |
| `shell/tiles.ts` | 647 | the host of the desk's tiles: elements, crumbs, dividers, resize | main | a 520, b 67, c 60: the crumb words, the divider words, `nearest` and the Back rule are `desk.rs`'s |
| `main.ts` | 506 | the entry: draws the skeleton and wires every part | entry | a 125 (draw, mount, navigation turns, install), b 381 (the dock, the stream, keying, the chain, the wipe and lease, the outbox loop, the pacer) |
| `shell/palette.ts` | 254 | the command palette, drawn by hand | main | c: a page with no program. Owner: `app/pages` |
| `shell/route.ts` | 213 | the `Route` sum, `parseRoute`, `hrefOf` | 20 files | d 200: a second parser of `route.rs`, held to it only by `app/pages/tests/hashes.json`; c 13: `forwarded`, which Rust lacks |
| `shell/nav.ts` | 209 | the bar and the More sheet | 5 files | d 120: `DESTINATIONS` and `activeFor` repeat `Route::destinations` and `Home::home`, and differ (§4.2); b 89 |
| `shell/keyboard.ts` | 175 | the keydown dispatch and the shortcuts sheet | main, host, palette | a 90, b 85 |
| `shell/address.ts` | 141 | the one writer of `location` and `history` | 7 files | a 120, b 21 (`suzatary:open`, `app.dispatch`) |
| `shell/keys.ts` | 109 | the keymap, `g` destinations, the shortcut list | keyboard | c: `app/pages` |
| `rich.ts`, `shell/page.ts`, `shell/leftout.ts`, `shell/syncing.ts` | 211 | Typst's HTML door, the skeleton, two bars | many | b (`rich.bodyOf`, 8 lines, copies the box's `body_of`: d) |
| `shell/chrome.ts`, `stale.ts`, `outbox.ts`, `keep.ts`, `hits.ts` | 246 | the header, the stale banner, the unsent toast, the tiles kept, the palette's hits | main, tiles | c (30 lines of painting: b) |
| `shell/desk.ts`, `placing.ts`, `routelog.ts` | 149 | the desk's application host, the tiles' places, the history log | tiles, main | a |
| `boot.ts`, `sw.ts`, `build.d.ts` | 82 | the loader, the service worker's entry, the defines | entries | a (`boot.ts` holds 10 lines of this application's hooks); e 12 |

### 3.5 `web/src/pages` and `web/src/painter` (1,948 lines): the host

| File | Lines | Does | Importers | Class |
| --- | ---: | --- | --- | --- |
| `pages/program.ts` | 447 | mounts a Rust page, performs its effects, starts its subscriptions | main, table, tiles | a 255: 15 of the 23 effect arms (`Again`, `Get`, `Post`, `Timer`, `Focus`, `Scroll`, `Copy`, `Go`, `Leave`, `Replace`, `Back`, `Toast`, `Offer`, `Release`, `Mark`), 4 of the 6 subscriptions, the module's load; b 192: `context()`, `Args`, and the arms `Keep`, `Sync`, `AgainWindow`, `Rendered`, `NewKey`, `Act`, `Endorse`, `Core`, `Reset` |
| `painter/painter.ts` | 295 | applies the patches, reports events by id | run, desk | a 285, b 10: `richOrText`, `/api/` and the class `block` |
| `pages/local.ts` | 213 | each `Local` a page watches | program | a 45 (`Ui`, `Kept`, `Scroll`), b 150 (16 Locals), c 18 (the intents filter, the decisions filter) |
| `painter/scroll.ts` | 202 | a scroll box as the runtime keeps it | local, program, run | a (4 lines name `body > header`) |
| `pages/parts.ts` | 169 | the foreign parts a Rust page names | program | a 40 (the dispatch), b 104, d 25: `Todos` draws the TypeScript list inside a Rust page |
| `pages/drain.ts` | 103 | a page's life (drawn, hidden, leaving, gone) and each effect's verdict | program, subscribed | a 70, b 33: two tables keyed by all 23 effects |
| `pages/table.ts` | 91 | each route's page, `absorbs`, `folds` | main, tiles | b 70, c 21: `absorbs` and `folds` are routing rules for `desk.rs` |
| `painter/run.ts`, `deliver.ts`, `mailbox.ts`, `soon.ts`, `files.ts` | 217 | the step, an input's delivery, one input at a time, a task, a file field | painter | a |
| `pages/subscribed.ts`, `rehearsal.ts`, `rehearse.ts`, `views.d.ts` | 211 | subscription patches, the rehearsal worker, the pages' declaration | program | a 150, b 61: the page list and the zone offsets |

### 3.6 `web/src/wire` and `web/src/typst` (1,776 lines)

| File | Lines | Does | Importers | Class |
| --- | ---: | --- | --- | --- |
| `wire/http.ts` | 315 | the one door to the box: GET or act, etag cache, timeouts, decode | 12 files | a 185, b 130: the `X-Suzatary-*` headers, `CLIENT`, 426 and 410, signing, the lease, `primed`, `inflight` |
| `wire/decoder.ts`, `text.ts`, `wait.ts` | 197 | decoder combinators, a value's JSON text, a read's bound | many | a |
| `wire/api.ts` | 141 | every route, named once | 9 files | b 100, d 41: `todo`, `authorUpdate`, `briefings`, `briefing`, `calendar` and `upload` are unused |
| `wire/storereads.ts` | 50 | the stores read from the box | prodrome | b |
| `typst/editor.ts`, `edit.ts`, `worker.ts` | 428 | the Typst editor part and its worker | parts | b 354, c 74: `edit.ts`'s `State` and `step` are a program in TypeScript |
| `typst/page.ts`, `draw.ts`, `place.ts`, `kit.ts`, `compiler.ts`, `typst.d.ts` | 431 | the `TypstView` part: a Typst view compiled in the tab and placed by key | parts | b: reached only through the Typst list's `TypstView` part. `place.ts` is a second keyed reconciler beside the painter |
| `typst/state.ts`, `tree.ts` | 163 | the Typst list's state: the filter, the rows, the urgency sort | parts | c: `typstlist.rs` |
| `typst/intent.ts` | 51 | parses `data-intent` | tests only | d: viewtree's `On::Intent` and `typstlist.rs`'s `Intent::of` replace it |

### 3.7 `web/src/view`, `algebra`, `todo`, `chat`, `inbox` (4,027 lines)

These directories predate the Rust pages. No Rust page calls them as a page; they are reached in
four ways: through the host's parts (`parts.ts`), through the host's Locals (`local.ts`), through
the shell, and from the core's worker (`questions.ts`). Each file's live chain is named.

| File | Lines | Does | Live chain | Class |
| --- | ---: | --- | --- | --- |
| `todo/todos.ts` | 244 | the list as a function: filter, urgency, dated, headline | parts (`Todos`), the Typst list's state, `app/due`, the palette | c 200, d 44: `todos.rs` and `todoparts.rs` hold the rules; `datedNext` has no Rust copy |
| `chat/refs.ts` | 249 | the reference grammar: print, parse, tokens, links | parts (`Prose`), nav, aside, Typst state | d 200: `suzatary_base::reference` (`mentioned` gives the ranges); c 49 |
| `view/frame.ts` | 228 | the TypeScript page runtime | `table.ts`'s `unknown` page; `firstDrawn` in main and program | d: viewtree's `Program`, `kit::Reading` and `chrome.rs` |
| `todo/card.ts` | 208 | a todo as a card, a keyed list of cards | parts (`Todos`, emitted by `message.rs` alone) | d: `todos.rs`'s card and `todoparts::chips` |
| `todo/curve.ts` | 168 | thirty days as a line | parts (`Curve`), `todo/thirty` (worker) | b 100 (the SVG), c 68 (`label`, `ofKnots`) |
| `view/heldvalue.ts` | 144 | the held-value placeholder's grammar and its chip | parts (`Prose`) | c 80: the grammar repeats `suzatary_held`; b 64: the chip |
| `algebra/memo.ts`, `table.ts`, `parsed.ts` | 261 | the memoised fold, its cache, a parse result | the `TypstView` part, `app/rendered` | b |
| `chat/rounds.ts`, `grouped.ts`, `days.ts` | 295 | a window grouped into rounds and days | the worker | c 262: `app/wasm` (the core's `Lines`); d 33: `verbFamily` and `foldOf` copy `conversation.rs` and run only in tests |
| `chat/aside.ts`, `inview.ts` | 128 | whether the secretary stands beside a page | main, chrome | c: `desk.rs` holds the `Dock` type and not the rule |
| `chat/dressed.ts`, `talk.ts`, `drafts.ts`, `conversations.ts` | 182 | a window dressed with the box's words, talk about a reference, the drafts, the list | Locals, main, palette | b |
| `chat/draftbox.ts`, `inbox/onscreen.ts`, `todo/share.ts`, `todo/thirty.ts` | 112 | a draft's conflict rule, titles off the fold, a shared text's body, thirty days sampled | Locals, worker | c |
| `todo/acts.ts`, `conflicts.ts`, `term.ts`, `undo.ts` (`actLabel`), `fulfillment.ts` (`whole`) | 182 | a todo's acts, its conflicts, a term's tree, rounding | `card.ts`, `todos.ts` | d: `todoparts.rs`, `todo.rs`, `todos.rs` |
| `view/typed.ts`, `empty.ts`, `format.ts` (70 of 81), `algebra/keyed.ts`, `reconcile.ts`, `chat/marks.ts` | 295 | drafts across a redraw, an empty note, numbers in words, keyed children | `frame.ts`, `card.ts`, `place.ts`, tests | d: the painter keeps the DOM node; `chrome.rs`, `zone.rs`; the viewtree's keyed diff |
| `algebra/match.ts` | 49 | fuzzy ranking | palette | c: no Rust copy yet |
| `algebra/register.ts` | 76 | the ui registers' version vectors, and `of` | ui, prodrome | a 50, c 26: `of` copies `prodrome_core::fold`'s frontier reading |
| `view/act.ts`, `disclosure.ts`, `kept.ts`, `overlay.ts`, `page.ts` | 190 | a button that runs once, a disclosure, a place kept, an overlay, the draw types | card, the shell | b |
| `view/pie.ts`, `icons.ts`, `marks.ts`, `loadmark.ts`, `placeholder.ts`, `href.ts` | 235 | the design system's marks in SVG, a link's reading | parts, the shell, `rich.ts` | b |
| `algebra/lo.ts`, `reading.ts`, `clock.ts`, `stream.ts`, `once.ts`, `serial.ts`, `source.ts`, `data.ts`; `view/dom.ts`, `focus.ts`, `toast.ts` | 704 | a reading's three states, its protocol, timers, a stream's reconnect, promises, a store, equality, the DOM builders, focus, the toast | everywhere | a |
| `view/tokens.ts` | 38 | the design tokens | many | e: `scripts/gen-tokens.mjs` |

### 3.8 What the core's worker runs in TypeScript

The worker runs 1,071 lines of class (c): the reading session of `questions.ts` (210), the rounds
and days of `chat/` (262), thirty days (`todo/thirty.ts` and `curve.ofKnots`, about 80), and the
pull, content and hand-over machines of §3.2 (about 520 of their logic is reached only there). All
of it holds no browser API, and the core's module is in the same thread.

### 3.9 What the device stores, and where it is defined

| Store | Where | Shape |
| --- | --- | --- |
| IndexedDB `suzatary`, version 14 | `prodrome/objects.ts` | stores `chain` (the rows `objects:own/lines`, `own/seen`, `own/acted`, and the older `carry:<chain>`), `content` (a literal or a husk by hash), `replica`, `blocks` |
| the replica log | `prodrome/replicalog.ts` | `<s>/snapshot` as `{through, bytes}`, `<s>/log/<12 digits>` as frame bytes, `floor/<s>` as `{at, id}`, `aside/<s>/…`; the bytes are the core's own form |
| IndexedDB `suzatary-keys`, version 1 | `prodrome/signer.ts` | `device` as `{public, key}`, a non-extractable `CryptoKey` |
| `localStorage` | `app/ui.ts`, `cache.ts`, `lease.ts`, `ownerzone.ts`, `pushtoken.ts`, `wipe.ts` | `suzatary.ui.<name>/<key>`, `suzatary.fold.<chain>`, `suzatary.heard`, `suzatary.zone`, `suzatary.pushtoken`, `suzatary.wiping` |
| Cache Storage | `app/shell.ts` | `suzatary-shell-<build>`, `suzatary-content`, `suzatary-current` |

A stage that moves a rule over these keeps the bytes and the key shapes as they are, so no stage
of §6 changes what a device stores. Where a stage deletes a reader of an older format, §6 says
what then happens to a device that still holds it.

## 4. Defects found while measuring

### 4.1 The own-lines row is joined in an order that is not commutative

`ownlines.ts`'s `rank` gives `Unsent` 0, a refusal for now (`Trust`, `Later`) 1, a final refusal,
an `Outdated` refusal and `LetGo` all 2, and `Taken` 3, and its `join` keeps the first record of
equal rank. `writes::Answer`'s `Ord` (`app/store/src/replica/writes.rs`) orders refusals by
`(kind, reason)` and puts `LetGo` above every refusal. So two tabs that keep `Refused{Trust}` and
`Refused{Later}` for one line, or a final refusal and `LetGo`, keep the row of whichever tab wrote
first, and the device's row can differ from what the core would join. The row's comment says the
join exists so that "two tabs keeping their moves in either order keep the same row". Stage 5
makes the core join the row, and so removes the copy; its law (two rows joined in either order are
equal) is the test that would have caught this.

### 4.2 The bar's Briefing destination differs from Rust's

`nav.ts`'s `DESTINATIONS` names `{ type: "briefing", date: "today" }`, and `Route::destinations`
names `Route::Briefings`. `tiles.ts`'s `label` and `keys.ts`'s `g` table are a third and a fourth
list of the same places. Stage 3 makes the desk draw the bar from `Route::destinations`, so one
list remains, and the owner chooses which of the two places the bar opens.

## 5. The smallest TypeScript the framework needs

A stranger's app is a Rust crate with a `Program` or an `Application`, a page that loads one
bundle, and a service worker. The TypeScript it must trust is the part that touches what wasm
cannot: the DOM, the event loop, the network, storage and the service worker. Every decision is
in Rust and type-checks against the stranger's own types.

| Module | From | Lines, estimated |
| --- | --- | ---: |
| `painter` (the patches, the events, files, scroll) | `painter/painter.ts`, `files.ts`, `scroll.ts` | 560 |
| `run` (the step, delivery, the mailbox, a task) | `painter/run.ts`, `deliver.ts`, `mailbox.ts`, `soon.ts` | 160 |
| `host` (mount, the generic effect arms, the subscriptions, a page's life) | the generic half of `pages/program.ts`, `subscribed.ts`, `drain.ts`'s machine | 360 |
| `application` (the URL door, the history log) | `shell/desk.ts`, `address.ts`, `routelog.ts` | 200 |
| `effects` (fetch as text, a stream, timers, focus, keys, copy) | the generic half of `wire/http.ts`, `text.ts`, `wait.ts`, `algebra/stream.ts`, `clock.ts`, the dispatch of `shell/keyboard.ts` | 430 |
| `persist` (a model's bytes kept in IndexedDB, across tabs) | `app/idb.ts`, `kv.ts`, `ui.ts` | 250 |
| `shell` (the loader, the service worker, a build's files, a newer build) | `boot.ts`, `app/loader.ts`, `worker.ts`, `shell.ts` with a manifest, `newbuild.ts`, `sw.ts` | 450 |
| `reading` (a value on its way, once, one at a time) | `algebra/lo.ts`, `reading.ts`, `once.ts`, `serial.ts` | 210 |
| **Total** | | **about 2,600** |

With the toast drawn in the program's own view (`toastinview`, which the tiles plan already
decided for pages) and the build offer's machine in Rust, the total is about 2,400. The generated
contract (the patch opcodes, the tags, the events, `Sub`, `SubPatch`, `Input`) comes from
`viewtree`'s own ts-rs output, about 40 generated lines, and not from `app/pages`.

**Not in the framework.** The decoders (`wire/decoder.ts`): a Rust program reads its answers with
its own types at its edge, as the pages do. The replica (`prodrome/`, class a/P): it is the
Prodrome's device host, a second package that plugs into the host as effect handlers. The tiles
host (`shell/tiles.ts`, `placing.ts`, `keep.ts`, about 600 lines with `app/tiles`): the tiles plan
(§8) puts it with the framework, so it moves in the split as a second package, and an app that
draws no tiles does not load it. Typst's HTML door (`rich.ts`, `view/href.ts`) and the design
system's marks stay this application's.

**The one command.** The framework's repository builds the bundle with esbuild and the module with
wasm-bindgen, both pinned in its flake, and serves the directory with a small static server of its
own (about 100 lines of Rust over axum, as `suzatary serve` is), so `nix run .#example` builds and
serves the example app with no npm and no box.

## 6. The stages

Each stage is one pull request that removes more lines than it adds, counted by
`scripts/size.sh` in characters first and lines second. "Lines removed" is TypeScript; "Rust" is
what it adds. Every figure is estimated from §3.

### Stage 1: delete what nothing needs (no change of behaviour)

- **Deleted:** `typst/intent.ts` and its two test files' cases; `chat/marks.ts` (the two e2e files
  name the mark's string, which `conversation.rs` emits); `verify.ts` but `sha256Hex`, after
  reading what its tests are about (`askwhattest`): `web/test/vectors.test.ts` calls it "the
  fallback verifier", and no file of `web/src` calls it, so the chain vector's case moves to
  `web/test/wasm.test.ts`, which already checks the core's `verifyObjects` against the same
  vectors; `prodrome.d.ts` (the generated `prodrome.d.ts` of wasm-bindgen or nothing, as
  `loadCore` casts); the unused exports of `intents.ts`, `asks.ts`, `api.ts`, `format.ts`,
  `disclosure.ts`, `marks.ts`, `placeholder.ts`, `grouped.ts`, `rounds.ts`, `undo.ts`, `card.ts`,
  `fulfillment.ts`, `curve.ts`; `lines.ts` for the ts-rs print of the same types; `sweep.ts` and
  the start's deletion of the older `suzatary-rendered` database.
- **Lines removed:** about 700. **Rust:** the ts-rs derive on four types, about 10.
- **Risk:** none at run time. **Stored format:** a device that still holds a storage key of a
  build older than `sweep.ts` keeps it unread, and a device that still holds `suzatary-rendered`
  keeps it until the wipe, which deletes every database of the origin. Both are bytes, not
  state, and no reader of them remains.
- **Scenes:** the web tests and every e2e scene, unchanged in count except the deleted cases.
- **Unblocks:** a smaller surface for every later count.

### Stage 2: the last TypeScript page and the old list's parts

- **Moved to Rust:** `message.rs` draws a message's todos with `todos.rs`'s card and
  `todoparts::chips`, reading the fold through the `Local` it already has, so `Part::Todos`
  goes; the `unknown` route becomes a Rust page of `chrome.rs`; `firstDrawn` becomes a mark the
  host sets at a program's first patch; the Typst list's filter, rows and urgency sort
  (`typst/state.ts`, `tree.ts`) are `typstlist.rs`'s, which hands the `TypstView` part its
  state ready to compile, and the part's keyed placement (`typst/place.ts`) becomes the
  painter's `Block` nodes.
- **Deleted:** `todo/card.ts`, `acts.ts`, `conflicts.ts`, `term.ts`, `algebra/keyed.ts`,
  `reconcile.ts`, `view/empty.ts`, `view/frame.ts`, `view/typed.ts`, `typst/state.ts`,
  `tree.ts`, `place.ts`, the `Todos` part.
- **Lines removed:** about 1,200. **Rust:** about 250.
- **Risk:** a message's first draw now waits on the fold's `Local` as the list does; the
  `unknown` page waits on the views module; the Typst list's compile time, since its state now
  crosses from the views module.
- **Scenes:** the message scenes with todos, the newest-navigation scene (#351), an unknown
  address, `typstview` and `typstbench`.
- **Unblocks:** no TypeScript page remains, so `frame` and the second keyed list leave the
  painting path.

### Stage 3: the shell's rules, once (the address, the bar, the keys, the header)

- **Status:** in progress. Landed: the header (`header.rs`: the bar and the More sheet over the desk's
  tabs, the live line), the stale banner (`stale.rs`, asked of the fold on screen, `Onscreen`'s
  `Banner` question), the unsent toast (`outbox.rs`, a step over the unsent set and the clock that
  answers its sentence and its next wake) and who `/api/me` says this tab is (`login.rs`). Gone from
  the tree: `shell/outbox.ts`, `app/login.ts`, and from `chrome.ts`, `stale.ts` and `nav.ts` every
  rule; what stays in them is the painter, the Retry act and the DOM. Also landed (the tiled layout's
  stage d, `docs/TILEDLAYOUT-PLAN-2026-11-22.md` §18): the address and the route grammar (`route.ts` is gone,
  `forwarded` is `Route::forwarded`, `address.ts` is the browser's history and the DOM), and the bar as the
  root's crumb row over `Route::destinations`. The bar still opens today's briefing, so §4.2's choice of
  `Route::Briefings` stays the owner's. Left in stage 3: the keymap (`keys.ts`) and the dock rule (`chat/aside.ts`).
- **Moved to Rust:** the desk parses and prints its own URL (`Application::Url` already has the
  shape), so `address.ts` hands the hash's text to the module and reads back a `Route` as data;
  the bar and the More sheet are the desk's view over `Route::destinations` (§4.2); the keymap
  and `g` table are the desk's, heard through the `Keys` subscription; the header, the stale
  banner and the unsent toast are the desk's view (`App.step`, `chrome.of`, `stale.of`,
  `outbox`); the dock rule of `chat/aside.ts` is `desk.rs`'s; `absorbs` and `folds` of
  `pages/table.ts` and the tiles' words are the desk's.
- **Deleted:** `shell/route.ts` (but `forwarded`, which moves with it to `route.rs`), most of
  `nav.ts`, `keys.ts`, `chrome.ts`, `stale.ts`, `outbox.ts`, `app/app.ts`'s step, `app/login.ts`,
  `chat/aside.ts`, `chat/inview.ts`, the tiles' words, and `hashes.json`'s TypeScript half.
- **Lines removed:** about 1,300. **Rust:** about 650.
- **Risk:** the first draw. Today the shell parses the address in TypeScript, and the views
  module is loaded when the first page mounts (`pages/program.ts`); after this stage the first
  parse waits on the module. The stage starts the module's load at the start, beside the first
  readings, and the scene below measures the capped first draw before and after. An older build's links keep working, because the grammar does not change.
- **Scenes:** the route laws (`app/pages/tests/laws/route.rs`), `keyboard`, `desktop`,
  `destinations`, the `bigstore` capped first draw.
- **Unblocks:** the framework's application host carries no route type of this application.

### Stage 4: the palette as a program

- **Status (2.1.343):** landed. `palette.rs` and `sheet.rs` hold the palette and the shortcuts sheet,
  `rank.rs` holds the ranker with its laws, and `shell/sheet.ts` paints the sheet. `shell/palette.ts`,
  `hits.ts`, `algebra/match.ts`, `view/overlay.ts`, `chat/conversations.ts` and `todo/todos.ts` are gone.
  `typst/edit.ts` keeps the worker's answers and the diagnostics' words; its machine is `editor.rs`.
  `keyboard.ts` keeps one case that opens the sheet. The laws: `rank.rs` holds `ranker.json`, the
  frozen answers of `match.ts` (over 300 cases, scores to the bit), and six properties, run once at
  20,000 cases; `sheet.rs` holds the sheet's step laws.
- **Moved to Rust:** the palette is a program of `app/pages` with a fuzzy subsequence ranker
  (`algebra/match.ts`'s rule, with its laws as properties), its mail and conversation hits as
  `Ask`s; the Typst editor's machine (`typst/edit.ts`'s `State` and `step`) is the editor part's
  program in `form.rs`, and TypeScript keeps the textarea, its worker and the two-second guard.
- **Deleted:** `shell/palette.ts`, `hits.ts`, `algebra/match.ts`, `view/overlay.ts`,
  `chat/conversations.ts`, the palette's part of `keyboard.ts`, `todo/todos.ts` (its
  `headline` was its last reader's), `edit.ts`'s machine.
- **Lines removed:** about 750. **Rust:** about 500.
- **Risk:** a keystroke's step in a list of a few hundred rows (the painter's 0.3 ms per
  keystroke was measured on Settings; this list is longer, so the scene times it).
- **Scenes:** the palette's scenes, a keystroke under the 0.67-core cap.
- **Unblocks:** no page is drawn by hand in TypeScript.

### Stage 5: the worker's logic in the core

- **Status (2.1.337):** in progress, one piece to a pull request. Landed: the reading session of `questions.ts` (`Session`, `Relist`, `seek`; the kept readings and the
  price memo were in `readings.rs` already), `written.ts` (#43),
  `local.ts`'s two filters (#45), the own-lines row's rules (#49), and this piece: the sync
  progress step (`app/wasm/src/progress.rs`, held by the worker as `Bars`), the left-out sentences and
  their causes (`left_out.rs`), and the live line's heads (`chrome.rs`, through the shell's
  `Heads` question). `keep.ts`, `register.of`, `rounds.ts`, `grouped.ts`, `days.ts` and
  `thirty.ts` are gone from the tree. Left in TypeScript: `heads.of` and `heads.same` (a sorted
  set, which crossing the boundary would cost more than it computes), `folds.ts`'s reuse test
  (`fits`, with its cache of promises), `questions.ts`'s memos of resource handles (`todosOf`, the
  inbox's `last`) and its lane scheduler (`listen`), the blocks'
  eviction (`rendered.ts`, `richkeep.ts`), `app/store.ts`'s replace-and-next rule, and the
  reference print in `chat/refs.ts`. The sentences are in `app/wasm` and `app/pages`, not all in
  `chrome.rs`: the worker builds the left-out words and loads only the core.
- **Moved to Rust (`app/wasm`, and the Prodrome where it is generic):** the reading session of
  `questions.ts` (the kept readings, the price memo, the re-fetch, the two row rules); the rounds
  and days of a window (`chat/rounds.ts`, `grouped.ts`, `days.ts`); thirty days
  (`todo/thirty.ts`, `curve.ofKnots`, `label`); `excluded.ts`'s join, `heads.ts`, `folds.ts`'s
  key, `keep.ts`'s budget, `progress.ts` and the sentences into `chrome.rs`; the own-lines row's
  join (§4.1), `written.ts`'s status table and dated-ahead rule (`writes.rs`, `receipt.rs`), and
  `chainsync.ts`'s `trusted` and `signaturesMade` (`app/wasm/src/chain.rs`); the reference and
  held-value grammars, sent to the parts as spans that `suzatary_base::reference::mentioned` and
  `suzatary_held` print; `inbox/onscreen.ts`'s title rule (`todoparts::headline`); the blocks'
  eviction and findings (`app/rendered.ts`, `richkeep.ts`, into `app/wasm/src/memo.rs` and
  `rendering.rs`); which fold replaces which on screen and when it next moves (`app/store.ts`,
  `due.ts` with `todos.ts`'s `datedNext`); `register.of`, which the core's fold already reads;
  `local.ts`'s two filters, into the Locals the core answers.
- **Deleted:** those files, or their logic halves, and `chat/refs.ts` but its print and link.
- **Lines removed:** about 2,200. **Rust:** about 1,100, since `conversation.rs`, `zone.rs`,
  `writes.rs` and `reference` hold much of it already.
- **Risk:** the worker's round trip: a conversation's first draw now gets its rounds from the
  core in the same message as its window, so it should not be slower, and the `openprof` bench
  says. The day's words (a weekday and a month) need English names in Rust, which `Intl` gave.
- **Stored format:** the own-lines row keeps its JSON shape `{records: [{literal, keys,
  answer}]}`; the core prints the same `answer` spelling. A row an older build joined wrongly is
  read and joined again by the core at its next keep, which is the fix.
- **Laws:** the row's join is commutative, associative and idempotent over generated answers
  (20,000 cases once, as AGENTS.md asks for a law over orders).
- **Scenes:** `lazylines`, `written`, `warmload`, the conversation scenes, `openprof`. The
  conversation vector of `web/test/vectors.test.ts` (and its fold vector, which reads
  `todos.ts`, when stage 4 deletes that file) is asked of the core through
  `wasm.test.ts` instead; the vectors stay as the box writes them, never regenerated.
- **Unblocks:** the Prodrome's device host is transport only (stage 6).

### Stage 6: the replica's machines sans-IO, and the hosts made generic

- **Done (2026-12-01 to 2026-12-08), in three pull requests:**
  1. *Core #6, "one pull machine for every store, with no IO".* `app/store/src/replica/pull.rs`
     is the pull machine, with the stores' one difference (`Shape`) as data. Its law, that a pull
     reaches a whole pull's heads over any division into pieces, ran at 20,000 cases (21.3 s in
     release; 512 are committed). `web/test/stored14.test.ts` runs the machine over a recorded
     version-14 device, so no version 15 was made. `web/src/prodrome/replicasync.ts` is the host
     that reports events and performs effects, and `linesync.ts` and `pieces.ts` ran on it.
  2. *Core #27, "the content fetch as a machine, and `prodrome/` as the device host".* This one
     finished the stage. `app/store/src/replica/fetch.rs` is the content fetch, and
     `app/store/tests/fetch.rs` holds its laws (20,000 cases once, 2.2 s; 512 committed).
     `content.ts` performs its effects: the TypeScript lane scheduler went (153 lines removed and
     131 added, from 323 to 301). `web/src/prodrome/` names no type of this application, and
     `web/src/stores/` holds the application's replica. Across `web/src`: 375 lines added and
     332 removed, with the move counted as renames.
  3. *Core #162.* The last item, `time.ms`, is cut, and `fold_until` reads an instant through
     the Prodrome's `parse_iso`: 77 lines removed and 43 added over `app/` and `web/`, of which
     the tests are 39 and 14.
  An earlier version of this note cut the stage into three pull requests, the second a new pull
  machine in the Prodrome. That cut was wrong: the machine existed since #6 and was adopted by
  #27.
- **Made generic (found at the start of this stage):** the painter, `drain.ts`, `host.ts` and the
  run and deliver modules are Prosopon's (`web/src/prosopon`, from the flake input) and name no
  Suzatary concept; each effect's verdict is generated (`VERDICTS`); `shell.ts` reads `site.ts`'s
  manifest; `http.ts` takes its headers, its status rules and its signing from the application's
  `Dialect`; `ui.ts`, the address's event and the caches take `site.manifest.name`
  (`web/test/names.test.ts` pins the stored names). The keys and databases that still spell
  `suzatary` (`wipe.ts`, `lease.ts`, `ownerzone.ts`, `pushtoken.ts`, the two databases) are this
  application's own device policies and stay.
- **Moved to Rust:** one pull machine for every store, `replicasync.ts`'s and
  `linesync.ts`'s (the copy of §3.2 goes), with `pieces.ts` and `content.ts`'s lane scheduler:
  events in (`Piece`, `Landed`, `Restored`, `Timer`), effects out (`Ask`, `Append`, `Compact`,
  `Wait`). It is generic over a store's schema and names no Suzatary type (AGENTS.md rule 11). It sits in
  `app/store` ("suzatary-store"), which is the store for any schema; its move to the Prodrome is
  not scheduled (§6, stage 7).
- **Made generic in TypeScript:** the painter takes its block door as a handler, so `rich.ts` and
  `/api/` leave it; each effect's verdict while hidden or leaving is declared on the effect in
  Rust and generated, so `drain.ts`'s two tables go; `program.ts` splits into the framework's host
  and this application's handlers, registered by name; `shell.ts` reads a manifest; `http.ts`
  takes its headers and its status rules from the app; `ui.ts`, the address's event and the
  caches take their prefix from the app, whose value stays `suzatary` so no stored key moves; the
  framework's contract is generated by `viewtree`'s own ts-rs, not by `app/pages`'s boundary test.
- **Lines removed:** about 900. **Rust:** about 700.
- **Risk:** the highest of the plan. A cold sync's time (`bigstore`, todo `coldsyncslow`), a
  refusal never retried (`phonereplica`), and the stored format: the machine writes the same
  IndexedDB keys and bytes as today, so no version 15 is made.
- **Laws:** a log written by today's engine is read by the machine and pulled to the same heads
  (a recorded version-14 store as the fixture, a stored-format test); the machine's pull is
  equal to a whole pull over any division into pieces (20,000 cases).
- **Scenes:** `bigstore`, `lazylines`, `written`, `wipe`, `silence`, `revalidate`.
- **Unblocks:** the split. After it, `web/src/painter` and the framework's host name no Suzatary
  concept, and `prodrome/` is the Prodrome's device host with this application's store list as
  data.

### Stage 7: the split

- **Done (core #154, 2026-12-08):** Prosopon is taken by revision, `2e6607365acde3cf31930fcf804f2a56d98de22b`,
  the same sha in `app/Cargo.toml` and `flake.nix`. This repository holds no byte of the framework.

The framework's repository takes, with their tests and laws:

- `app/viewtree` (with `dom.rs`, its laws, and its own ts-rs export) and `app/tiles`;
- the TypeScript of §5: `painter/painter.ts`, `files.ts`, `scroll.ts`, `run.ts`, `deliver.ts`,
  `mailbox.ts`, `soon.ts`; the host's `program.ts` (generic half), `subscribed.ts`, `drain.ts`;
  `desk.ts`, `address.ts`, `routelog.ts`; `http.ts` (generic half), `text.ts`, `wait.ts`,
  `stream.ts`, `clock.ts`, `keyboard.ts` (dispatch); `idb.ts`, `kv.ts`, `ui.ts`, `register.ts`;
  `boot.ts`, `loader.ts`, `worker.ts`, `shell.ts`, `newbuild.ts`, `sw.ts`; `lo.ts`, `reading.ts`,
  `once.ts`, `serial.ts`; and the tiles host, `tiles.ts`, `placing.ts`, `keep.ts`;
- the painter's laws in a browser (`web/e2e/painter.test.ts`), and the example app.

Suzatary takes it by revision, the same sha in `app/Cargo.toml` and `flake.nix`, as it takes the
Prodrome. The Prodrome's device host (`prodrome/`, about 2,500 lines) and `app/store` would move to the
Prodrome repository in a pull request of its own. **Not scheduled**: it is not part of stage 6 or
7, it is not on the roadmap, and no consumer is held up by it today.

### What stays this application's

About 7,800 lines: what class (a) holds beyond §5's modules and no stage deletes (`asked.ts`,
`beacon.ts`, `primed.ts`, `inflight.ts`, `bfcache.ts`, `perf.ts`, `theme.ts`, `toast.ts`,
`focus.ts`, `dom.ts`, `decoder.ts`, `source.ts`, `data.ts`, about 2,300), and class (b): `main.ts`'s wiring, the handlers of `program.ts`'s Suzatary arms and
`local.ts`'s Locals, `parts.ts` and its parts (`Pie`, `Rich`, `Prose`, `Editor`, `TypstView`,
`Curve`, `Mark`), `rich.ts` and `href.ts`, the Typst editor and view, the design system's marks,
`api.ts` and `storereads.ts`, and the device's policies (`wipe.ts`, `lease.ts`, `pushtoken.ts`,
`presence.ts`, `ownerzone.ts`, `device.ts`, `cache.ts`, `blocks.ts`, `rendered.ts`).

### The totals

| | Now | After stage 6 |
| --- | ---: | ---: |
| The framework's TypeScript | 4,687 in class (a), mixed with this application's | about 2,400, naming no Suzatary concept |
| The Prodrome's device host | 2,531, mixed with logic | about 2,500, transport only |
| This application's TypeScript | 5,573 in (b), and the rest of (a) | about 7,800 |
| Logic in TypeScript | 4,428 | about 0 |
| Dead or second copies | 2,434 | 0 |
| **`web/src` in all** | **19,703** | **about 12,700** |

If the device host later moves to the Prodrome (not scheduled), Suzatary's own `web/src` is about 7,800 lines. Of it,
the parts most worth a later look are the Typst editor and view (about 1,000 lines, with their
algebra) and `main.ts`'s wiring (381), which a host of the desk's subscriptions could shrink.

## 7. The order, and the first stage

Stages 1, 2 and 5's own-lines join can start now and in parallel. Stage 3 waits for stage 2,
since both change `main.ts`'s first draw (`frame.firstDrawn`). Stage 4 waits for stage 3's keymap. Stage 6
waits for stage 5, since the machines can only be sans-IO once their rules are the core's. Stage
7 waits for stage 6.

The recommended order is 1, 2, 3, 5, 4, 6, 7. Stage 5 goes before stage 4 because it fixes the
defect of §4.1 and removes the largest block of logic; the palette is the smallest gain and
changes no rule held twice.

**Do stage 1 first.** It removes about 700 lines and changes no behaviour, every later count is
smaller for it, and it is the only stage whose risk is none.

## 8. The plan read three ways

**Evan Czaplicki: the runtime is small, the program is the model, the update and the view.**
Today the device has more than one model: the desk's, and the TypeScript values `App`, `onscreen`
and `asked`, stepped by their own functions. After stage 3 the shell's state is the desk's
model, and after stage 5 the worker's TypeScript holds no rule. The hidden state that is left is
named: the painter's id map (a cache of the DOM), the host's handlers' promises (traffic), and
the replica's IndexedDB (the Prodrome's store).

**The maintainer who gives the framework to a stranger.** About 2,400 lines of TypeScript, each
of which touches a browser API, and a generated contract that comes from `viewtree` itself. A
stranger's types never cross into TypeScript: an answer is text, read in Rust. The tiles host is
a second package, and the replica is the Prodrome's.

**Alexis King: one owner per fact.** Stage 1 deletes the copies that nothing runs, stage 2 the
copies a part still runs, stage 3 the route grammar, the destinations and the keymap, and stage 5
the answer order, the reference grammar, the held-value grammar and the zone arithmetic. Each
pair of copies today is held together by a test at best (`hashes.json`) and at worst by nothing
(§4.1, §4.2).
