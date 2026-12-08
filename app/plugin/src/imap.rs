//! The host's IMAP client: a read-only [`Session`] for one account's declared [`Endpoint`],
//! signed in by the host with the account's grant.
//!
//! - [`Endpoint::connect`] takes a grant and refuses one that does not admit a read at the
//!   endpoint, then resolves the name and refuses an address outside the declared [`Reach`]
//!   before it opens a connection, then completes the TLS handshake against the declared
//!   [`Trust`], a [`crate::Pin`] among them. It never reads the greeting.
//! - A [`Session`] lists, examines, searches, fetches with `BODY.PEEK` and idles; it has no other
//!   command. Each literal it reads is recorded in its [`crate::Received`].
//! - A [`Marking`] adds the routine pull's one write, `\Seen`, and only built-in code makes one.

mod endpoint;
mod fenced;
mod marking;
mod reading;
pub mod scripted;
mod session;
mod session_error;

pub use endpoint::{Connected, Endpoint, Reach, TlsStream, Trust};
pub use fenced::{Fence, Fenced};
pub use marking::Marking;
pub use reading::{Heard, Opens, Reading};
pub use session::{Field, Peek, Peeked, Session};
pub use session_error::SessionError;

#[cfg(test)]
mod tests;
