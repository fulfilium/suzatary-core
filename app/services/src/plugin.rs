//! A plugin's reach, as data: an [`Allowed`] holds only the places, links and [`Grant`]s it
//! declared, a [`Manifest`] pins the bundle it runs by [`Digest`], [`Request::admit`] is the fence
//! over each request, and [`Grant::admit`] the fence over each use of a grant. The runtime is
//! `suzatary-plugin`'s.

mod allowed;
mod bundle;
mod bundle_path;
mod consent;
mod declared;
mod digest;
mod does;
mod fetch;
mod grant;
mod headers;
mod item;
mod manifest;
mod places;
mod plugins;
mod prefixes;
mod purpose;
mod reach;
mod reaches;
mod release;
mod rendered;
mod repin;
mod role;
mod run;
mod sendable;
mod setup;
mod spelling;
mod submitting;
mod whence;

/// The `[[plugins]]` table whose sink wakes a phone through ntfy.
pub const NTFY: &str = "ntfy";

/// The `[[plugins]]` table whose sink wakes a phone through Firebase.
pub const FCM: &str = "fcm";

/// The secret that holds the ntfy topic while a table named [`NTFY`] is declared.
pub const NTFY_TOPIC: &str = "PLUGIN_NTFY_TOPIC";

pub use allowed::Allowed;
pub use bundle::Bundle;
pub use bundle_path::BundlePath;
pub use consent::{Consent, covers};
pub use declared::{Declared, RawGrant, RawReach};
pub use digest::Digest;
pub use does::Does;
pub use fetch::{MAX_RESPONSE, Outgoing, Request, Target};
pub use grant::{Admitted, Grant, Unadmitted};
pub use headers::Headers;
pub use item::admit;
pub use manifest::{Manifest, Pin, manifests};
pub use places::{Place, Places};
pub use plugins::Plugins;
pub(crate) use prefixes::stays;
pub use prefixes::{PathPrefix, Prefixes};
pub use purpose::{Purpose, Reads, Sends, Use};
use reach::Reach;
pub use reaches::Reaches;
#[cfg(any(test, feature = "nothing"))]
pub use release::ICS_BUNDLE;
pub use release::{Release, Shipped};
pub use rendered::{Rendered, Verb};
pub use repin::{Found, Refusal, Repin, repin};
pub use role::{Role, World};
pub use run::{Answer, Came, LastRun, delivered};
pub use sendable::Sendable;
pub use setup::{Account, Asked, Choice, Entry, How, Setup, SignIn, Steps};
pub use submitting::{Encoding, RawSubmission, Security, Submitting};
pub use whence::{Commit, Roots, Whence};
