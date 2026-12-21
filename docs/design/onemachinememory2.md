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

## Where the work stands (round 5)

Done: master merged; Prosopon pinned at d35d874 (#69, `Shelf<Commands<_>>`) and the Prodrome at 997699d, one source in
`Cargo.lock`, no `[patch]`; `cargo check --workspace --all-targets --features suzatary/fixture` passes on that tree.
`flake.lock` still names the old revisions (this session cannot reach them); the box runs
`nix flake lock --update-input prodrome --update-input prosopon`.

Stopped, with a lack to name. `Commands<C>` objects are `hash([actor, ms, text])` with no signature. The app's rule is
that every writer signs and every write route asks `Trust::admits`; today a Forget or Retract is sealed in the tab
(`acts.keep`, `web/src/stores/acts.ts`) as a signed object of the asks store, which the box performs and answers there.
A new box route fed by command objects would perform a delete of the owner's memory on a tailnet whois and a CSRF header
alone, a second, weaker door beside the signed one. To move Memory the command store needs a door that carries the
writer's signature (a `Signed` wrapper or a `Door` hook that `Trust::admits` can read), or the page must keep the signed
asks store and fold its answer as one more shared part. Either is a decision for the library and the owner, not a patch
here.

Win gate: `app/pages/src/memory.rs` is unchanged (422 lines), so it did not get smaller. Experiment does not win.
No framework lines were added in this repository; the app-side glue (a `store` branch in `web/src/pages/program.ts`,
a `HostedPage` export, one `{objects, readings}` route with wire types and `surface.golden`) is not written.
