//! A device-code sign-in that has begun, at whichever door the account signs in at.

use std::time::Duration;

use suzatary_google::calendar::Provider;
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Sync};
use suzatary_mail::mail::oauth::{Consent, DeviceCode, OauthError, Protocol};
use suzatary_mail::mail::slot::Slot;

use crate::oauth::{AtProtocol, Pending, TokenStore, at_slot};
use crate::tables::Tables;

/// What waits for the owner at one door, and keeps the grant when the owner has signed in.
type Waiting = Box<dyn FnOnce(&dyn Fn(Duration)) -> Result<(), OauthError> + Send>;

/// A device flow whose code the provider issued: what to show the owner, and the wait for the owner
/// that keeps the grant where its door keeps it.
pub struct Signing {
    slot: Slot,
    code: DeviceCode,
    waiting: Waiting,
}

/// Where a Microsoft account signs in: its token file, or the grant its plugin table declares.
#[derive(Debug, Clone, Copy)]
pub enum Door<'a> {
    TokenStore,
    Table(&'a ByPlugin),
}

impl<'a> Door<'a> {
    /// The door of `account`, or `None` for an account that is not Microsoft's.
    #[must_use]
    pub fn of(account: &'a MailAccount, tables: &Tables) -> Option<Self> {
        match &account.sync {
            Sync::MsImap(_) => Some(Door::TokenStore),
            Sync::Plugin(by) if Provider::is_microsoft(&account.sync, tables.manifests()) => {
                Some(Door::Table(by))
            }
            Sync::Plugin(_) | Sync::Google | Sync::Gmail | Sync::Proton(_) => None,
        }
    }
}

impl Signing {
    /// Asks the provider of `account`'s `slot` for a code at `door`.
    ///
    /// # Errors
    /// The provider's refusal, among them [`OauthError::AdminApproval`], or the door's own: an
    /// account the token store does not know as Microsoft's, or a table with no such grant.
    pub fn begin(
        door: Door<'_>,
        account: &MailAccount,
        slot: Slot,
        (consent, tokens, tables): (&Consent, &TokenStore, &Tables),
    ) -> Result<Self, OauthError> {
        match door {
            Door::TokenStore => at_slot(
                slot,
                AtStore {
                    slot,
                    tokens,
                    consent,
                    account,
                },
            ),
            Door::Table(by) => {
                let signing = tables.begin_sign_in(by, slot)?;
                let code = signing.code().clone();
                let effects = tables.effects().clone();
                Ok(Self {
                    slot,
                    code,
                    waiting: Box::new(move |wait| signing.finish(&effects, wait)),
                })
            }
        }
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

struct AtStore<'a> {
    slot: Slot,
    tokens: &'a TokenStore,
    consent: &'a Consent,
    account: &'a MailAccount,
}

impl AtProtocol for AtStore<'_> {
    type Out = Result<Signing, OauthError>;

    fn at<P: Protocol + Send + 'static>(self) -> Self::Out
    where
        Pending<P>: Send,
    {
        let (code, pending) = self
            .tokens
            .begin_device_flow::<P>(self.consent, self.account)?;
        Ok(Signing {
            slot: self.slot,
            code,
            waiting: Box::new(move |wait| pending.finish(wait)),
        })
    }
}
