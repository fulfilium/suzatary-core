//! Google's sign-in as the calendars read it: the endpoints, the parts of an account a grant holds
//! and the scopes each part needs, which `grant.toml` declares as a bundle's manifest will, and the
//! grant and client names the box keeps them under.

mod calendar;
mod client;
mod endpoints;
mod held;
pub mod ical;
mod kept;
mod scope;

use std::sync::LazyLock;

use suzatary_grant::AuthCode;
use suzatary_health::health::plugin::PluginName;

pub use calendar::{events_url, insert_body, insert_url, list_url, read_calendars, read_events};
pub use client::{CLIENT_ID, CLIENT_SECRET};
pub use endpoints::Endpoints;
pub use held::{Held, grant_name};
pub use kept::KeptGrant;
pub use scope::{Scope, Scopes};

/// Google's flow: `grant.toml`, parsed once. Its parts are the parts of [`Scope`], which a test
/// holds to it.
static FLOW: LazyLock<AuthCode> = LazyLock::new(|| {
    AuthCode::from_toml(
        &PluginName::known("google"),
        "PLUGIN_GOOGLE_GRANT",
        include_str!("google/grant.toml"),
    )
    .expect("grant.toml declares an authorization-code flow")
});

/// Google's authorization-code flow.
#[must_use]
pub fn auth_code() -> &'static AuthCode {
    &FLOW
}
