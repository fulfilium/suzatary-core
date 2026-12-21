# One machine, stage 2: the todo add on Prosopon's `Page` — stopped

Experiment does not win. No code moved. This is the report the brief asks for when the page needs more than the
framework gives.

## What was read

Prosopon at e954bd2 (PR #61): `viewtree::page` (`Page`, `Paged<G>`, `Replica`, `Known`, `Update`), `state.rs` (parts,
`Gap`, `Unsettled`), and the example crate (`tasks`, `office`, `page`).

Core: `app/pages/src/todos.rs` (the add sheet, `Adding`, `Ask::Added`, `Sheet`), `runtime.rs`, `route.rs`.

## Why it stops

1. **Nothing here is a `Page` yet.** `grep` finds no `viewtree::page` user in `app/`; every page is a `Program`. The
   add is not a page: it is a sheet (`Sheet`, `SheetMsg`, `Adding`) inside the 2700-line `Todos` program, sharing its
   `Model`, its `lift`, its `Hold` and its keys. `Paged<G>` is itself a `Program`, and the framework has no way to
   run a `Page` as a child of a `Program` (or the reverse).
   *Lacks: composing a `Page` as a sheet of a `Program`, with its replica shared with the parent's.*
2. **The add's write is a box route, not a replica seal.** Today `Act::Add` goes out as `AppEffect::Act` and the box
   builds the todo through `authored::add`. `Page::Replica` seals objects in the tab and the runtime sends them to
   `POST /api/objects`. The core has no `Recorded` part for the todo schema in the tab: the tab holds no compiler,
   and a new todo's markup is compiled by the box on receipt. The example's `Tasks` part writes a bare title.
   *Lacks: a part whose event is "a todo's markup, not yet compiled", with the box's refusal words returned as the
   gap's `Refused`.*
3. **The gap code is shared.** `Unsents`, `Taps`, `outbox.rs`, `pending.rs` and `refused.rs` serve the per-todo acts
   too. Only `Adding` and `Ask::Added` are the add's alone, so deleting them would not pay for the framework added
   since bfb76dea (+5083 / -598 over 64 files outside docs). The sum does not delete more than it adds.

## Laws

None was run: no part exists to run them on. H, G and S are unchecked here, and nothing fails.

## Every place the page had to read `gap` itself

None, because no page was written.

## What would make it possible

- A `Page` that is a child of a `Program` (item 1).
- A shared part for a todo's uncompiled markup, in Prodrome, not here (item 2).
- Then the add can move first, and `Unsents` can follow once the per-todo acts move too.

Reused: Prosopon `Page`, `Gap` and `Replica` were read, not used.
New here: this report only.
Source lines without tests: +0 -0
