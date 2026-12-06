//! A component loaded in the world it exports.

use crate::{MailSource, Source};

/// A component that passed [`crate::Host::load_hosted`].
pub enum Hosted {
    /// A `source`: `sync` from a cursor.
    Source(Source),
    /// A `mailbox`: `pull` of an ask from a cursor.
    Mailbox(MailSource),
}

impl Hosted {
    /// The version of the contract it is linked at.
    #[must_use]
    pub fn contract(&self) -> &'static str {
        match self {
            Hosted::Source(source) => source.contract(),
            Hosted::Mailbox(mail) => mail.contract(),
        }
    }
}
