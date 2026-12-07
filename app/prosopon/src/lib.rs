//! The vocabulary between a page program and the host that runs it: the effects a page's
//! `update` returns, the inputs the host answers with, and the sources a page listens to, each
//! tagged with the page's own asks. A program is a model, an update and a view; its effects are
//! data, and this crate is that data.
#![forbid(unsafe_code)]

pub mod answered;
pub mod behind;
pub mod contract;
pub mod effect;
pub mod held;
pub mod input;
pub mod never;
pub mod opened;
pub mod reply;
pub mod slot;
pub mod sub;
pub mod url;
pub mod verdict;

pub use answered::{UNREAD, answered, read};
pub use behind::Behind;
pub use effect::{Asks, Effect, told};
pub use held::Held;
pub use input::Input;
pub use never::Never;
pub use opened::{Nothing, Opened};
pub use reply::Reply;
pub use slot::Slot;
pub use sub::{Listening, Listens, Sub, at, frames, hold, keys, stream, watch};
pub use url::{component, search};
