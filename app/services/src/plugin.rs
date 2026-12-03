//! A plugin's grant, as data: a [`Grant`] holds only the origins and credentials it declared,
//! a [`Manifest`] pins the bundle it runs by [`Digest`], and [`Target::admit`] is the fence over
//! each request. The runtime is `suzatary-plugin`'s.

mod bundle;
mod bundle_path;
mod digest;
mod fetch;
mod grant;
mod item;
mod manifest;
mod plugins;
mod release;
mod run;
mod setup;
mod url;
mod whence;

pub use bundle::Bundle;
pub(crate) use bundle_path::BundlePath;
pub use digest::Digest;
pub use fetch::{MAX_RESPONSE, Outgoing, Target};
pub use grant::Grant;
pub use item::admit;
pub use manifest::{Manifest, Pin};
pub use plugins::Plugins;
#[cfg(any(test, feature = "nothing"))]
pub use release::ICS_BUNDLE;
pub use release::{Release, Shipped};
pub use run::{Answer, Came, LastRun};
pub use setup::{Asked, Setup};
pub use url::PluginUrl;
pub use whence::{Commit, PLUGINS_FLAKE, Roots, Whence};
