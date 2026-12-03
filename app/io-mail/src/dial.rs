//! How a Microsoft account's IMAP server is reached: a [`Dial`] yields the connected stream and the
//! grant, and each caller chooses what to sign in as, a read-only
//! [`suzatary_plugin::imap::Session`] or, for the routine pull alone, a
//! [`suzatary_plugin::imap::Marking`].

use std::io::{Read, Write};

use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::imap::ImapError;
use suzatary_mail::mail::oauth::Imap;
use suzatary_plugin::imap::{Connected, Endpoint, Reach, TlsStream, Trust, XOAuth2};

use crate::oauth::TokenStore;

pub const OUTLOOK_HOST: &str = "outlook.office365.com";
/// Implicit TLS.
pub const OUTLOOK_PORT: u16 = 993;

pub trait Dial {
    type Stream: Read + Write;

    /// [`ImapError::NeedsLogin`] when only a sign-in mends the account.
    fn dial(&self, account: &MailAccount) -> Result<(Connected<Self::Stream>, XOAuth2), ImapError>;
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

impl Dial for Granted {
    type Stream = TlsStream;

    fn dial(&self, account: &MailAccount) -> Result<(Connected<TlsStream>, XOAuth2), ImapError> {
        let token = self
            .tokens
            .access::<Imap>(account)
            .map_err(|failed| ImapError::Unauthorised(failed.to_string()))?
            .required()
            .map_err(ImapError::NeedsLogin)?;
        let endpoint = Endpoint::new(OUTLOOK_HOST, OUTLOOK_PORT, Reach::Public, Trust::Roots)?;
        Ok((
            endpoint.connect()?,
            XOAuth2::new(account.email.as_str(), token),
        ))
    }
}
