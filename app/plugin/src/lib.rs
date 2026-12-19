//! The plugin host: it runs a component of `app/wit/plugin.wit`'s `source`, `mailbox`, `sink` or `lookup` world
//! with its grant, and lands the mail a `mailbox` returns only when the provenance law admits it.
//!
//! One [`Host`] holds one wasmtime `Engine` and one `Linker`. The linker holds `fetch`, which
//! crosses `suzatary_services::plugin::Request::admit`, and the WASI clocks, random numbers and
//! standard streams; it holds no WASI filesystem or sockets, so [`Host::load`] refuses a
//! component that imports either. A credential is resolved here by name and never handed in.
//!
//! Each call is a fresh `Store` and instance under a [`Budget`] of time and memory, with an empty
//! environment, an empty standard input and a bounded standard error; a plugin that exceeds a
//! bound is stopped with a [`RunError`] and the host carries on. Nothing a plugin computes
//! survives a call except the cursor it returns.
//!
//! A [`Tape`] stands in for the network and the clock, as a [`World`] for each run, so a [`Trial`]
//! holds a source to its [`Law`]s offline, as `suzatary plugin check` does.

#![forbid(unsafe_code)]

mod account;
mod bearer;
mod budget;
mod call;
mod clock;
mod code_sign_in;
mod contract;
mod credential;
mod host;
mod hosted;
pub mod imap;
mod imap_host;
pub mod land;
mod ledger;
mod looking;
mod lookup;
mod mail_source;
mod object;
mod pin;
mod prepared;
mod provenance;
mod pulled;
mod rotated;
mod run;
mod sign_in;
mod sink;
mod sinking;
mod step;
pub mod submission;
mod tape;
mod trial;
mod world;

pub use account::{Account, AccountError, Fault};
pub use bearer::credential;
pub use budget::Budget;
pub use code_sign_in::{CodeSignIn, Kept};
pub use contract::VERSION as CONTRACT;
pub use credential::Credential;
pub use host::{Files, Host, HostError, LoadError, Source};
pub use hosted::Hosted;
pub use ledger::{Claim, Dir, Ledger, LedgerError};
pub use lookup::{Hit, Hits, Lookup, MAX_HIT, MAX_HITS, Refused, Unasked};
pub use mail_source::{Ask, MailSource};
pub use object::Object;
pub use pin::Pin;
pub use prepared::{Performed, Prepared, Unperformed};
pub use provenance::{Forged, Received};
pub use pulled::{Admitted, Pulled};
pub use rotated::{Keeps, Rotated};
pub use run::{Effects, Fetch, Run, RunError, Synced, Wall};
pub use sign_in::SignIn;
pub use sink::Sink;
pub use step::{Expect, Fixpoint, Opening, Step};
pub use tape::{Tape, TapeError};
pub use trial::{Answer, Broken, Held, Law, Opened, Trial, Unheld, hold};
pub use world::World;
