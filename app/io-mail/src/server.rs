//! How the box reaches an account's own IMAP server, for `mail idle` and for its Junk.

use suzatary_mail::mail::account::{ByPlugin, MailAccount, Sync};

pub enum Server {
    /// The box's own grant for a Microsoft account, through a [`crate::dial::Dial`].
    Dialled,
    /// The account's plugin table: its `imap` grant, or its component.
    Plugged(ByPlugin),
}

impl Server {
    /// `None` for an account the box reaches no IMAP server of.
    #[must_use]
    pub fn of(account: &MailAccount) -> Option<Self> {
        match &account.sync {
            Sync::MsImap(_) => Some(Self::Dialled),
            Sync::Plugin(plugged) => Some(Self::Plugged(plugged.clone())),
            Sync::Gmail | Sync::Google | Sync::Proton(_) => None,
        }
    }
}
