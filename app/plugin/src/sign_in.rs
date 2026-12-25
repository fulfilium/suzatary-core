//! The owner's sign-in of a device-code grant: the code the owner types at the provider's page,
//! and the refresh token the provider then gives, kept under the grant's own name and no other.

use std::time::Duration;

use suzatary_grant::{Flow, Refreshed};
use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::oauth::{
    Answered, DeviceCode, FormPost, OauthError, Polled, pending, poll_until, read_device_code,
};
use suzatary_services::plugin::Grant;

use crate::bearer::answer;
use crate::{Effects, Rotated};

/// How long one request of the flow may take.
const REQUEST_WITHIN: Duration = Duration::from_secs(30);

/// A device flow whose code the provider issued for one grant, waiting for the owner.
#[derive(Debug)]
pub struct SignIn {
    grant: CredentialName,
    flow: suzatary_grant::DeviceCode,
    code: DeviceCode,
}

impl SignIn {
    /// Asks the device endpoint of `grant` for a code.
    ///
    /// # Errors
    /// [`OauthError::Refused`] naming a grant whose flow is no device code, or the provider's
    /// refusal, among them [`OauthError::AdminApproval`].
    pub fn begin(grant: &Grant, effects: &Effects) -> Result<Self, OauthError> {
        let Flow::DeviceCode(flow) = grant.flow() else {
            return Err(OauthError::Refused {
                code: "grant".to_owned(),
                description: format!("{} does not sign in with a device code", grant.name()),
            });
        };
        let code = read_device_code(&ask(effects, &flow.begin())?)?;
        Ok(Self {
            grant: grant.name().clone(),
            flow: flow.clone(),
            code,
        })
    }

    /// What the owner is told to type, and where.
    #[must_use]
    pub fn code(&self) -> &DeviceCode {
        &self.code
    }

    /// Polls until the owner has signed in, then keeps the refresh token under the grant's name.
    /// A flow that is refused or expires writes nothing.
    ///
    /// # Errors
    /// The provider's refusal or the expiry of the code, and an answer with no refresh token or a
    /// store that does not take the value.
    pub fn finish(self, effects: &Effects, wait: &dyn Fn(Duration)) -> Result<(), OauthError> {
        let refresh = poll_until(
            &self.code,
            self.grant.as_str(),
            wait,
            || ask(effects, &self.flow.poll(&self.code)),
            |answered, interval| match pending(answered, interval)? {
                Some(wait_seconds) => Ok(Polled::Pending { wait_seconds }),
                None => match Refreshed::read(answered)? {
                    Refreshed::Rotated(_, refresh) => Ok(Polled::Granted(refresh)),
                    Refreshed::Token(_) => Err(OauthError::Unreadable {
                        step: "token",
                        why: "the grant carried no refresh token to store".to_owned(),
                    }),
                    Refreshed::Lapsed { lapse, description } => Err(OauthError::Refused {
                        code: lapse.code().to_owned(),
                        description,
                    }),
                },
            },
        )?;
        effects
            .secrets
            .keep(Rotated::new(self.grant, refresh.secret().clone()))
            .map_err(|failed| OauthError::Unreadable {
                step: "stored grant",
                why: failed.to_string(),
            })
    }
}

pub(crate) fn ask(effects: &Effects, post: &FormPost) -> Result<Answered, OauthError> {
    answer(effects, post, REQUEST_WITHIN).map_err(|refused| OauthError::Refused {
        code: "network".to_owned(),
        description: refused.to_string(),
    })
}
