# suzatary-pages

The app's pages in the view-tree shape: each one is a `viewtree::Program` over the runtime's
sums (`runtime`), compiled to wasm for the tab, where `web/src/prosopon` paints its patches.

## Use

- `lib.rs` exports each page with `viewtree::export_element!` (the desk with its own door, `door.rs`).
- `runtime` holds what a host hands a page (`Context`, `Reading`, `Answer`) and what a page asks
  of it (`Effect`); `scripts/wire.sh` writes their TypeScript to `web/src/wire/generated/pages.ts`.
- `places` names the places a page links to.
- `keyed::Offering` draws a page with its keys and the palette, from `keys::Offered`.

## Depends on

The model crates whose wire it shows, up to `suzatary-api`, `viewtree`, and `tiles` and `tileshost` (the desktop `desk` instantiates with `Page`).

## Develop

`cargo test -p suzatary-pages`; each page's laws are in `tests/laws/<page>.rs`.
