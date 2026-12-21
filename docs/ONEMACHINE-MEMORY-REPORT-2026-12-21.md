# One machine, stage 2, step 7 on the Memory page: stopped at step 2

The Memory page (`app/pages/src/memory.rs`, 422 lines) does not move onto Prosopon's `Page`. Its readings are not a
part of the tab's replica. The box computes them, and two decisions keep their inputs off the device.

## What the page reads and writes

| | Source | In the tab's replica? |
|---|---|---|
| Facts (`MemoryPayload`) | `GET /api/secretary/memory`, `Scope::Box`, folded from the secretary's memory | No |
| Summaries (`RecordPayload`) | `GET /api/secretary/record`, `Scope::Box`, folded from every conversation's sealed words | No |
| Forget, Wrong | an `Ask` sealed into the tab's asks store (`app/wasm/src/asks.rs`) | Yes |

The tab holds five stores: Chain, Proposals, Asks, Memberships and TopicAliases (`objects_store!` in `app/wasm`).
The memory and the conversations are not among them, on purpose:

- `secretarymemory`: the memory is kept in a box-local text store with erasable words.
- `deviceerasure`: an erasure leaves no key, opened word or wholly erased print on the device. A replica of the memory
  in the tab would be such a print.

## Which `Replica` method fails, and why

`Replica::read` must return `Part::Value`, the facts and the summaries with the person's own writes in them. The tab
can build that value only from a second store: a kept copy of the box's reading. `Replica::join` must then take two
answers, the asks store's objects and the box's reading, over two transports: `POST /api/objects` and the `GET` of the
reading. The brief forbids both a second store and a second transport, so the page cannot move.

If the part were only the asks store, `seal`, `object` and `join` would fit as they stand. But the page would still
hold the facts and the summaries as `Held` readings, and it would still need `Act::rereads` to read them again when an
ask is done. Those are the lines this step was meant to delete, so the page would not get smaller.

## Measurements (step 8)

- Memory page: 422 lines before and after. No code changed.
- Core gap code deleted: none. `Act::rereads`, `Hold::{Memory, Record, Asks}`, the `Held::loading` pairs and the
  Memory-only `Heard` asks stay.
- `Replica` impl: not written.
- Laws H, G and S: not run. No part exists to run them on.
- The Prosopon pin is not moved here: the tileshost-c session moves it to e954bd2b.

## What is missing: a part whose value the box computes

The plan (Prosopon `docs/one-machine.md`, stage 2) must first say what such a part is. A sketch, so that the next step
can be judged:

- Meaning: a content-keyed reading. Its value is `f(stores at heads H)`, computed by the box, and the answer names `H`.
  `H` includes the heads of the asks store that the reading reflects.
- Gap law: an own write is settled exactly when the reading's `H` descends from it. This replaces `Act::rereads`: the
  runtime reads again while a done ask is not under `H`, and no page names which reading an act changes.
- At once: a pure lens `apply(event, value)` per part, such as "Forget(id) takes row id out". The page draws
  `apply(own writes, reading)` until the reading covers them. This is what makes a tap take at once.
- Place: the reading-with-heads answer is generic over a schema, so it belongs in Prodrome beside its replica sync. The
  gap rule and the lens belong in Prosopon's `viewtree::page`. Nothing about either names Suzatary.

`nokeptreading` holds here as well: the reading is held in the tab's memory while the page runs, never written to disk.

## Which of `Page`'s associated types the runtime can own

Read from the trait at e954bd2b: `Slot` and `Sub` are only the page's own listeners. A page with none (Memory's
clock-free view) can take a default of `Nothing`, so both can have runtime-owned defaults. `Replica` cannot be owned:
it is the part's store. `Flags` is the page's input, and it stays the page's own. That leaves `State`, `Act`,
`Effect`, `Flags` and `Replica` as the page's, five against the promised four. `Effect` could fold into the host's
effect type once the last page with an effect of its own moves.
