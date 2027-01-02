//! What the box has observed of one connection: the facts its steps are met by.

use crate::secrets::{MailGrants, SecretState};
use suzatary_health::health::Health;
use suzatary_health::health::plugin::PluginName;
use suzatary_mail::mail::address::EmailAddress;

/// The observations a connection's steps read.
pub struct Seen<'a> {
    pub secret: &'a dyn Fn(&str) -> SecretState,
    /// The grants an account holds: its mail's for no bundle, else those of the bundle's table
    /// that holds its sign-in ([`super::Declared::signing`]).
    pub grants: &'a dyn Fn(Option<&PluginName>, &EmailAddress) -> MailGrants,
    pub checked: Checked,
    pub reach: &'a super::Reach,
}

/// Whether a connection's check has ever succeeded; the box reads a step it cannot observe (a
/// terminal's, the subscription's sign-in) as taken from this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    Never,
    Once,
}

impl Checked {
    #[must_use]
    pub fn of(health: Option<&Health>) -> Self {
        match health.and_then(Health::succeeded) {
            Some(_) => Self::Once,
            None => Self::Never,
        }
    }
}
