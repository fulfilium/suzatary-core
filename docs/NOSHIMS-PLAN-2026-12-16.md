Done: stages 1-5 landed; every 1.1 reader is gone except `TurnShape` `carries`, whose `None` also means a turn not split from a line (AGENTS.md known debt).

# Migrate old stored forms, then delete their readers

Roadmap task `noshims`, stage 1: this plan. It changes no code and runs no migration.

The owner's rule, already AGENTS.md §10 and the decision `movetonew`: when a stored form changes,
write a migration command, run it on the deployment, then delete the command, the reader of the
old form and the old objects. Recent pull requests kept readers instead (`Retired` acts, a
retired kind of conversation line). This plan lists those readers, chooses how to migrate a
hash-linked, signed store, says how the result is proven on a scratch copy, and orders the
stages that end with the readers deleted.

Known counts, from one live deployment's inbox (1763 object files): 86 hold an add or an update
with an old price form, and 5 hold an old client act. Every other count below is measured with
the commands of section 1.4, and stage 2's dry run prints all of them.

## How the roster would tackle it

- **Conal Elliott, what it means.** A store's reading is a function of its object set. A reader
  that exists only for old data is a part of that function whose domain the live data still
  reaches. A migration is a new object set `S'` with `read'(S') = read(S)` on everything a page,
  a verb or a model is shown, where `read'` is `read` without the old part. So the proof is an
  equality of readings, measured, and the deletion is the evidence that `read'` is total on `S'`.
  A name is a hash of bytes, so a migration must also say which names change; the fewer, the
  less it breaks (signatures, references, replicas: the reasons of the decision `forgetappends`).
- **Alexis King, the types.** After the last stage no type has a state "a form the box no longer
  reads": no `Retired` variant, no `Option` that is `None` only on old lines, no
  `#[serde(default)]` that exists for old bytes. The migration command is the last code that
  parses the old forms, and it is deleted with them.
- **Edward Kmett, one general piece.** One combinator, `rewrite(store, plan)`, in place. The plan
  says of each object one of three things: keep it, leave it out, or write its event again. An
  object is written again when the plan says so or when something it rests on changed name; an
  object that rests on a left one rests on what the left one rested on. Every other object keeps
  its bytes, its name and its signatures. Laws: the empty plan writes nothing; leaving an
  up-closed set renames nothing (the Prodrome's law 40 is the reading that follows); the order
  between two surviving objects is the order between their originals; an object written again
  only because its deps changed keeps its `event_id`. It names no Suzatary type, so it belongs in
  the Prodrome (section 2.4). It is the one-time migration that `movetonew` asks for, not a
  carry of two designs: after it runs, one reader is left.
- **Justin Le, composition.** `rewrite` takes data, not a closure that does everything: the plan
  (computed from the old reading by the current code), a map for an event written again (the
  schema's: for a line, its head's `carried`), and a signer (the box's keys). The inbox's
  migration and the lines' migration are one call each.
- **Evan Czaplicki, the architecture.** The tab already starts over when the box's answer does
  not extend the last one (the epoch, `app/signatures/src/epoch.rs`), and the box's door already
  refuses for good a write that rests on an object it does not hold (`Reason::MissingParent`,
  `app/api/src/sync.rs`). The page model gains nothing.
- **The Rust maintainers.** The deletion is compiler-led: remove a variant, follow every error,
  and add no `_ =>` arm on the way.

What would be deleted is section 1.1. The order of the work is section 4.

### What the person sees

The migration is not an action the person takes. The one action near it is the tap.

| State | What the person sees |
|---|---|
| Before | A retired card says "The box no longer makes this kind of change. Dismiss it." The owner dismisses each one before the live run, as today. |
| During the live run | What a deploy shows: the box is out of reach for a few minutes, and the app reads what it holds. |
| After, the tab reaches the box | The Inbox and the conversations fill again from the box (the epoch moved, so the tab fetches each store whole). The waiting cards and every conversation read the same; the settled list no longer holds the retired cards. |
| A tap made offline before the run, on any card that still stands | Sent and performed as usual: the card kept its name. |
| A dismissal made offline on a retired card that another device already dismissed | The tab spells it again over the new reading; the card is gone, so the phone refuses it with the box's sentence, "this proposal is not one the box holds", once, and never posts it. The card is gone either way. |
| A question typed offline in a conversation whose later lines were rewritten | Written again over the new lines and performed; the person sees "Sending…" until then and asks nothing twice. A reload before the tab meets the new epoch forgets it. |
| Just tapped, on its way, kept on the device, refused, done | As today for every tap: nothing here changes them. |

**Two simplicities.** Behavior: simpler. The person never again meets a card that can only be
dismissed, and the Inbox has one kind of card fewer. Nothing new is drawn: the two refusals above
are today's, and only a write made offline across the run can meet them. Code: simpler after
stage 5, which deletes two `Retired` acts, a `Shown` state, a wire variant, five line shapes, a
retired entry, the optional fields of section 1.1 and their arms. Stage 2 adds `rewrite` to the
Prodrome and one migration command here, and stage 5 deletes the command.

## 1. The readers that exist only for old data

### 1.1 Readers to delete

| Reader | File | Stored form it reads |
|---|---|---|
| `Act::Retired(Retired)`, the arm `"GoogleClient" \| "GoogleSignIn"`, `GOOGLE_CLIENT`, `GOOGLE_SIGN_IN` | `app/inbox/src/secretary/acts.rs:89`, `:316`, `:511`; `act_vocabulary.rs:76-77` | A card whose act is `GoogleClient(redirect)` or `GoogleSignIn(...)`, the Google sign-in that the box no longer offers (known: 5). |
| `changes::Act::Retired`, `priced`, `retired_cycle` | `app/inbox/src/secretary/changes.rs:82`, `:1012-1036`, `:1162-1198` | An `Add`, `AddFrom` or `Update` whose `priority` is `FlatPrice` or `DeadlinePrice` (known: 86); a `Reprice` whose `priority` is not `FlatPrice`. |
| `Shown::Retired` | `changes.rs:868-891` | Any card that holds such an act. |
| `Retired` (`SENTENCE`, `refusal`) | `app/inbox/src/secretary/retired.rs` | Both of the above. |
| `DEADLINE_PRICE` | `app/record/src/todo/price.rs:63`; its line in `act_vocabulary.rs:132`, in the pinned names of `app/record/src/record.rs:763`, and in `app/inbox/tests/acts.golden` lines 6 and 33 | `DeadlinePrice(...)` inside an old act. `FLAT_PRICE` stays: `Reprice` stores its level in it today. |
| `ProposedAct::Retired` and the TypeScript generated from it | `app/inbox/src/wire/inbox.rs:284` | The drawing of a retired card. |
| The arms over the two `Retired` acts | `need.rs:37`, `proposal.rs:100`, `proposer.rs:62`, `sending.rs:43`, `request.rs:116`, `card.rs:173` (and `fn retired`, `:215`) in `app/inbox/src/secretary/`; `app/topics/src/secretary/readings.rs:1000`, `:1206`; `app/topics/src/wire/topics.rs:642`; `app/pages/src/card.rs:687`; `app/pages/src/settings.rs:686`; `app/cards/src/secretary/noticed.rs:239`, `connections.rs:125`; `app/cards/src/settings/overview.rs:82`; `app/cli/src/commands/secretary.rs:584`, `:1045`; `app/server/src/secretary/routes.rs:675`, `:1369`; `app/secretary/src/secretary/verbs/propose_act.rs:146` | (arms) |
| The retired drawing's scene, shot and fixture | `web/e2e/inbox.test.ts:103`; the shot `inbox-retired` in `web/e2e/shots.test.ts`; `web/e2e/journeys.test.ts:233` (`"retired"` in `KINDS`); the `retired` conversation of `app/cli/tests/support/fixture.rs`; `app/inbox/tests/act_literal.rs:30-34`; the test `the_retired_google_acts_print_back_as_stored` in `acts.rs`; `app/stores/tests/operator_tap.rs:55`, `:111` | Tests and fixtures of the above. |
| `Entry::Retired` | `app/conversations/src/secretary/store/entry.rs:105`, and its arms in `said.rs:41`, `stored.rs:176`, `entry.rs:182/204/248`, `taint.rs:130`, `app/digest/src/secretary/digest_view.rs:281`, `digest_label.rs:88`, `app/lines/src/secretary/spoken.rs:115` | A line of retired bookkeeping. |
| `LineShape::{MemorySeen, Session, Kept, Unheard}`, `CodingShape::Unlinked`, `NotALine::Retired` | `app/lines/src/secretary/line_shape.rs:77-99`, `:148`, `:319`, `:501-513`; `line_event.rs:124` | Lines `MemorySeen(...)`, `Session(...)`, `Kept(...)`, `Unheard(...)`, and a `Coding` line whose session is `{"state":"fired",...}`. |
| Their test helpers | `app/lines/src/secretary/transcript.rs:1828`; `app/conversations/tests/held.rs` (`Step::Retired`); `app/secretary/tests/surface.rs:257`; `app/conversations/src/secretary/store/tests.rs:198`; `line_event.rs:1541-1604` | Tests of the above. |
| `#[serde(default)]` on `references` of `Turn::Person` and `Turn::Act` (AGENTS.md's "known debt" names this type by its old path, `capability::Turn`) | `app/conversations/src/secretary/model.rs:22`, `:47`; pinned by `app/conversations/tests/attachment.rs` | A turn written before `references` existed. The defaults that go with `skip_serializing_if` (`attachments`, `files`) are the current form, since an empty list is not printed, and they stay. Stage 2 names each place a `Turn` is still read from stored bytes. |
| `LineShape::Opened.kind: Option<Kind>` and `unkinded` | `line_shape.rs:37`, `:411`, `:441`; `app/lines/src/secretary/outline.rs:256`; the fixture `app/io-chains/tests/stores-unkinded/` and its test `stores.rs:904` | An `Opened` line written before the line stored its kind. |
| `None` in `TurnShape::Model.carries` and `TurnShape::Tool.carries`, and the readers that class such a turn | `app/conversations/src/secretary/turn_shape.rs:32`, `:43`; `taint.rs:72` (`turn`); `store/stored.rs:60`, `:83`; the test at `app/secretary/src/secretary/gate.rs:209` | A model or tool turn written before its carry was stored. `Model.carries` is also `None` on a turn not split from a line; that use is in memory, not stored, and stage 2 reads it before the field changes. |
| `Lacking::GoogleClient` (`google-client`) | `app/mail/src/mail/lacking.rs:17`, `:113`, `:151`; `app/inbox/src/secretary/fix.rs:41`, `:79` | A lack that only the retired Google sign-in produced, stored in a response's `Tried` and in lines. No code constructs it except the parser. |

### 1.2 Found by the same search, and not old-data readers

- `transcript::Retired` and `husks::retired` (`app/lines/src/secretary/`): the keys a store's
  lines retire. Current.
- `EntryState::Retired` (`app/record/src/entries.rs:86`, `app/inbox/src/secretary/diff.rs:135`):
  a note retired by `Noting::Retire`. Current.
- `Carried` (`app/memory/src/secretary/carried.rs`): the name of the object a line stands for,
  the digest's leaf. Current, and section 2 uses it.
- `ScrubbedUnder::Unversioned` (`app/lines/src/secretary/line_event.rs:602`): it states that a
  slot's words passed no versioned rule. On a husk the key is gone, so no migration can scrub
  those words again, and the form states a fact that stays true. It goes only if stage 2 counts
  no unversioned slot after the migration.
- `Reviewed.batch`, "an older batch's head" (`line_shape.rs:59`): a string that is a card's
  reference or an inbox object's name. Stage 2 counts the lines that hold a name of a removed
  object; the proof (section 3) checks that their reading does not change.

### 1.3 The stated exception: todo-chain events

AGENTS.md §10: "Old event objects on a todo chain are different: they are the history, and the
code reads them forever." Listed, not planned: the Prodrome's `Sealed` and `Woven` envelopes,
the ancestry bitset over every object of a legacy store (`prodrome_core::registers`),
`fpl::Prodrome::Legacy` (linking a legacy-rooted chain), and every shipped kind of the record.

### 1.4 How to count

On a scratch copy only: clone the data repository into a fresh directory (`mktemp -d`) and run
each command in that clone. The paths are the default `[secretary]` paths of the instance file
(`inbox` and `secretary/lines`); use the instance's own where it names others. Each object file
holds one print, so a count of files is a count of objects.

```sh
cd <scratch>/inbox/objects
# An add or an update with an old price (known: 86).
grep -lP "\b(Add|AddFrom|Update)\(todo='(?:[^'\\\\]|\\\\.)*'(?:, [a-z_]+=(?:'(?:[^'\\\\]|\\\\.)*'|None))*, priority=(?:FlatPrice|DeadlinePrice)\(" *.py | wc -l
# A reprice whose price is not FlatPrice.
grep -lP "\bReprice\(todo='(?:[^'\\\\]|\\\\.)*', priority=(?!FlatPrice\()" *.py | wc -l
# An old client act (known: 5).
grep -lE '\b(GoogleClient|GoogleSignIn)\(' *.py | wc -l
# A lack of the Google client.
grep -l "'google-client'" *.py | wc -l
# A root-signed snapshot, which a removal can take with it.
grep -l '^Snapshot(' *.py | wc -l

cd <scratch>/secretary/lines/objects
# Retired kinds of line.
grep -lE 'event=(MemorySeen|Session|Kept|Unheard)\(' *.py | wc -l
grep -lE 'event=Coding\(.*"state":"fired"' *.py | wc -l
# An opening with no kind.
grep -lE 'event=Opened\(.*kind=None' *.py | wc -l
# A model or tool turn with no carry.
grep -lE '"who":"(model|tool)"' *.py | xargs -r grep -L '"carries"' | wc -l
# A person or act turn with no references.
grep -lE '"who":"(person|act)"' *.py | xargs -r grep -L '"references"' | wc -l
```

The first two commands were checked against `app/inbox/tests/acts.golden`: they find its four
old adds and updates and its one old reprice, and none of its current acts. A grep is a count,
not a reading. Stage 2's dry run reads every object with the code and prints the same counts,
split into standing and settled cards, with the number of objects each step renames; where the
two disagree, the dry run is right and this file is mended.

## 2. How to migrate a hash-linked, signed store

Four facts decide it (Prodrome `SPEC.md` §3, and this repository's code):

- An object's name is the hash of its print, and a `Change`'s deps name its key's heads. A
  rewritten object has a new name, and so has every object that rests on it. In the inbox, deps
  stay within one proposal. In the lines, deps stay within one conversation.
- A signature is a detached `Signed(object, key, signature)` over the object's NAME. A renamed
  object loses every signature it had, and the box cannot sign again with a device's key. The
  root's signed `Snapshot` vouches for the unsigned objects beneath it (`Trust::predating`,
  `since_epoch`, `Provenance::Predates`): that is the existing way the box attests objects that
  no key proves.
- A store that holds a subset of a history reads the largest down-set it holds (SPEC law 40). So
  removing a set that nothing else rests on (an up-closed set) leaves a store that verifies, and
  renames nothing.
- A husk (a line whose words were erased) is stored under the name of its whole, and the whole's
  bytes are gone. A husk cannot be given a new name by printing it again.

### 2.1 Option (a): rewrite in place, renaming only what must change

`rewrite(store, plan)` under the store's lock, in the same genesis. What it touches:

- **Inbox.** Each retired card is settled first (section 2.3). Its history (the asking, its
  responses, its taps, their signatures) stays within the proposal, so the rest of the store does
  not move. The plan writes the asking again as a `Removed` event (section 2.3) and leaves the
  responses and taps out. The new `Removed` object gets a new name. The secretary or the box
  signed the asking, and the box holds both keys, so it signs the `Removed` object again with the
  same key. If a root-signed `Snapshot` rests on a removed object, the snapshot is renamed (its
  tips change) and the root signs it again; the root's key is the box's.
- **Lines.** A retired line is not up-closed: the later lines of its conversation rest on it.
  The plan leaves it out, and every later line of that conversation is written again, resting on
  what the retired line rested on. The optional fields of section 1.1 are filled on the lines
  that hold them, with what the reader computes today: an opening's kind by `unkinded`, a turn's
  carry by `taint::turn` and the "carries every turn before it" rule, a turn's missing
  `references` as empty.
  - A renamed line keeps the digest's leaf: its head says `carried = <identity>`, the name it
    stood for (`LineEvent::identity`: the line itself, or the object it was already carried
    from). So no summary is asked again.
  - A slot's seal binds the bare line, its head included (`line_event.rs:595`, `slot`). A line
    whose head changes has each kept slot sealed again under a fresh key, and the old key is
    destroyed after every holder is emptied, exactly as `suzatary secretary migrate-scrub
    --apply` does today.
  - A husk (its key already destroyed) is written again as a husk: the new whole holds filler
    in each dropped slot, under the same key name, and is husked before it is placed, so the
    whole never lands. A husk stands on its keeper's word (SPEC §3), and the box is the keeper of
    record of its lines.

What happens to:

- **Device signatures.** Inbox: none is lost. Only the askings of removed cards are renamed, and
  a box key signed each of them. Lines: a renamed line
  signed by a device loses its signature in the live store and stands on a new root-signed
  `Snapshot`, as an object written before signatures does today. The `Provenance::Predates`
  sentence changes from "written before signatures" to "attested by the box's root", which is
  true of both; no new variant. A renamed line signed by a key the box holds (the box's, the
  agent's) is signed again by that key. Every original signature stays verifiable in the data
  repository's history: check out the last data commit before the run, build the binary of the
  pin deployed then (`git worktree add <dir> <pin>`, then `nix build`), and run
  `suzatary verify` there. A renamed line names its original in `carried`, so a reader matches a
  live line to the signed one.
- **Phones that hold the old objects.** The box's answer no longer extends the last one, so its
  epoch moves (`Served::after`) and every replica starts over and fetches the store again. The
  door cannot tell an object a write rests on that is gone from one that has not arrived, so it
  answers `NotYetHeld` (`RefusalKind::Later`): left alone, the write waits for ever and holds back
  every later write of the store. So the tab decides, once the new epoch of a store is whole
  (`web/src/stores/storeset.ts`): it lets go of each write the box has not taken and writes it
  again over the new reading. A decision of the journal (the answer to a card, an ask) is spelled
  again from the journal. A question is sealed again from what the page asked, and an own record
  of a line the box took and the new epoch does not hold is let go (`HeldReplica::overtaken`), so
  the new line rests on a name the box holds. A decision whose card is gone is refused on the
  phone with the box's sentence, once, and never posted. An old object is never taken back.
- **Taps held on a device.** A tap on a card that still stands rests on that card's heads, which
  kept their names: it is spelled again over the new reading, posted and performed. An answer to a
  removed card (the owner dismisses each retired card before the run, so only a dismissal that
  another device made first can be left) is refused on the phone as above. A question typed
  offline in a conversation that is rewritten is written again and performed; it is held in the
  tab's memory, so a reload before the tab meets the new epoch forgets it, which the journal's
  answers do not (a departure that has a task of its own).

### 2.2 Option (b): a new store start that holds the current state

Write a new genesis for each store, write every object the current code reads again under it,
leave the old-form objects out, and delete the old store's files; the data repository's history
keeps them.

- **Device signatures.** Every owner-signed object is renamed, in both stores, and stands on the
  root's `Snapshot`. The originals verify in the data repository's history, as in (a).
- **Phones.** The box's answer names only the new genesis (`Said.geneses`). The replica forgets
  the old prodrome (`held.rs`, `forgotten`), and holds back its own writes of it (`writes.rs`,
  `standing`); `stranded()` counts them, and only the chains show that count today
  (`web/src/stores/sync.ts:108`).
- **Taps held on a device.** Every offline tap, on any card, is stranded, though its card still
  stands.
- **Identity.** A store is named by its genesis (the decision `storegenesis`): each store becomes
  a new store, and whatever names the old genesis must move with it.

### 2.3 The choice: (a)

Option (a), because it renames only what must change:

1. **The inbox renames only the removed cards.** The askings of the 89 settled retired cards are
   written again as `Removed`, and the rest of their histories leave. Every other card keeps its
   name, its signatures and the taps that phones hold for it.
2. **The lines rename only the conversations that hold an old form**, and in each only the lines
   after the first one. (b) renames every object of both stores.
3. **The store keeps its identity**, so nothing that names a genesis moves (`storegenesis`).
4. **Phones need no new code**: the epoch, the start-over and the final refusal exist today.
   (b) would strand every offline tap and need a new notice for the inbox.
5. **One combinator** does both stores, and does the next migration of any store.

The cost, stated plainly: after the lines run, the owner's lines in each rewritten conversation
are attested by the box's root, not proven by the owner's device keys, in the live store. They
stay proven by those keys in the data repository's history. No option keeps a renamed object
proven in the live store, because a signature covers a name. And the lines run renames objects,
which `forgetappends` records the owner does not want for a forget; this is not a forget, and
AGENTS.md §10 asks for the migration, but the owner says yes to the lines run (stage 4) knowing
the count of conversations and lines it renames, which the dry run prints.

**What is left out, and why it loses nothing a person reads.**

- **Inbox.** First, no retired card may be standing: the dry run counts them, and the owner
  dismisses each one in the Inbox. The run refuses to start while one stands, and while any card
  that stands names a removed proposal (a restore card, a fix). Then each proposal that holds an
  old-form act is settled, and its history leaves. Today such a card draws only one sentence.
  What its add or update did is on the todo chain, which does not move. No act is converted: an
  old price has no meaning in the current price types (`Price` is `Recur` or `Periodic`), and a
  converted act would claim a price the card never had.
- **A line that names a removed card.** The line keeps its words. The inbox keeps one fact of the
  card: a `Removed` event in place of its asking, with the same proposal id and no act. The
  inbox's fold collects these ids, and a line that names one reads as `Line::Removed`. It is not
  a lost card, so verify reports nothing, and it is not waiting, so the Inbox does not show it.
  A plain leave-out would make each such line look like damage (`Unheld::NotHeld`). The door
  takes no `Removed` from a tab: only the migration writes one.
  
  Why not `Provenance::Predates` or a new epoch: both say who stands behind an object that the
  store holds. Here the store does not hold the object, and the line that names it is new, since
  it is renamed. A rule that excuses a missing card would also excuse a card lost by damage. The
  `Removed` event says, in the store, that the card was removed on purpose.
- **Lines.** Each retired line leaves. No reader folds one into a conversation and no page draws
  one (the doc of `Entry::Retired`). A `Coding` line of an `Unlinked` session leaves too, since
  it reads as a retired line today.

### 2.4 The generic piece, and where it lives

`rewrite(store, plan, map, sign)` is generic over a schema: it names no Suzatary concept. It
belongs in the Prodrome, in the store crate beside `snapshot()` (`prodrome_store`), and runs under
the store's lock and records its heads and mark like every other write of the store. Stage 2a
opens it there, free of any Suzatary type, with its laws as tests over generated histories; they
are laws over sequences of writes, so they run once at 20,000 cases before they are called ready.
The husk rule (filler, then husk before placing) is part of it, since `Husking` is the
Prodrome's. The keys, the seals and the holders stay in Suzatary (the decision
`sealedwordsstay`): the lines' `map` re-seals through the code `migrate-scrub` already uses.

## 3. The proof on a scratch copy

All of it runs on a scratch clone of the data repository, with an instance file that points at
it, a `NOTMUCH_CONFIG` of its own, and no unit, timer or mail of the box. Output is counts and
digests only: no card text and no id of a real deployment.

1. **Before.** `suzatary verify` on the copy; record each store's findings (expected: 0). Run the
   dry run: it prints the counts of section 1.4, split into standing and settled, the objects
   each store would rename, and refuses to go on while a retired card stands.
2. **The readings before.** `suzatary secretary readings` prints one fingerprint of every
   reading of the conversations' stores (every conversation as the box reads it, the digest's
   census, the waiting count, the lines' skeleton and every line's content answer). Stage 2
   adds to it the settled cards by phase and the trust of each store, as counts and SHA-256
   digests.
3. **Run.** `--apply` on the copy.
4. **verify has 0 findings.** `suzatary verify` on the copy, and `suzatary verify --pins` for the
   chains, which do not move. A line that names a removed card reads as removed, because the
   inbox holds a `Removed` event in place of its asking (section 2.3).
5. **The readings a person reads are the same.** Every conversation as the box reads it
   (`lines`) and the waiting cards (`waiting`) are equal byte for byte. These readings move, and
   no person reads them:
   - `settled`: fewer by exactly the settled retired cards of step 1.
   - `skeleton` and `content`: they change by exactly the renamed objects of both stores.
   - `trust-inbox` and `trust-lines`: each class falls by the left-out objects of that class, and
     the falls add up to the "left out" count that the dry run prints for that store. Renamed
     objects keep their class, and no class grows.
   - `digest`: the census can move. A retired line is a leaf of the digest's tree. Every node
     above it is renamed, so its summary is orphaned and the compactor writes it again. The
     leaves of renamed lines keep their names, through `carried`. The digest is the secretary's
     memory; no page draws it.
6. **The old objects verify in history.** Check out the data commit before step 3 and the binary
   of the pin of step 1, and run `suzatary verify`: the same findings as step 1. Match ten
   renamed lines to their signed originals by `carried`.
7. **A phone with the old replica recovers and can tap.** A browser scene
   (`scripts/web-e2e.sh`) over two fixture worlds: the fixture stores before the rewrite, and
   the same stores after it. A tab syncs the first world, goes offline, taps one standing card,
   dismisses one retired card and asks one question in a conversation that the rewrite renames,
   then meets the second world. It must: start over and show the cards and conversations of the
   second world; perform the tap on the standing card; write the question again over the
   new lines, and the box performs it; show the dismissal as refused with the box's sentence,
   once; take a new tap and a new question, which the box performs (`web/e2e/rewritten.test.ts`). The second world is built with `rewrite` and a plan of the scene's own, not with the
   migration's plan, so the scene stays when the migration is deleted: it is the standing test of
   "a store rewritten under a replica".

## 4. The stages after this one

Each stage is its own pull request, as a series of commits (CLAUDE.md, "A change lands as a
series").

1. **Stage 2a, in the Prodrome: `rewrite`**, with its laws (section 2.4).
2. **Stage 2b, here: the migration command.** `suzatary migrate-stores` (dry run by default,
   `--apply` to write) for the inbox and the lines, the `Predates` sentence, the additions to
   `secretary readings`, and the phone scene of section 3.7. The command is the last code that
   parses the old forms.
3. **Stage 3: the scratch proof.** Section 3 on a fresh scratch copy of the live data, run by the
   maintainer on the box (the data is private). Its output, counts and digests only, goes in the
   pull request of stage 2b.
4. **Stage 4: the live run, with a backup.** The owner dismisses the standing retired cards and
   says yes to the lines run with the dry run's counts in front of them. Then, on the box: take
   the daily encrypted vault and a `git bundle` of the data repository; pause the timers and the
   mail watcher as the deploy does; run the deployed binary's `migrate-stores --apply`; run
   `prodrome record` and `verify`; commit the data tree; start the units. A rollback is a restore
   of the bundle and a restart of the server, since a live store is read by the mark of its last
   hold (`storemarks`). The inbox can run alone if the owner holds the lines run back.
5. **Stage 5: one pull request that deletes.** The migration command, every reader in section
   1.1, the retired drawing, its scene, its shot and its fixture conversation, and this plan's
   in-force line in `context.toml`. If a reader of 1.1 cannot be deleted because the code still
   needs it, the migration missed a form: that is a finding, and stage 4 runs again for it. The
   deletion is the proof.

## 5. The review rule

A pull request that changes a stored form brings its migration: the command, the scratch proof's
counts and digests, and the deletion of the old reader, in that pull request or in a named next
one of the same task. A variant, an `Option`, a `#[serde(default)]` or a reader whose only job
is to read old data is sent back. Recorded as the decision `migratestored`.

An automatic check, cheap enough to propose: the gate already keeps the stored vocabularies as
snapshots (`app/inbox/tests/acts.golden`, the stored names that `assert_pinned` pins,
`app/secretary/tests/mcp-surface.json`). A stored name that leaves one of those snapshots is a
form the live stores may still hold. A step could refuse a pull request whose diff removes a
line from one of those snapshot files unless the same pull request adds a migration command (a
file whose path holds `migrate`) or names the pull request that brought it in a `Migrated:` line
of the description. It would read only the diff of those snapshot files, the list of changed
paths and the description. It cannot see a reader kept beside a new form; the review rule covers
that case. It is not built in this stage.
