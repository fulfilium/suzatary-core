# The pages' decoders without a serde derive per type (2026-11-28)

Status: open. Roadmap `wirecodec`. Section 5 gives the stages, and each stage is one pull
request.

The views module (`views_bg.wasm`) runs the pages on the page's thread. Every answer reaches a
page as bytes of JSON (`runtime::Answer::Done`), and the page reads them through one door,
`runtime::answered`, which calls `serde_json::from_str::<T>`. The task says: "The pages decode
the wire without a serde derive per type, so the views module is about 300 KB brotli." This
note measures what the decoding costs today, compares four designs with prototypes, and
recommends one.

This note does not reopen `docs/PAGETHREAD-PLAN-2026-11-22.md`. The two modules stay two, and
the views stay on the page's thread. That plan's stage 2 makes every answer bytes, and this
note replaces the decoders behind that one door.

## 1. The answers

- **What the views module holds.** The shipped module is 4,124,081 bytes, 735,410 bytes after
  brotli. Code that decodes JSON is 1,880,283 bytes of it, 45.5%. Most of that code is serde's
  derived `Deserialize`, instantiated at 275 types. 58% of the derived code is serde's second
  copy of each type's visitor over its buffered `Content`, which every internally tagged sum
  (`#[serde(tag = …)]`) and every `flatten` makes. After brotli, the decode code is 195,480 bytes
  of the code's 614,429, 26.6% of the module.
- **The task's figure is out of reach.** No decoder can bring the module to about 300 KB
  brotli. If every byte of decode code were deleted, the module would be about 540 KB
  brotli. In raw bytes it would be about 2.24 MB, which is less than half of 4.12 MB, but a
  phone downloads the brotli bytes.
- **The best design measured saves about 1.5 MB raw (37%) and about 110 KB brotli (15%),
  estimated.** The module would be about 2.6 MB raw and about 625 KB brotli. This is design (a)
  in its tape form, described in section 4.1. Each of its readers costs 15% of serde's raw
  bytes and 35% of serde's brotli bytes for the same type, measured. The module figures above
  apply those two ratios to the module's measured split, so they are estimates.
- **It is faster than serde, not slower.** On the largest answer a page receives (the stream,
  874 KB), at a CPU throttle of 4 the tape reader takes 27 ms where serde takes 41 ms. The first
  call, which includes V8's compile of the code that the call runs, takes 66 ms where serde's
  takes 116 ms.
- **The recommendation is (a), the tape form.** One non-generic pass checks the JSON and
  writes a tape of byte spans. A small derived reader per type then walks the tape by the type's
  field table. The wire, the box's routes and what a device stores do not change. The type's
  declaration and its `#[serde(…)]` attributes stay the one source of its shape. Serde still
  prints every answer on the box, and the new derive reads what serde prints.
- **The other designs.** (b) adds about 54 ms of JavaScript for the turns message at a throttle
  of 4, which is more than the decode it removes. (c) cannot reach the saving without a change of
  the wire: serde over a `Value`, serde-lite, miniserde and nanoserde each fail on size, speed
  or the wire's shapes. (d) is the smallest and the fastest reader. It needs a binary writer in
  the box, in the worker's core and in the page's own JavaScript, and a second form of every
  read route. Section 4 gives each design's figures.

## 2. What the views module holds today

### 2.1 By cause

Measured on the release build that `.#suzatary-views-wasm` ships, at origin/master
`743f1879`. For the split, the same crate was built with names kept (section 6), and that
build differs from the shipped one by 4,933 bytes. A row's brotli figure is its functions'
bodies compressed alone. "Marginal" is the code section with and without the row, compressed
as one.

| Cause | Raw bytes | Share | Functions | Brotli, alone |
|---|---|---|---|---|
| serde's derived `Deserialize`, at our types | 1,492,981 | 36.2% | 1,829 | 157,497 |
| The envelopes' decode, inlined into the `*_input`, `*_reply` and `*_new` exports | 306,249 | 7.4% | 55 | 29,490 |
| serde's `Deserialize` of library types (`Value`, `String`, numbers) | 62,489 | 1.5% | 210 | 16,675 |
| serde_json's parser and serde's runtime, outside a type's visitor | 18,564 | 0.4% | 77 | 6,882 |
| **All decode code** | **1,880,283** | **45.5%** | | **195,480 marginal** |
| The pages' own logic (`suzatary_pages`) | 609,315 | 14.8% | 413 | 169,121 |
| `core`, `alloc`, `std`, the allocator | 584,173 | 14.1% | 1,758 | |
| The view tree, the diff and the runtime (`viewtree`, `tiles`) | 484,510 | 11.7% | 376 | 84,815 |
| Data segments (strings and tables) | 302,589 | 7.3% | | |
| The other exports' shims (`effects`, `subs`, `event`, …) | 97,242 | 2.4% | 101 | 7,375 |
| serde's derived `Serialize` (effects, subscriptions) | 67,853 | 1.6% | 112 | 11,959 |
| `chrono` | 40,815 | 1.0% | 72 | |
| Other Suzatary crates' own code | 30,485 | 0.7% | 41 | 9,679 |
| The Prodrome crates | 1,732 | 0.0% | 6 | 811 |
| The rest | 30,026 | 0.7% | 346 | |
| Total, code and data | 4,129,023 | | | |

The module was 3,725,717 bytes and 658,874 brotli in the local build that
`docs/PAGETHREAD-PLAN-2026-11-22.md` measured six days earlier.

### 2.2 The derived decode, by the deserializer it is instantiated over

| Instantiated over | Raw bytes | Functions |
|---|---|---|
| serde's buffered `Content`: internally tagged sums, and the types inside them | 861,370 | 773 |
| serde_json's text reader (`from_str`) | 456,285 | 315 |
| The derived visitors' bodies, at no named deserializer | 118,208 | 869 |
| serde_json's `Value` (`from_value`, the envelopes) | 61,985 | 75 |
| `flatten` (`FlatMapDeserializer`) | 57,584 | 6 |

A type inside an internally tagged sum is instantiated over `Content` as well as over the text
reader. 162 of the 275 types have a `Content` copy, 829,375 bytes in all.

### 2.3 The types

The module holds derived decode code for **275 types**: 124 of the pages' own and 151 of the
wire crates. Of the pages' own, about 61 are answers that a page defines (such as
`conversation::Grouped`), about 36 are asks and holds that the page wrote and the host hands
back, and about 27 are flags, inputs and their parts. These three counts sort the types by their
names, so they are approximate.

| Crate | Types | Raw bytes |
|---|---|---|
| `suzatary_pages` | 124 | 543,910 |
| `suzatary_inbox` | 24 | 403,628 |
| `suzatary_topics` | 37 | 245,928 |
| `suzatary_todo` | 17 | 86,771 |
| `suzatary_api` | 23 | 56,619 |
| 14 other crates | 50 | 156,125 |

The ten costliest types, all their instantiations together, are 361,876 bytes:

| Type | Raw bytes | Of it over `Content` |
|---|---|---|
| `suzatary_inbox::wire::inbox::ProposedAct` | 143,321 | 124,800 |
| `suzatary_inbox::wire::inbox::ObjectAct` | 33,647 | 5,988 (and 25,258 over `flatten`) |
| `suzatary_pages::runtime::Act` | 30,436 | 4,078 |
| `suzatary_inbox::wire::inbox::CodingSession` | 24,762 | 20,002 |
| `suzatary_connect::connect::standing::Standing` | 24,677 | 3,660 |
| `suzatary_inbox::wire::inbox::FileFrom` | 23,086 | 19,189 |
| `suzatary_inbox::wire::inbox::Card` | 21,468 | 9,951 |
| `suzatary_pages::todos::Ask` | 21,196 | 19,946 |
| `suzatary_inbox::wire::inbox::Asker` | 19,851 | 16,067 |
| `suzatary_topics::wire::topics::Speaker` | 19,432 | 2,844 (and 14,929 over `flatten`) |

`ProposedAct` is one sum of 29 arms, tagged by `kind`. Serde reads it by buffering the object
into `Content` and then deserializing the chosen arm from that buffer, so each arm's fields
are read by a second, generic copy of the code.

### 2.4 What the wire types ask of a decoder

Across the source of the crates that the views module links, the types use these serde
attributes: `default` 66 times, `try_from` 49, `deny_unknown_fields` 30, `skip_serializing_if`
11, `with` 8, `transparent` 5, `untagged` 4, `from` 4 and `skip` 4. The same crates hold 30
hand-written `Deserialize` impls. Of the `try_from` uses, 38 read a `String` into a smart
constructor, such as `Reference`, which a page must keep. A new decoder must honour each of
these, or the type must say its shape another way.

## 3. What a decode costs today, in time

The figures come from the prototypes of section 4, because a page's decode cannot be timed
alone inside the views module. Serde's row uses the same derive and the same attributes as the
real types, and section 6.3 says how the mirrors were checked against them.

The four messages are the web vectors' real samples of each type, with one sample for each arm
of every sum the type holds, repeated to the sizes that the bigstore fixture's first page
receives (`docs/PAGETHREAD-PLAN-2026-11-22.md` section 4.3):

- **stream**: one `Dressed<Grouped>`, its conversation payload flattened, 4,197 turns, 873,957
  bytes. This stands for one `Stream` answer (2.38 MB in three answers cold).
- **turns**: 4,197 `TurnRow`s, 800,026 bytes.
- **entries**: 462 `Entry`s, 505,159 bytes. This stands for the `List` answer (505 KB).
- **acts**: 1,452 `ProposedAct`s, 280,110 bytes. This stands for the `Proposals` answer
  (277 KB).

At a CPU throttle of 4, serde's decode takes 41 ms for the stream, 36 ms for the turns, 19 ms
for the entries and 16 ms for the acts. The first call to each takes 116, 95, 46 and 61 ms. At 1x
the figures are 9, 7, 3 and 4 ms, and the first calls take 31, 26, 8 and 12 ms. Each figure is
the median of three runs in separate browsers, and each run is the median of 15 calls after
three calls to warm the code. One run differed from another by up to a third on this machine.

## 4. The designs

Each design was built as the views module is built: `opt-level = "s"`, one codegen unit, LTO,
`panic = "abort"`, then `wasm-bindgen` 0.2.127 and `wasm-opt -Os` with the flake's features. The
prototype decodes three real wire types of different shapes, `TurnRow`, `Entry` and
`ProposedAct`, and section 6.3 describes it.

**The per-type cost.** A design's cost per type is the module with all three types less the
module with `TurnRow` and `Entry` alone: the `ProposedAct` family's code. This leaves out each
design's fixed parts (a parser, a float reader), which the views module holds once.

| Design | `ProposedAct` family, raw | Brotli | Share of serde's, raw / brotli |
|---|---|---|---|
| Serde over the text (today) | 263,195 | 21,959 | 100% / 100% |
| (c) serde over a `Value` | 261,995 | 21,535 | 100% / 98% |
| (c) serde, the wire changed: sums externally tagged, nothing flattened | 159,625 | 20,142 | 61% / 92% |
| (c) serde-lite over its own tree | 44,604 | 7,923 | 17% / 36% |
| (a) a table reader over a `serde_json::Value` | 39,418 | 7,747 | 15% / 35% |
| (a) a tape reader over byte spans | 40,714 | 7,779 | 15% / 35% |
| (b), (d) a compact binary reader | 25,405 | 4,704 | 10% / 21% |
| (d) serde over postcard, the wire changed as above | 25,192 | 4,158 | 10% / 19% |

**The whole prototype module**, three types and a JSON parser into a tree, raw bytes / brotli:
serde over the text 518,874 / 89,918; (a) over a `Value` 138,984 / 43,065; (a) tape 200,152 /
71,970; compact 97,416 / 31,338; serde-lite 145,545 / 44,675. The module with no type and only
the parser into a `Value` is 39,834 / 16,418. The tape's module holds its own float reader and
`f64` formatting (14,150 bytes), which the views module already holds.

**Time**, CPU throttle 4, median ms, warm (first call in brackets). Runs A and B were separate
sets of runs on the same machine, so compare rows within one set.

| Design | stream (B) | turns (B) | entries (B) | acts (B) |
|---|---|---|---|---|
| Serde over the text (today) | 41.1 (116) | 36.0 (95) | 19.2 (46) | 16.2 (61) |
| (a) table over a `Value` | 61.2 (138) | 60.5 (103) | 34.0 (47) | 18.0 (27) |
| (a) tape | 27.3 (66) | 27.1 (62) | 16.9 (25) | 10.9 (20) |
| (b), (d) compact | 8.2 (28) | 6.2 (33) | 6.8 (14) | 3.6 (8) |

| Design | turns (A) | entries (A) | acts (A) |
|---|---|---|---|
| Serde over the text (today) | 29.2 (135) | 12.2 (31) | 13.9 (73) |
| (c) serde over a `Value` | 74.8 (153) | 40.7 (61) | 27.2 (86) |
| (c) serde-lite | 94.0 (144) | 40.3 (59) | 23.8 (44) |
| (c) serde, the wire changed | 28.2 (79) | 18.1 (50) | 12.0 (38) |
| (d) serde over postcard, the wire changed | 6.5 (27) | 7.5 (19) | 2.2 (8) |
| (b) the page's `JSON.parse` | 12.8 | 5.3 | 2.8 |
| (b) the page's check and write of the compact form | 40.7 | 31.5 | 14.0 |

### 4.1 (a) One table-driven decoder

Each type gets a derived reader. The reader names the type's fields and arms as static
tables, and it calls shared, non-generic functions for everything else: the object's slots by
name, a tag's value, a missing field, an unknown arm, and the error's path. Rust needs code per
type to construct the type, because `#![forbid(unsafe_code)]` rules out writing a layout from a
table. So "one interpreter" means that each type's code is a list of field reads, and no
deserializer appears in it.

```rust
// What the derive writes for `TurnRow`, whose `who` is a flattened sum tagged by `who`.
impl FromJson for TurnRow {
    fn read(at: At) -> Result<Self, Refused> { Self::read_in(at.object()?) }
}
impl TurnRow {
    fn read_in(o: Obj) -> Result<Self, Refused> {
        let mut s = [0u32; 5];
        o.slots(&["index", "text", "at", "attempt", "gone"], &mut s);
        Ok(Self {
            index: o.get(s[0], "index")?,
            text: o.get(s[1], "text")?,
            at: o.get(s[2], "at")?,
            attempt: o.get(s[3], "attempt")?,
            gone: o.get(s[4], "gone")?,
            who: Speaker::read_in(o)?,
        })
    }
}
```

Two trees were tried:

- **A `serde_json::Value`.** The views module already parses into `Value` for its envelopes, so
  the tree costs nothing more. It is too slow. The parse alone takes 42 ms of the turns' 60.5 ms
  at a throttle of 4, because every object is a `BTreeMap` and every key a `String`. The figures
  are of a reader that takes the tree by value and moves its strings out. A reader that borrows
  the tree and copies its strings was 11,618 bytes smaller (127,366 for the whole module).
- **A tape of byte spans.** One pass checks the UTF-8 and the JSON and writes 16 bytes per
  value, with no allocation per value. A reader looks up an object's members by comparing key
  spans with its static names, and it allocates only the strings it keeps. A string without an
  escape is copied once from its span. This is the idea of simdjson's tape, built here in about
  400 lines.

**Guarantees.** A wrong shape is refused with its path, as `[0].text: expected a string`. A
missing field is refused, and it is never read as a default. A missing `Option` field is
refused too, as the generated TypeScript decoders refuse it today. Serde reads it as `None`, and
section 6.3 shows the difference on a real `TurnRow`. A field marked `default` or
`skip_serializing_if` may be missing, because serde's printer may leave it out. An unknown key is
passed over, as serde and the TypeScript decoders pass it over, so that a newer box can add a
field. An unknown arm is refused.

**The single source of a type's shape.** The Rust declaration and its `#[serde(…)]` attributes.
The box prints with serde's `Serialize`, ts-rs reads the same attributes for the TypeScript,
and the new derive reads them for the pages. The derive refuses an attribute it does not
know, so a new serde attribute cannot change what the box prints without the build failing.

**What a new wire type costs.** `#[derive(FromJson)]` beside its `Serialize`. A type with a
hand-written `Deserialize` or a `with` module needs a `FromJson` written by hand, or a
`try_from` from a type that derives it.

**How it is tested.** One law, over the samples that the box writes for every answer
(`app/api/tests/web/answers.json`, which `web/test/payload.test.ts` already reads for the
TypeScript decoders): for each sample, `FromJson::read` gives the value that serde's
`Deserialize` gives. A stored-format law reads what the device keeps (the pages' `Keep`
effect) with both readers. Both are standing tests under AGENTS.md section 8: the first pins a
shape across two readers, and the second pins a stored format.

**Where it lives.** The tape, the `FromJson` trait and its impls for the standard types name no
Suzatary concept, so they belong in the Prodrome. The tape and the trait would form a crate
`prodrome-json`, and the derive would join `prodrome-derive`, beside the `Literal` derive. The
Prodrome's `docs/design-literal-derive.md` rejected a serde data format for the literal codec
for the same reason: one visitor, one field enum and one map loop per type.

### 4.2 (b) The generated TypeScript decoders check, and Rust reads a compact form

The page parses the JSON (`JSON.parse`), walks it with a checking writer compiled from the
shape table, and hands the views module the compact form of section 4.4. The writer refuses a
wrong shape as it writes, and it was compiled once from the same table into one closure per
type, as `scripts/wire.sh` compiles the decoders. Its bytes matched the Rust writer's bytes for
the turns and the acts. For the entries, a kept spec's JSON text differed in number format, and
the values read back equal.

- **Bytes saved**: as (d)'s reader, 90% of the decode code raw and 79% brotli, estimated. The
  TypeScript writer would be about 4 KB in the bundle, estimated.
- **Time**: worse. The page's parse and write take 53.5 ms for the turns at a throttle of 4,
  where serde's whole decode takes 29.2 ms in the same run. All of the 53.5 ms is on the page's
  thread, which `docs/PAGETHREAD-PLAN-2026-11-22.md` works to free. In the worker it would
  delay the stream's answer instead.
- **Guarantees**: the TypeScript refuses a wrong shape. The Rust reader refuses only bytes
  that do not read: a short message, a trailing byte, an arm out of range, invalid UTF-8. Two
  fields of the same type in the wrong order would read without an error. The two sides must
  agree on one layout, so every message would carry a digest of the layout, and the reader
  would refuse a message whose digest differs.
- **Single source**: the Rust type, read twice: by ts-rs into the TypeScript writer, and by a
  derive into the Rust reader.
- **A new wire type**: nothing new beyond the derive, but a new shape former needs a writer
  in TypeScript and a reader in Rust.
- **Tests**: the TypeScript writer's bytes over `answers.json` must equal the Rust writer's
  bytes.

Reject (b). It is slower than today's decode, and it puts the cost on the thread that the
pagethread plan frees.

### 4.3 (c) Keep serde, and cut what it instantiates

- **Serde over a `Value` (`from_value` for every answer)**: no saving, 98% of serde's brotli.
  An internally tagged sum still buffers into `Content` whatever the deserializer. It is also
  twice as slow, because of the `Value` tree.
- **serde-lite** (0.5.1, a derive over its own `Intermediate` tree): 17% of serde's raw bytes
  and 36% of its brotli, which is close to (a). It cannot say the wire as it stands: it has no
  `rename_all`, no `untagged`, no `BTreeMap` and no `try_from`. The prototype needed a rename on
  every arm, a hand impl for `Fulfillment` and a `deserialize_with` for each map. It was the
  slowest design measured: 94 ms for the turns at a throttle of 4. It would be a dependency for
  what about 400 lines of our own do.
- **miniserde** (0.1.46) and **nanoserde** (0.2.1): not built, because neither can read the
  wire. miniserde's derive takes structs and enums without data only. nanoserde's derive knows
  `rename`, `default`, `transparent`, `skip` and `proxy`, and no tag, `flatten`, `untagged` or
  `rename_all`. The linked crates hold 128 internally tagged sums and 28 flattened fields, so
  either would need a change of the wire.
- **Borrowed strings** (`&'de str`, `Cow`): not tried. A page holds what it reads after the
  answer's bytes are gone, so its types own their strings. Borrowing would save copies, not code.
- **The wire changed to suit serde** (every sum externally tagged, nothing flattened): measured
  to find where serde's bytes come from. Over serde_json's text the per-type code falls only to
  61% raw and 92% brotli, because serde_json's reader is itself instantiated per type. Over
  postcard it falls to 10% raw. So serde's derive is not the cost. The cost is serde_json's
  self-describing reader and the `Content` buffer.

Reject (c). No form of serde reaches (a)'s saving on the wire as it stands.

### 4.4 (d) A binary wire for the pages' reads

The compact layout is postcard's: the fields in declaration order with no names, an arm as its
index, lengths and whole numbers as LEB128, an `f64` as 8 bytes, and a string as its length
and its UTF-8. The prototype's messages are 35% to 47% of the JSON's bytes. Serde over postcard
reads the same layout once the wire is changed, and it costs the same as our own reader.

- **Bytes saved**: the smallest reader, 10% of serde's raw bytes and 21% of its brotli per
  type. Estimated for the views module: about 1.68 MB raw and about 150 KB brotli.
- **Time**: the fastest, 4 to 8 ms for the large messages at a throttle of 4, 3 to 6 times
  faster than serde.
- **What it costs elsewhere.** The answers that reach a page have three writers: the box's routes
  (`http.ts`), the worker's core (`text.Text` printed by `suzatary-wasm`), and the page's own
  JavaScript for local answers (`text.printed`). Each writer would need the compact form. The
  store's module (1.27 MB brotli) would gain a writer per type, which would take back part of the
  saving on a first load. The box would serve two forms of each read route, because the
  TypeScript decoders (`web/src/wire/generated/payload.ts`) and the tests read JSON.
- **Guarantees, single source and tests**: as (b), except that the writer is Rust on both ends,
  derived from the same type. The digest of the layout is still needed, because a tab and a
  box can run two builds.

Reject (d) for now. It changes the box's routes and adds writers to three programs, for 40 KB
of brotli more than (a). It becomes worth a note of its own if the answers' bytes on the
network matter more than the module's.

## 5. The recommendation and its stages

Take (a) in its tape form. No stage changes what a device stores or what the box's routes
serve, unless the stage says so. Each stage is one pull request. The savings are estimates: each
applies section 4's per-type ratios to the rows of section 2 that the stage removes.

1. **The tape and the derive, with no user yet.** A crate free of any Suzatary type: the tape,
   `FromJson`, its impls for the standard types, and `#[derive(FromJson)]`, which reads serde's
   attributes and refuses any it does not know. It belongs in the Prodrome as `prodrome-json`,
   with the derive in `prodrome-derive`. A pull request in this repository cannot change the
   Prodrome, so the owner chooses: the Prodrome first and a revision bump here, or a crate here
   built to move up.
   - *Law*: the tape refuses every text that `serde_json` refuses, over generated texts, and a
     derived reader reads every value that serde prints, over generated values.
   - *Saving*: none. The crate costs a few KB once a page uses it.
2. **Every answer through the door.** `runtime::answered`, `runtime::read` and `Held::of` take
   `T: FromJson`. Every answer type that a page reads derives `FromJson`. These are the 151 wire
   crates' types and the pages' own answer types, such as `conversation::Grouped`, `Dressed` and
   `Worn`. A type keeps `Deserialize` where the box or a test reads it, and the views module
   drops the unused impls. The types that a page keeps on the device keep serde's defaults, so a
   copy that an older build kept still reads.
   - *Law*: `FromJson` and serde agree on every sample in `answers.json` (section 4.1), and on
     each kept type's stored samples.
   - *Saving*: about 1.0 MB raw and about 70 KB brotli. It removes about 1.18 MB of the derived
     decode code: 949 KB in the wire crates and about 231 KB of the pages' own answer types.
   - *Deletes*: the `DeserializeOwned` bound in the pages' answer path.
3. **An ask crosses as a handle.** The host never reads an ask or a hold that a page wrote.
   `painter/deliver.ts` and `pages/program.ts` hand it back as it came, and `painter/run.ts`
   prints it in a log line. The runtime keeps each ask in a table and hands the host a number,
   so about 36 ask and hold types need neither a `Serialize` nor a decoder. This stage changes the
   contract between the views module and the painter, the rehearsal files under
   `app/pages/tests/rehearsal/` and the page laws' inputs. It changes no route. Its pull request
   must show that no value a page keeps on the device holds an ask. It depends on the rewrite
   of `app/viewtree` that another pull request is making.
   - *Law*: the page laws over their scripts, with asks as handles.
   - *Saving*: about 200 KB raw and about 13 KB brotli: the ask and hold types' decode, which
     stage 4 would otherwise make cheap rather than remove, and their part of the 67,853 bytes of
     `Serialize`.
4. **The envelopes and the flags through the same door.** `Hosted::Input`, `Hosted::Reply`
   and the flags read by `FromJson` from the tape, in place of `from_str::<Value>` and
   `from_value`. This also depends on the `app/viewtree` rewrite.
   - *Law*: as stage 2, over the rehearsal files' inputs.
   - *Saving*: about 340 KB raw and about 25 KB brotli, from the 306,249 bytes of envelope
     decode inlined into the exports and about 100 KB of flag and input types.
   - *Deletes*: the views module's last call to `serde_json::from_value`. If no page then reads
     a `serde_json::Value`, serde's `Deserialize` for `Value` goes too, a further 62,489 bytes
     raw.

In all, the stages save about 1.5 MB raw and about 110 KB brotli, and the module would be about
2.6 MB raw and about 625 KB brotli. **This is smaller than the task's claim.** The claim was
about 300 KB brotli, about half the module. The measured split shows that more than half of
the module's brotli bytes are the pages, the view tree and the standard library, which no
decoder touches. The task should say "a third of the views module's raw bytes and a sixth of
its brotli bytes".

A phone on Slow 4G (180,000 bytes a second, as `scripts/wasm-ceiling.sh` counts) takes about
0.6 s less to fetch the module. A device fetches the module again after each release that changes
it. The first-call figures of section 4 show the other gain: V8 compiles less code before the
first decode.

## 6. How each figure was measured

**The machine.** A cloud container with 4 cores of an Intel Xeon at 2.10 GHz and 15 GB of
memory, Linux 6.18, headless Chromium 158.0.8127.36 driven by Playwright, the toolchain of
`nix develop .#triage` (rustc 1.98.1), and the tree at `743f1879`.

### 6.1 The module's split

1. `nix build .#suzatary-views-wasm` gives the shipped module, 4,124,081 bytes. `brotli -q 11`
   gives 735,410 bytes.
2. The same crate built with its names:
   `CARGO_PROFILE_WASM_RELEASE_STRIP=none cargo build --profile wasm-release --target
   wasm32-unknown-unknown -p suzatary-pages`, then `wasm-bindgen --target web`, then
   `wasm-opt -Os -g` with the flake's features. The build without `-g` is 4,129,014 bytes. The
   difference from the shipped module is most likely the panic locations' paths.
3. `twiggy top`, `twiggy monos` and `twiggy dominators` (twiggy 0.8.0 from the flake's nixpkgs)
   over the named build. A script outside the tree sorted `twiggy top`'s rows by their
   demangled names, in this order. A name that holds `Deserialize`, `Deserializer`, a visitor,
   `MapAccess` or `from_str` is decode: it is at one of our types if a path of a Suzatary,
   Prodrome or view-tree crate appears in it, and at a library type if not. An export's
   `multivalue shim` is the envelopes' decode for `*_input`, `*_reply` and `*_new`. A name that
   holds `Serialize` is `Serialize`. Any other function is sorted by the crate of its first path.
   `twiggy dominators` does not divide the module more cleanly, because a page's
   `Runtime::send` dominates its whole step.
4. For the brotli figures, a script outside the tree read each function's body out of the code
   section, using the name section's index, and compressed the bodies of each row together.

### 6.2 The times

A page served from a local server loads each design's module through its `wasm-bindgen` glue. It
calls the design's decode once (the first call), three more times, and then 15 times, and
records the median of the 15. `Emulation.setCPUThrottlingRate` sets the throttle, as the
benches under `web/e2e/*.bench.ts` set it. Each figure is the median of three runs in separate
browsers. The page's clock has a resolution of 0.1 ms.

### 6.3 The prototype

A crate outside the tree decodes `Vec<TurnRow>`, `Vec<Entry>`, `Vec<ProposedAct>` and
`Vec<Dressed>`, where `Dressed` holds a conversation with its payload flattened, as the stream
answer does. One description of the 38 types they hold produced the serde mirror with the real
attributes, the serde-lite mirror, the table reader, the tape reader and the compact reader and
writer, as a derive would produce them. One cargo feature chooses the design and others choose
the types, so each build holds one design.

It was checked natively before any figure was taken:

- The real types (`suzatary_topics::wire::topics::TurnRow`, `suzatary_todo::wire::todo::Entry`,
  `suzatary_inbox::wire::inbox::ProposedAct`) read each message and print back exactly its JSON.
  So do the mirrors. Every arm of every sum is in the messages. The real types refused the
  first synthetic messages, whose references were not valid `Reference`s, and the generator was
  corrected.
- The table, the tape and the compact readers give values equal to serde's for every message.
  The compact reader refuses a message one byte short and one with a byte left over. The tape
  refuses five texts that are not JSON.
- On a real `TurnRow` with one change: a missing `gone` (an `Option`) is read by serde as
  `None` and refused by (a); a missing `text` is refused by both; an unknown arm is refused by
  both; an unknown key is read by both.

The prototype's source is not in this pull request. The note gives each design's figures and
the code that a derive would write, and a stage that builds the design measures again with
the steps of section 6.1.

## 7. The people this note was written as

- *A Rust size engineer*: measure first, with twiggy, by cause. The cost was not "a derive per
  type": serde's derive over postcard is as small as our reader. The cost is serde_json's
  self-describing reader instantiated per type, and a second copy over `Content` for every
  internally tagged sum. So the saving comes from one non-generic parser and readers that
  contain no deserializer.
- *Alexis King*: parse once at the edge, and keep the type that says what was parsed. The
  tape reader parses straight into the page's types, and no step validates and then reads again.
  (b) fails this test: TypeScript checks, and Rust must trust bytes whose shape it cannot see.
- *Conal Elliott*: say what a decoder means first. A decoder for a type means "reads every
  value that serde prints for that type, and refuses all else". The law in stage 2 states
  exactly that, and its samples come from the box.
- *Edward Kmett*: one general combinator with laws. `Obj::slots`, `Obj::get` and `Obj::tag` are
  the combinators, and every derived reader is built from them.
- *Evan Czaplicki*: the Elm architecture keeps a decoder at the program's edge. An ask that the
  program wrote and the host echoes is not input. Stage 3 stops it from crossing as data.
- *The Rust maintainers*: a derive that reads serde's attributes is how ts-rs and schemars
  work, and refusing an unknown attribute keeps the derive and serde in step.
- *The owner of a phone on a slow network*: 110 KB brotli less is about 0.6 s on Slow 4G. Each
  release that changes the module costs it again. A first decode that is 50 ms shorter at a
  throttle of 4 shows on the first page.

## 8. What argues against this plan

**The strongest case against it.** It adds a decoder of our own beside serde, and serde is
the format that every other reader of the wire uses. A difference between the two would read
an answer one way on the box and another way in the tab. The law over `answers.json` pins only
the samples that the box writes. A shape that no sample holds, such as an arm that no sample
takes, is pinned by the generated values of stage 1 alone. Also, the saving after brotli is
modest, a sixth of the module, and the task promised half.

The answer: the derive reads the same attributes that serde reads, and it refuses an attribute
it does not know, so the two cannot drift silently. Stage 1's law runs over generated values of
every arm. The raw saving, a third of the module, is what V8 compiles and what the code cache
holds, and the first-call figures show it.

**What result stops this plan.** Stop and plan again if any of these holds after stage 2:

- The views module's brotli bytes fall by less than 50 KB.
- The stream's decode at a throttle of 4 is slower than serde's in the same run.
- The law of stage 2 needs a hand-written `FromJson` for more than ten types.
