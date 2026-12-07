# prosopon

The face a program shows. `prosopon` is the vocabulary between a page program and the host that
runs it, for a page that is a model, an update and a view (`viewtree::Program`). It knows nothing
of Suzatary, and no crate of this repository but `viewtree` stands under it.

## Use

A page's `update` returns `Effect`s, which are data the host performs, and the host answers with
`Input`s. Each ask a page makes is its own type `A`; the host names it by a `viewtree::Handle`
(`Slot` tells which kind of input the ask comes back as).

- `Effect<A, P, X>`: the verbs every host performs (`Get`, `Post`, `Go`, `Back`, `Toast`, `Timer`,
  `Focus`, `Scroll`, `Copy`, …). `P` is what a POST carries. `X` holds the effects of one
  application, as `Effect::Other(x)`; it implements `Asks` so that `Effect::map` maps its asks too.
- `Input<C, H, A, S, B>`: the host's context `C`, a held reading, an answer, or a stream's frame.
  `C` is the application's context and reads as flattened members of the JSON object.
- `Reply<H, A>`: an input whose answer text the host hands over beside it.
- `Sub<L, K>` and `Listening`: the sources a page listens to at a model. `L` names the readings
  the host keeps of its own, and `K` the keys it hands over.
- `Opened<C, A>` and `Nothing`: a page's flags.
- `answered`, `read` and `Held`: the default reading of an answer, which fails in words.
- `component` and `search`: a query string as `encodeURIComponent` spells it.

An application fixes the parameters once, in aliases (`app/pages/src/runtime.rs` is the example),
and the generated TypeScript names the application's part (`AppEffect<A>`, `Local`, `KeyKind`,
`Context`) where the Rust has a parameter.
