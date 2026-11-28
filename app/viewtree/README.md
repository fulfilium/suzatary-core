# viewtree

A page's view as data, the keyed diff that paints it, and the patches a painter applies. It
knows nothing of Suzatary.

## Use

A program is a model, one pure `update` that answers the effects to perform, a `view` that is a
function of the model alone, and `subscriptions`, the sources it listens to at a model. There
are two kinds of program, and you pick one by two questions:

1. Does the program own the document's address, writing it as well as reading it? If not, it is
   an **element**, even if it reads the part of the address it was given.
2. Is it the one program that holds the whole window, with no program mounted above it? Only
   then is it an **application**.

Start with an element. An app has one application at most; every other program is an element.

**An element** implements `program::Program` and is mounted into a node its host gives it. It
hears no address and no link. It may ask its host to go somewhere, as an effect of its own type:

```rust
use std::convert::Infallible as Never;
use viewtree::{Node, Program, kit};

struct Counter;
#[derive(Clone)]
enum Msg { Up }
impl Program for Counter {
    type Model = u32;
    type Msg = Msg;
    type Effect = Never; // asks nothing of its host
    type Flags = ();
    type Slot = Never;
    type Sub = Never;
    fn init((): ()) -> (u32, Vec<Never>) { (0, Vec::new()) }
    fn update(n: &mut u32, Msg::Up: Msg) -> Vec<Never> { *n += 1; Vec::new() }
    fn view(n: &u32) -> Node<Msg> { kit::button("up", &n.to_string(), Msg::Up, false) }
}
```

**An application** also implements `application::Application`, and its effects are
`Navigate` alone: the effect type is what lets it write the address. The host sends
`url_changed` for every move of the address, the application's own included, and
`url_requested` for every link followed or open asked inside it. A request changes nothing
until the application answers it with a `Navigate`:

```rust
use viewtree::{Application, Navigate, Program, Requested};

impl Program for Shell {
    type Effect = Navigate<String>;
    // ...
    fn update(m: &mut Model, msg: Msg) -> Vec<Navigate<String>> {
        match msg {
            Msg::Changed(url) => { m.here = url; Vec::new() }
            Msg::Asked(Requested { to, .. }) => vec![to],
        }
    }
}
impl Application for Shell {
    type Url = String;
    type Origin = ();
    fn url_changed(url: String) -> Msg { Msg::Changed(url) }
    fn url_requested(r: Requested<String, ()>) -> Msg { Msg::Asked(r) }
}
```

- `subscriptions` answers `subs::Subs` of slot to source, data with no closure. The runtime
  keeps what it last sent and each frame carries the `subpatch::SubPatch`es from it to the next;
  a source that is equal is never started again. A program that listens to nothing leaves it as
  it is.
- A view is a tree of `node::Node`s whose handlers are messages, never closures. A `Foreign`
  node is a part another painter draws from its props alone.
- `paint::Painter` keeps the last tree and answers the smallest list of `patch::Patch`es;
  `patch::encode` prints them as the bytes `web/src/painter` applies.
- With the `host` feature, `viewtree::export_element!` makes an element a class for the
  browser, and `export_application!` makes an application one, with `changed(url)` and
  `requested(json)` beside the element's methods.

## Depends on

Nothing of this repository; `serde` and `ts-rs` only with the `host` feature.

## Develop

`cargo test -p viewtree`. The patch format is `src/patch.rs`, and the painter in
`web/src/painter/painter.ts` reads it.
