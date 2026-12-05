//! A plugin's reach, as data: an [`Allowed`] holds only the places, links and [`Grant`]s it
//! declared, a [`Manifest`] pins the bundle it runs by [`Digest`], [`Request::admit`] is the fence
//! over each request, and [`Grant::admit`] the fence over each use of a grant. The runtime is
//! `suzatary-plugin`'s.

mod allowed;
mod auth_code;
mod bundle;
mod bundle_path;
mod callback;
mod client;
mod digest;
mod fetch;
mod flow;
mod grant;
mod headers;
mod item;
mod jwt_bearer;
mod manifest;
mod parts;
mod pkce;
mod places;
mod plugins;
mod prefixes;
mod purpose;
mod reach;
mod release;
mod run;
mod setup;
mod tokens;
mod url;
mod whence;

pub use allowed::Allowed;
use auth_code::RawAuthCode;
pub use auth_code::{AuthCode, Exchanged};
pub use bundle::Bundle;
pub(crate) use bundle_path::BundlePath;
pub use callback::{Callback, Code};
pub use client::{Client, ClientId, ClientSecret};
pub use digest::Digest;
pub use fetch::{MAX_RESPONSE, Outgoing, Request, Target};
pub use flow::Flow;
pub use grant::{Admitted, Grant, Unadmitted};
pub use headers::Headers;
pub use item::admit;
pub use jwt_bearer::{Claims, JwtBearer, ServiceKey};
pub use manifest::{Manifest, Pin};
pub use parts::{PartDef, Parts, UnknownPart};
pub use pkce::{Challenge, State, Verifier};
pub use places::{Place, Places};
pub use plugins::Plugins;
pub use prefixes::{PathPrefix, Prefixes};
pub use purpose::{Purpose, Reads, Sends, Use};
use reach::Reach;
#[cfg(any(test, feature = "nothing"))]
pub use release::ICS_BUNDLE;
pub use release::{Release, Shipped};
pub use run::{Answer, Came, LastRun};
pub use setup::{Asked, Setup};
pub use tokens::{AccessToken, KeptGrant, RefreshToken, Refreshed};
pub use url::PluginUrl;
pub use whence::{Commit, PLUGINS_FLAKE, Roots, Whence};
