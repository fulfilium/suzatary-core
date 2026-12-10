//! The owner's sign-in of an authorization-code grant: the consent page the owner is sent to, and
//! the grant the provider's callback gives back, kept under the grant's own name and no other.

use std::collections::BTreeSet;

use suzatary_grant::{AuthCode, Client, Code, KeptGrant, State, Verifier};
use suzatary_health::health::plugin::CredentialName;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::oauth::OauthError;
use suzatary_services::plugin::Grant;

use crate::bearer::kept_client;
use crate::sign_in::ask;
use crate::{Effects, Rotated};

/// A consent begun for one account of one grant, waiting for the provider's callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeSignIn {
    grant: CredentialName,
    flow: AuthCode,
    client: Client,
    asked: BTreeSet<String>,
    account: EmailAddress,
    redirect: String,
    verifier: Verifier,
}

/// What a callback kept: the parts the grant holds, and the parts asked for that it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub parts: BTreeSet<String>,
    pub left_out: BTreeSet<String>,
}

impl CodeSignIn {
    /// The consent of `grant` for `asked` parts, bound to `state` and to the challenge of
    /// `verifier`, with the link the owner's browser is sent to. The client is read from the two
    /// names the flow declares.
    ///
    /// # Errors
    /// [`OauthError::Refused`] naming a grant whose flow is no authorization code, a client the
    /// store does not hold or a part the flow does not declare.
    pub fn begin(
        grant: &Grant,
        asked: BTreeSet<String>,
        (account, redirect): (&EmailAddress, &str),
        (state, verifier): (&State, Verifier),
        effects: &Effects,
    ) -> Result<(Self, String), OauthError> {
        let refused = |why: String| OauthError::Refused {
            code: "grant".to_owned(),
            description: why,
        };
        let suzatary_grant::Flow::AuthCode(flow) = grant.flow() else {
            return Err(refused(format!(
                "{} does not sign in with an authorization code",
                grant.name()
            )));
        };
        let client =
            kept_client(flow, grant.name(), effects).map_err(|unset| refused(unset.to_string()))?;
        let link = flow
            .authorize(
                &client.id,
                redirect,
                (state, &verifier.challenge()),
                asked.iter().map(String::as_str),
                account,
            )
            .map_err(|unknown| refused(unknown.to_string()))?;
        let begun = Self {
            grant: grant.name().clone(),
            flow: (**flow).clone(),
            client,
            asked,
            account: account.clone(),
            redirect: redirect.to_owned(),
            verifier,
        };
        Ok((begun, link))
    }

    #[must_use]
    pub fn account(&self) -> &EmailAddress {
        &self.account
    }

    /// Trades `code` for the grant and keeps its refresh token and parts under the grant's name.
    /// A refused or partial exchange writes nothing: the grant must hold some part asked for.
    ///
    /// # Errors
    /// The provider's refusal, a grant for another account, one holding no part asked for, and a
    /// store that does not take the value.
    pub fn finish(self, code: &Code, effects: &Effects) -> Result<Kept, OauthError> {
        let post = self
            .flow
            .exchange(&self.client, code, &self.verifier, &self.redirect);
        let exchanged = self
            .flow
            .read_exchange(&ask(effects, &post)?, &self.account)?;
        let parts: BTreeSet<String> = exchanged
            .granted
            .intersection(&self.asked)
            .cloned()
            .collect();
        if parts.is_empty() {
            return Err(OauthError::Refused {
                code: "no_part".to_owned(),
                description: format!(
                    "the provider granted none of the {} the box asked for",
                    self.asked.iter().cloned().collect::<Vec<_>>().join(", ")
                ),
            });
        }
        let kept = KeptGrant {
            parts: parts.iter().cloned().collect(),
            refresh: exchanged.refresh,
        };
        effects
            .secrets
            .keep(Rotated::new(self.grant, kept.print()))
            .map_err(|failed| OauthError::Unreadable {
                step: "stored grant",
                why: failed.to_string(),
            })?;
        Ok(Kept {
            left_out: self.asked.difference(&parts).cloned().collect(),
            parts,
        })
    }
}
