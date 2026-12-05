//! A plugin's reach, as data: an [`Allowed`] holds only the places, links and [`Grant`]s it
//! declared, a [`Manifest`] pins the bundle it runs by [`Digest`], [`Target::admit`] is the fence
//! over each request, and [`Grant::admit`] the fence over each use of a grant. The runtime is
//! `suzatary-plugin`'s.

mod allowed;
mod bundle;
mod bundle_path;
mod digest;
mod fetch;
mod grant;
mod item;
mod manifest;
mod places;
mod plugins;
mod purpose;
mod release;
mod repin;
mod run;
mod setup;
mod url;
mod whence;

pub use allowed::Allowed;
pub use bundle::Bundle;
pub(crate) use bundle_path::BundlePath;
pub use digest::Digest;
pub use fetch::{MAX_RESPONSE, Outgoing, Target};
pub use grant::{Admitted, Flow, Grant, Unadmitted};
pub use item::admit;
pub use manifest::{Manifest, Pin};
pub use places::{PathPrefix, Place, Places};
pub use plugins::Plugins;
pub use purpose::{Purpose, Reads, Sends, Use};
#[cfg(any(test, feature = "nothing"))]
pub use release::ICS_BUNDLE;
pub use release::{Release, Shipped};
pub use repin::{Found, Refusal, Repin, repin};
pub use run::{Answer, Came, LastRun};
pub use setup::{Asked, Setup};
pub use url::PluginUrl;
pub use whence::{Commit, PLUGINS_FLAKE, Roots, Whence};
