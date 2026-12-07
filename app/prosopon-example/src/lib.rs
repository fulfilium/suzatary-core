//! A program written against the framework and nothing else: a counter, a list of rows with a
//! field each, and the count typeset by the host. One model, one `update`, a `view` of the model,
//! and every effect a value `update` returns.
#![forbid(unsafe_code)]

pub mod ask;
pub mod example;
pub mod model;
pub mod msg;
pub mod row;

use prosopon::{Never, Nothing};
use viewtree::{Beside, Handle};

pub use ask::Ask;
pub use example::Example;
pub use model::Model;
pub use msg::Msg;
pub use row::{Row, RowId};

/// What `update` asks the host to do: the framework's effects, with no POST body and none of
/// this program's own.
pub type Effect = prosopon::Effect<Ask, Never, Never>;

/// The name of each source and ask of this program: it holds no reading and listens to nothing.
pub type Slot = prosopon::Slot<Never, Ask>;

/// What the host tells this program, as it prints it: each ask a handle, and an answer's body beside it.
pub type Wire = prosopon::Input<Nothing, Handle, Handle, Handle, Beside>;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(ExamplePage = example::Example);
