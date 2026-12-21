# The Memory page on Prosopon's page runtime: where the experiment stopped

Roadmap row `onemachinetodoadd`. Plan: Prosopon `docs/one-machine.md`, "Page state by kind, and values read at heads".

## Meaning

A page is a pure view of its part as known here. The Memory page's two readings, the standing facts and the record,
are values the box computes: each is `f(stores at H)`, and the answer names `H`. An own write (Forget, Retract) is
settled exactly when `H` descends from it. Replica here means who computes `f`, and the box does. The tab holds no
memory schema.

## What is already there

- The tab's driver: Prosopon's `web/src/prosopon/sources.ts`, `sources.store(path, syncing, ask, send)`.
- The keyed answer: the Prodrome's `answers` module (`Question`, `Asked`, `Answer`, `Answers::newest`).
- The gate: the `/api/act/*` door, which stays the only way a Forget or Retract is performed.

## Where the work stopped

The pins cannot move as the brief asks. The Prodrome's `answers` module is in 997699d. Every Prosopon revision from
0788991 to master (4068f33) pins the Prodrome at abdcc9f in its own `Cargo.toml` (`prodrome_json`, `prodrome` and
`prodrome_wasm_exports`, three `rev`s). The application would hold two Prodrome sources, one with `answers` and one
the Prosopon crates link. Its rule is one source, and a type of one source is not a type of the other, so
`viewtree::page::Page` and `prodrome::answers` cannot meet in one crate.

The missing piece is in Prosopon: a revision whose workspace `Cargo.toml` and `flake.nix` pin the Prodrome at
997699d or later. A `[patch]` of the Prodrome would hide the split and is not used.

## What the rest needs, once that revision exists

All of it is the application's own glue:

- A `HostedPage` export of Memory from `app/wasm`.
- One box route, for any page, that takes `{objects, readings}` and answers `{objects, heads, values}`, with each
  value kept through `prodrome::answers`. The act door answers a refused Forget or Retract with its words, which
  becomes the gap's `Refused`. The Android portal's path list is checked when the route lands.
- The kept readings (`ChainSet::hold`) key on events read, policy and function. Whether they can use
  `prodrome::answers` as the key is settled when that code is written.
- The deletions: `Act::rereads`, `Hold::{Memory, Record, Asks}`, the `Held::loading` pairs and the asks only Memory
  used.

## Result

Experiment does not win. `app/pages/src/memory.rs` is unchanged at 422 lines, and no code moved.
