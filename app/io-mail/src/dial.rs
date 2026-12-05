//! How a Microsoft account's IMAP server is reached: a [`Dial`] yields a [`Dialled`] account, the
//! connection the box's read grant admitted and the token to sign in with, and each caller
//! chooses what to sign in as, a read-only [`Session`] or, for the routine pull alone, a
//! [`Marking`].

use std::convert::Infallible;
use std::io::{Read, Write};

use suzatary_base::capability::{ImapToken, Secret};
use suzatary_grant::Flow;

use suzatary_health::health::plugin::PluginName;
use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::imap::ImapError;
use suzatary_mail::mail::oauth::Imap;
use suzatary_plugin::imap::{
    Connected, Endpoint, Marking, Reach, Session, SessionError, TlsStream, Trust,
};
use suzatary_services::plugin::{Grant, Places};

use crate::oauth::{TokenStore, device_code};

pub const OUTLOOK_HOST: &str = "outlook.office365.com";
/// Implicit TLS.
pub const OUTLOOK_PORT: u16 = 993;

/// The box's read grant on Microsoft's IMAP server. Its value is still kept in the token store's
/// `imap` slot, by account, until the Microsoft bundle names it.
const OUTLOOK_GRANT: &str = "PLUGIN_MICROSOFT_IMAP";

pub trait Dial {
    type Stream: Read + Write;

    /// [`ImapError::NeedsLogin`] when only a sign-in mends the account.
    fn dial(&self, account: &MailAccount) -> Result<Dialled<Self::Stream>, ImapError>;
}

/// An account's connection, which its read grant admitted, with the token it signs in with.
pub struct Dialled<S> {
    connected: Connected<S>,
    user: String,
    token: ImapToken,
}

/// Microsoft's IMAP endpoint over TLS, on a token minted silently from the account's grant or not
/// at all.
#[derive(Debug, Clone)]
pub struct Granted {
    tokens: TokenStore,
}

impl Granted {
    #[must_use]
    pub fn new(tokens: TokenStore) -> Self {
        Self { tokens }
    }
}

/// Microsoft's endpoint, and the box's grant to read on it.
///
/// # Errors
/// [`ImapError::Unopened`] if the declaration does not hold.
pub fn outlook() -> Result<(Endpoint, Grant), ImapError> {
    let server = format!("{OUTLOOK_HOST}:{OUTLOOK_PORT}");
    let grant = Places::parse(OUTLOOK_GRANT, Some(&server), None, &[])
        .and_then(|places| {
            let read = ["read".to_owned()];
            let microsoft = PluginName::known("microsoft");
            let flow = Flow::DeviceCode(device_code::<Imap>(OUTLOOK_GRANT)?);
            Grant::declare(&microsoft, OUTLOOK_GRANT, flow, &read, places)
        })
        .map_err(|error| ImapError::Unopened(error.to_string()))?;
    let endpoint = Endpoint::new(OUTLOOK_HOST, OUTLOOK_PORT, Reach::Public, Trust::Roots)?;
    Ok((endpoint, grant))
}

impl Dial for Granted {
    type Stream = TlsStream;

    fn dial(&self, account: &MailAccount) -> Result<Dialled<TlsStream>, ImapError> {
        let token = self
            .tokens
            .access::<Imap>(account)
            .map_err(|failed| ImapError::Unauthorised(failed.to_string()))?
            .required()
            .map_err(ImapError::NeedsLogin)?;
        let (endpoint, grant) = outlook()?;
        Ok(Dialled::new(
            endpoint.connect(&grant)?,
            &account.email,
            token,
        ))
    }
}

impl<S: Read + Write> Dialled<S> {
    #[must_use]
    pub fn new(connected: Connected<S>, user: &AccountEmail, token: ImapToken) -> Self {
        Self {
            connected,
            user: user.to_string(),
            token,
        }
    }

    pub fn session(self) -> Result<Session<S>, SessionError> {
        let Self {
            connected,
            user,
            token,
        } = self;
        Session::sign_in(connected, &user, |_| {
            Ok::<_, Infallible>(Some(secret(&token)))
        })
    }

    pub fn marking(self) -> Result<Marking<S>, SessionError> {
        let Self {
            connected,
            user,
            token,
        } = self;
        Marking::sign_in(connected, &user, |_| {
            Ok::<_, Infallible>(Some(secret(&token)))
        })
    }
}

fn secret(token: &ImapToken) -> Secret {
    token.secret().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_s_outlook_grant_holds() {
        assert!(outlook().is_ok());
    }
}
