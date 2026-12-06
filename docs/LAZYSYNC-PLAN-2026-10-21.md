# LAZYSYNC — a store's skeleton eagerly, its content by hash on demand

*Status: OPEN for roadmap `lazysync`, in one part of stage 6 (§12 item 6, §19). Stages 1 to 5 (the
lines, the inbox and the chains) have landed, and stage 6 has deleted the chains' and the inbox's
whole pulls. `GET /api/stores/<store>/objects` stays, because the tab still calls it for the topics,
the topic aliases and the asks. Parents stay names: they are at most 39% of an answer (§19). What a new device's first load measures of them, and what
is left of the lines by need, is `docs/COLDSYNC-PLAN-2026-11-24.md`. `coreskeleton` (§16) is designed and built by
`docs/ONEOWNER-PLAN-2026-11-02.md` stage 3. Section numbers are kept because
other plans cite them.*

The owner's decision (2026-10): the tab syncs a small eager SKELETON of each
store (the DAG of object names and their headers) and fetches CONTENT on
demand, by hash. Content is immutable, so the box sends it to be kept for good
(HTTP `immutable`) and the tab keeps it in IndexedDB. The tab prefetches by
recency. Folds are memoised per node by one generic mechanism, the Prodrome's
memoised fold over a content-addressed tree (`prodrome_core::memo::fold`,
design §6.2), never by levels designed for one page.

## 1. Why

What a page reads first is small: a list (one title or one card per entry)
and a screenful of one thing. The rest of a store is needed only for structure
(which objects exist, what rests on what, which keys were erased), and
structure is a few hundred bytes per object, not kilobytes. A device should
fetch what it draws, not pull every store whole.

## 2. The skeleton

The skeleton of a store is, for every object the store holds, a NODE:

| field | what it is |
|---|---|
| `hash` | the object's name, the sha256 of its literal |
| `parents` | every object it rests on, its prodrome's genesis included, sorted (`prodrome_core::event::parents_of`) |
| `size` | the bytes of its literal as the store prints it (`Prodrome::sizes`), so content is asked for in bounded answers |
| `header` | what a fold reads of the object without its literal |

The header is a sum by what the object is. An object that carries no event (a
`Genesis`, a signature, a key) is `structure`, with its constructor. An
object carrying an event has the fields the store's folds key and order by:

- **lines** (landed): `conversation`, `at`, `kind` (the line shape's
  constructor), the line's step and writer, and `keys`, the name of the key of
  each slot of its words. A key is the mutable half and goes with the
  skeleton, which is never cached.
- **inbox** (stage 4): the proposal it is about and, for a response, its
  `Phase`. The inbox's state register is inflationary and read by phase, so
  the badge and the "Needs you" list read headers alone; a card's words are
  content.
- **chains** (stage 5): the todo, the event's constructor, `at` and the
  actor. A lifecycle (`Completed`, `Cancelled`, `Reopened`) and which
  `Authored` is a register's frontier are headers; the `Authored` record and a
  spec are content.

The skeleton answer carries what the objects answer carries beside its
objects: the store's heads, the genesis of every prodrome it serves and the
EPOCH (`suzatary_core::epoch`), read under the same lock and the same epoch
key, so one store has one epoch whichever route answered.

A skeleton is pulled exactly as objects are pulled: since heads, parents
first, in pieces (`routes::Cut`), each piece weighed by its nodes' bytes, with
`rest` saying how many objects are left. The pieces law of
`app/api/tests/pieces.rs` holds of it word for word: a piece joined to what
the tab holds holds everything it rests on, and the pieces asked one after
another are together the whole.

## 3. The routes

- **Skeleton**: `GET /api/stores/lines/skeleton?since=<heads>`
  (`routes::lines_skeleton`, `wire::SkeletonPayload`), `no-store`. The inbox's is
  `GET /api/stores/inbox/skeleton` (`routes::inbox_skeleton`,
  `InboxSkeleton`), answered under the key of the store's objects route. Stage 5
  adds one per chain, the same way: `skeleton_wire!` declares a store's node and
  payload from its header.
- **Content**: `GET /api/stores/<store>/content?hashes=<names>` and each
  chain's `…/content?hashes=` (`routes::content`, `wire::ContentPayload`).
  One to 64 names (`query::MOST_HASHES`), 64 hex digits each, ascending, none
  twice, so one set of objects has exactly one URL; the literals together at
  most a megabyte (`routes::MOST_CONTENT_BYTES`), one object answered whatever
  its size. The answer is the literals in the order asked, marked
  `immutable` (`reply::Immutable`, read by `reply::kept`; every other answer
  stays `no-store`). The lines' content is the exception: it is answered
  `no-store`, since a line is answered as its husk once its last key retires
  (`app/cli/src/commands/serve/stores.rs`).
- A hash the store does not hold refuses the whole question with a 404 naming
  the hashes, in the same words whether no store holds it or another store
  does: a store's content route reads that store and nothing else, so what a
  reader may read through it is what the store's whole pull would have given
  the same reader.
- An answer is a function of the hashes alone, which is what makes
  `immutable` true. A store that no longer holds an object refuses it from
  then on; a cache that kept it holds the right bytes for a name nothing reads
  any more (§7, garbage). A revoked device is answered with the wipe's
  `Clear-Site-Data: "cache"`.
- A GET, not a POST, because only a GET is cached by the browser; 64 names are
  about 4.2 KB of URL.

## 4. How the remaining pulls map onto it

Since ONEOWNER stages 3 and 4 (2.1.59, 2.1.64) the core's worker holds the
lines, the inbox and the topics as replicas (`app/core/src/replica/`), kept on
the device as the core's snapshot and frames (`replicalog.ts`). The lines'
replica holds skeleton nodes and the content store holds literals by name;
the inbox's and the topics' replicas still hold whole objects.

| today | after |
|---|---|
| `GET /api/stores/inbox/objects` (`storereads.objects`) | stage 4 (landed, §17): the inbox's skeleton pulled into its core replica, its cards' content fetched by name into the `content` store |
| `GET /api/<chain>/objects` (whole, `Cut::Whole`) | stage 5 (landed, §18): the same; the tab's own sealed objects stay whole (it wrote them, and they must be posted). The route is deleted in stage 6 (§19) |
| `stores.overtaken`, a reset on a later epoch | unchanged: the skeleton answer carries the epoch. Content rows are not reset: they are right for their names whatever the epoch, and go as garbage (§7) |

What a page asks of a store is unchanged. What changes is what a reading may
answer: one whose content is not all on the device answers `Fetching` (the
worker's `NotHere`) with what it waits for, never a reading of part of it (§5).

## 5. Consistency: a state the box could have sent

A device holding part of a store's content must always hold a state the box
could have sent. The state is a pair: the skeleton `S`, and the content `C`,
a set of literals each keyed by its name.

- `S` is built as a replica is: pieces each closed under ancestry joined to
  what is held, within one epoch, a later epoch resetting it. So `S` is always
  a down-set of the box's objects as the box served them in its latest epoch.
- Every literal in `C` is checked against its name on arrival (the tab
  rehashes), so `C` holds the box's bytes for those names and nothing else.
- The pair `(S, C ∩ S)` is a projection of `(S, all literals of S)`, which is
  what the box's whole pull at that point would have sent. Content outside `S`
  is garbage, not data.

The danger is a READING of a projection: a fold over a down-set with holes is
not a reading of any state the box was ever in. So a reading is total or
absent: a fold at a node needs the content of every node below it whose
content its algebra reads, and answers `Fetching(names)` until it has them. A
header-only fold (the list's order, the badge) reads headers alone and is
total on `S`. The law, over random stores and random subsets of fetched
content: every reading a tab answers equals the reading of the whole pull at
the same skeleton, or is `Fetching`.

Two tabs share the device's rows: the skeleton is joined (a semilattice), and
the content store only gains entries whose value is fixed by their key, so its
join is a union that cannot conflict.

## 6. The memoised fold

ONE mechanism: `prodrome_core::memo::fold`, whose cache key is the algebra's
name and a node's content name (`memo::Key`), with `memo::balance` giving any
long sequence a balanced shape, run in the core's worker. The lines are read
this way (`secretary::held_lines`, 2.1.17); a store moved by stages 4 and 5 is
read the same way, its tree built from its skeleton, never designed per page.
A new object renames only the chunks on the path to its leaf; a merge renames
the chunks from the fork on, and no others.

## 7. Prefetch, garbage and eviction

Built for the lines in stage 3 (§15: `keep.budget`, `keep.plan`). The rules a
moved store keeps:

- **Garbage**: a content row no node of the held skeleton names is dropped by
  the purge after a landing. An erased key is purged as today; its literal is
  ciphertext whose key is gone and goes only when its node does.
- **Eviction**: content of a node the skeleton still names may be evicted
  under the budget; it is fetched again by name. Eviction changes whether a
  reading can be made, never what it says.

## 8. Offline

Offline is `(S, C)` with no fetch: a list draws from headers and held
content; an entry whose content is not held says it is not on this device
yet, with the count, never an empty reading.

## 10. The box's cost

A content request reads each object it names from that object's own file,
its bytes checked against its name (`Prodrome::literals`), and nothing else of
the store. The tab keeps at most four content answers out over HTTP/2 and one
over HTTP/1.1, where a browser opens at most six connections to a host and a
page already holds three for streams.

## 11. What a device holding today's replica sees

- **After stage 4** (the inbox): the replica's form moves and the inbox is
  pulled once more as a skeleton. The tab writes inbox objects too, so the
  upgrade keeps stage 5's rule below (`docs/LOCALWRITES-PLAN-2026-11-01.md`
  §5.5): post first, drop the old form only once nothing in it is unsent.
- **After stage 5** (the chains): a chain's replica holds the tab's own sealed
  acts, which must not be lost, so the upgrade does not drop anything the box
  has not taken: it posts first (the exchange already pushes before it pulls)
  and drops the old form only once nothing in it is unsent; a refused object
  is carried, named, as today. A device offline at the upgrade does not read its
  old replica: the old copy is kept aside, whole, and the chain is read after
  the first pull, once the writes are carried (§18).
- **After stage 6** (deletion): a page that still calls `GET /api/<chain>/objects`
  or `GET /api/stores/inbox/objects` is a page of before stage 5 or stage 4.
  Its pull is refused, so it stops reading until it reloads. It loses no act:
  its sealed writes stay in its replica, and the reload's upgrade carries them
  (§11, stages 4 and 5). The page from stage 5 on pulls no route that stage 6
  deleted.

## 12. The stages

Each stage is one PR, a series of commits, each buildable and tested.

1. Stage 1 (the box's side): landed in 2.1.1.
2. Stage 2 (the lines in the tab): landed in 2.1.11, with the sync bar in
   bytes; the memoised fold landed in 2.1.17.
3. Stage 3 (prefetch, eviction, offline): landed in 2.1.23.
4. Stage 4 (the inbox): landed (§17). Its skeleton (§2's inbox header), its content by name, and
   the stage-2 port onto its core replica, with §5's law over the inbox and
   §11's upgrade.
5. Stage 5 (the chains): landed (§18). Their skeleton, the content of every register's
   frontier fetched first, and the upgrade of §11 that never drops an unsent act.
6. **Deletion and compaction.** Landed in part (§19). The chains' whole pull and
   the inbox's are deleted with their tests. `GET /api/stores/<store>/objects`
   stays for the topics, the topic aliases and the asks, which the tab still
   pulls whole, so item 6 is done when those stores move to a skeleton or the
   route is the last one left. Parents are not sent as indices: the
   measurement shows names are at most 39% of an answer.

## 14. Stage 2 as built

Landed in 2.1.11. A purge fetches the content of the conversations whose
lines name the keys it owes before it opens them, and keeps the keys owed if
that fetch fails.

## 15. Stage 3 as built

Landed in 2.1.23. The budget (`keep.budget`) is a tenth of the origin's quota,
at most 256 MiB, 64 MiB where the browser gives none. The plan (`keep.plan`)
is the newest conversations, each whole with what its lines rest on, up to the
first that does not fit; a part of a conversation reads nothing, so the plan
never holds one. Prefetch sends one answer at a time, only while no other
content answer is out and the page is shown, and stops at the first failure
until the next landing. A skeleton node's `size` is the store's own print, so
a batch sized within the bound is always answered.

## 16. A warm load from a snapshot (`warmsnapshot`, 2.2)

Landed in 2.1.43. Its next stage, `coreskeleton` (the core alone holds the
lines' skeleton, so a warm load reads no node row), is designed in
`docs/ONEOWNER-PLAN-2026-11-02.md` stage 3 and landed as 3a in 2.1.59, 3b in
2.1.63 and 3c (the wake and the compaction lock) in 2.1.76. What remains of `coreskeleton` is its measured target
(capped `bigstore` warm first draw under 2.5 s, the stream answered under 1 s
from asked), which that plan's stage 3 records.

## 17. Stage 4 as built

The inbox's header (`InboxHeader`) is `Structure { kind }`, `Asked { proposal }` or
`Responded { proposal, phase }`. The core holds the skeleton (`suzatary_skeleton::replica`: `Skeleton`, `Skeletal` and
`Header`, which any store's header instantiates) and the literals by name
(`suzatary_skeleton::prints`: `Prints`). `skeleton_wire!`, which declares a store's node and
payload from its header, lives in `suzatary_skeleton::wire`. A reading of the inbox (`InboxReplica::standing`) is every
object a fold reads, or `Fetching` the nodes whose literals are not held; a signature
asserts nothing a fold reads, so its node needs no literal. `InboxReplica::open` reads
which proposals wait on the owner from headers alone, and fixes the order of the fetch:
their objects first. Every reading of the inbox lists every proposal, so it waits for
every literal; a reading of the open proposals alone is the next narrowing.

The device's content rows belong to every store that keeps content (`content.Owner`).
One sweep drops the rows no owner keeps, and runs only once every owner has heard the
box, so a store not yet restored never has its rows dropped.

The inbox's snapshot is form 3. A device's earlier copy (form 2, whole objects) reads as
another build's, and is kept aside, never dropped (`OwnWrites`): the tab writes no inbox
object yet, but the taps of `LOCALTAPS-PLAN` will, and a write kept in the earlier form
must not be lost to the change. The inbox is then pulled as a skeleton from nothing.
`GET /api/stores/inbox/objects` stayed until stage 6 (§19): the box's own tests read the inbox
through it, and no tab did.

## 18. Stage 5 as built

A chain's header (`ChainHeader`, `suzatary_signatures::chain_skeleton`) is `Structure { kind }`,
`Defined`, or `Todo { todo, at, actor, wrote }`, where `wrote` is `Created`, `Completed`,
`Cancelled`, `Reopened`, `Tended`, `SpecRevised` or `Authored { pricing }`. The registers an event
writes (state, spec, content) are a function of `wrote`, so a register's frontier is read from
headers alone (`suzatary_skeleton::reading::above`). `GET /api/<chain>/skeleton` answers
`ChainSkeleton`, which carries the chain's `untrusted` and `root` beside its nodes; it shares one
function with the inbox's route (`routes::skeleton_piece`). The chain's content route is the one
that already existed.

The Prodrome's replica is made of whole objects, and it leaves out what rests on an object it lacks,
so a fold of a chain reads every object, signatures included. A reading is
`suzatary_skeleton::reading::Standing`: `Whole` with every literal, or `Fetching` the nodes whose
literal is not held. The law of §5 over generated chains and random subsets of held content is
`app/stores/tests/chain_skeleton.rs`. What narrows is the order of the fetch: structure and each
register's frontier first (`lacking_first`), then the writes a later write superseded. A reading
made from the frontier stamps alone is a change of the Prodrome, and the next narrowing.

The worker waits where a reading needs literals (`chainsync.readable`), and where the box cannot be
asked it says how many objects of the chain are not on the device yet. A chain whose literals are
not all held is held in the chain set as a failure. The tab's own writes stay whole beside the
skeleton (`Objects<N>`, whose rows are a whole object or a skeleton node).

The stored form of a chain is new (form 4). A device's copy of form 2 is kept aside whole
(`OwnWrites`). `chainsync.upgrade` reads it with `EarlierChain`, carries every write with the box's
answer to it into the chain (`Chain.carry`), kept on the device first, and lets the copy go once
none of the carried names waits to be posted. A refused write is held, named, as before. The old
rows are not read: the chain is pulled from nothing, so a device offline at the upgrade reads the
chain only after its first pull. The one fetch loop (`content.until`) serves the lines, the inbox
and the chains. `GET /api/<chain>/objects` stayed until stage 6 (§19); its callers were the box's own tests and
browser scenes, and no tab and no APK called it.

## 19. Stage 6 as built

Deleted: `GET /api/<chain>/objects` and `GET /api/objects` (`chain::objects`, `routes::objects_since`),
the inbox's arm of `GET /api/stores/<store>/objects` (answered 404 with the skeleton's address, as the
lines' is), and the two fields only the chain's whole answer filled, `untrusted` and `root` of
`ObjectsPayload`. A chain's policy now reaches the tab by its skeleton alone. `ObjectsPayload` is no
route's answer any more: it is the part of `StorePayload` that names the objects.

Stays: `GET /api/stores/<store>/objects` for `topics`, `topic-aliases` and `asks`, which
`storeset.ts` (`objectStore`) pulls through `storereads.objectsText`, and its generic function
`routes::store_objects_since`, which the pull laws of `app/api/tests/frontiers.rs` and
`pieces.rs` run over the lines' store as any store. `Cut::Whole` stays as the tests' "no cut" of
the skeleton routes. `StorePayload.keys` and `.erased` are always empty since the lines left this
route, and nothing reads them: the next deletion, about 12 lines across `wire.rs`, `routes.rs`, the
vectors and three web tests.

`Skeleton<H>` (the inbox's replica, `suzatary_skeleton::replica`, 125 lines with its snapshot form 3 and
frames) stays and is not made an `Objects<Skeletal<H>>`. That type carries what the inbox does not
have, its own writes and the policy heard, and prints form 4, so a device's inbox snapshot would need
a new form and an upgrade of its own. The tab writes no inbox object yet. When the taps of
`LOCALTAPS-PLAN` do, the inbox becomes an `Objects<Skeletal<InboxHeader>>` in that stage, and
`Skeleton<H>` goes with it.

The box's tests that read the inbox and the chains through the whole route read them as a tab does:
`common::fetched` pulls a store's skeleton piece after piece, then asks its content by name, and
`common::pulled` and `common::chains_read` are made of it. The test of `since` (a frontier, an
unknown one, a receipt's frontier) runs over `GET /api/skeleton`. The three browser scenes that read the
chain's objects from the page read its skeleton and content (`CHAIN_LITERALS` in `harness.ts`).

**Measurement: parents are not sent as indices.** On the lines server's generated store of
`scripts/web-e2e.sh` (13000 lines, 100 conversations, 400 proposals, 600 todos), the bytes of every
`"parents":[…]` array of each store's whole pull, over the bytes of its answers, as the box prints them:

| answer | pieces | nodes | bytes | parent arrays | share |
|---|---|---|---|---|---|
| lines | 7 | 14903 | 8653594 | 2153968 | 24.9% |
| inbox | 1 | 761 | 245245 | 83412 | 34.0% |
| chain `life` | 1 | 1961 | 723284 | 283810 | 39.2% |

No answer has names over half its bytes, so the rule of item 6 does not apply. On the wire the box
compresses with brotli at its fastest level; the same arrays are 5.8% of the lines' compressed bytes, 5.0%
of the inbox's and 24.3% of the chain's, since a parent repeats a name that the node list already holds.
An index would save at most that, once per cold pull.
