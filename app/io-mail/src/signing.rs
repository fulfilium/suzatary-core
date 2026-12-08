//! A device-code sign-in that has begun, at the grant its account's plugin table declares.

use std::time::Duration;

use suzatary_google::calendar::Provider;
use suzatary_mail::mail::account::{ByPlugin, MailAccount};
use suzatary_mail::mail::oauth::{Consent, DeviceCode, OauthError};
use suzatary_mail::mail::slot::Slot;
use suzatary_services::plugin::Manifest;

use crate::tables::Tables;

/// What waits for the owner, and keeps the grant when the owner has signed in.
type Waiting = Box<dyn FnOnce(&dyn Fn(Duration)) -> Result<(), OauthError> + Send>;

/// A device flow whose code the provider issued: what to show the owner, and the wait for the owner
/// that keeps the grant under its name in the table.
pub struct Signing {
    slot: Slot,
    code: DeviceCode,
    waiting: Waiting,
}

/// The table of the plugin that reads `account` when its bundle is Microsoft's, or `None` for any
/// other account.
#[must_use]
pub fn microsoft_table<'a>(account: &'a MailAccount, tables: &[Manifest]) -> Option<&'a ByPlugin> {
    account
        .plugin()
        .filter(|_| Provider::is_microsoft(&account.sync, tables))
}

impl Signing {
    /// Asks the provider of `by`'s table for a code that signs in the grant taking `slot`. The
    /// `Consent` is the proof that a person asked, at a terminal or by a tap.
    ///
    /// # Errors
    /// The provider's refusal, among them [`OauthError::AdminApproval`], or a table with no such
    /// grant.
    pub fn begin(
        by: &ByPlugin,
        slot: Slot,
        (_consent, tables): (&Consent, &Tables),
    ) -> Result<Self, OauthError> {
        let signing = tables.begin_sign_in(by, slot)?;
        let code = signing.code().clone();
        let effects = tables.effects().clone();
        Ok(Self {
            slot,
            code,
            waiting: Box::new(move |wait| signing.finish(&effects, wait)),
        })
    }

    #[must_use]
    pub fn slot(&self) -> Slot {
        self.slot
    }

    #[must_use]
    pub fn code(&self) -> &DeviceCode {
        &self.code
    }

    /// Waits for the owner, then keeps the grant; `wait` sleeps between polls.
    ///
    /// # Errors
    /// The provider's refusal, or the expiry of the code.
    pub fn finish(self, wait: &dyn Fn(Duration)) -> Result<(), OauthError> {
        (self.waiting)(wait)
    }
}
