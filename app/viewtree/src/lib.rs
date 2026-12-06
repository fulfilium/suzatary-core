//! A page's view as data, the keyed diff that paints it, and the patches a painter applies.
#![forbid(unsafe_code)]

#[cfg(feature = "host")]
pub mod answer;
pub mod application;
#[cfg(feature = "host")]
pub mod asks;
#[cfg(feature = "host")]
pub mod contract;
pub mod dom;
#[cfg(feature = "host")]
#[cfg(feature = "host")]
pub mod host;
pub mod kit;
#[cfg(feature = "host")]
pub mod machine;
pub mod node;
pub mod paint;
pub mod patch;
pub mod program;
#[cfg(feature = "host")]
pub mod scroll;
pub mod subpatch;
pub mod subs;
#[cfg(feature = "host")]
pub mod verdict;
#[cfg(feature = "host")]
pub mod wire;

#[cfg(feature = "host")]
pub use answer::{Answer, Beside, Text};
pub use application::{Application, Navigate, Requested};
#[cfg(feature = "host")]
pub use asks::{Asks, Handle, Kinded};
pub use node::{Attr, Key, Kids, Listener, Node, On, Picked, Printed, Rows, Tag};
pub use paint::{Painter, stays};
pub use patch::Patch;
pub use program::{Frame, Program, Runtime, Stepped};
#[cfg(feature = "host")]
pub use scroll::Scroll;
pub use subpatch::SubPatch;
pub use subs::Subs;
#[cfg(feature = "host")]
pub use verdict::{Owing, Verdict, Verdicts};
