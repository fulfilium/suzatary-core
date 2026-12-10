//! What the box has observed of one connection: the facts its steps are met by.

use crate::secrets::SecretState;
use suzatary_health::health::Health;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;

/// The observations a connection's steps read.
pub struct Seen<'a> {
    pub secret: &'a dyn Fn(&str) -> SecretState,
    /// Whether the account holds its sign-in with Google.
    pub signed_in: &'a dyn Fn(&EmailAddress) -> bool,
    /// Whether the account holds a slot's device-code consent, each a grant of its own.
    pub held: &'a dyn Fn(Slot, &EmailAddress) -> bool,
    /// Whether the account holds its authorization-code grant.
    pub granted: &'a dyn Fn(&EmailAddress) -> bool,
    /// Where the client of the account's authorization-code grant stands.
    pub client: &'a dyn Fn(&EmailAddress) -> SecretState,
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
