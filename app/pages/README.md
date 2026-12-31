# suzatary-pages

The app's pages in the view-tree shape: each one is a `viewtree::Program` over the runtime's
sums (`runtime`), compiled to wasm for the tab, where `web/src/prosopon` paints its patches.

## Use

- `lib.rs` exports each page with `viewtree::export_element!` (the desk with `export_application!`).
- `runtime` holds what a host hands a page (`Context`, `Reading`, `Answer`) and what a page asks
  of it (`Effect`); `scripts/wire.sh` writes their TypeScript to `web/src/wire/generated/pages.ts`.
- `places` names the places a page links to.
- `keys::Offered` says what can be done on a page, once; `keyed::Offering` draws the page with
  its keys, the sheet of keys and the command palette, all read from that list.

## Depends on

The model crates whose wire it shows, up to `suzatary-api`, `viewtree`, and `tiles` (the layout `desk` instantiates with `Route`).

## Develop

`cargo test -p suzatary-pages`; each page's laws are in `tests/laws/<page>.rs`.
