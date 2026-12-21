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

## Where the work stands

The pins have moved: Prosopon 7e193f5 and the Prodrome 997699d, one Prodrome source in `Cargo.lock`, no `[patch]`.
`flake.lock` still names the old revision, because this session cannot reach those repositories; the box runs
`nix flake lock --update-input prodrome --update-input prosopon`.

What stops the page itself is a piece that neither library has. `viewtree::page::Page` needs a `Store` for the
page's shared parts, and `prosopon-store` offers one only, `Shelf<R: Recorded>`, whose writes are events printed
in a Prodrome schema. A Forget or a Retract is no such event: it is a command the `/api/act/*` gate performs or
refuses. The page needs a store whose object is a command and whose refusal is the gate's words (the shape of the
test-only `Held` in Prosopon's `viewtree/tests/toy`: `seal`, `object`, `join`, `own`, `heads`, `frontier`, `under`,
`descends`, `Answers`). That is the library's lack to name: a command store in `prosopon-store`, with its answer
type (`objects`, `heads`, `refused`, `values`). Written here it would be the "replicated-store gap module" the
brief counts, and it is not Memory's.

Behind it stands the application's glue, none of which exists today: the old pages host (`export_element!`,
`runtime::Sub`, `web/src/pages/program.ts`) knows no `Syncing` source, so the web needs a `store` branch over
`sources.store`; `app/wasm` needs a `HostedPage` export; the box needs the one route taking
`{objects, readings}` and answering `{objects, heads, values}` through `prodrome::answers`; wire types and the
`surface.golden` follow. The page's context (the gate) reaches it as an input of its own.

## Result

Experiment does not win. `app/pages/src/memory.rs` is unchanged at 422 lines, and no page code moved. What landed is
the pin move and the three `Panel::new` call sites it needed.
