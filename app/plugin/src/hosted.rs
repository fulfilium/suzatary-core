//! A component loaded in the world it exports.

use suzatary_services::plugin::World;

use crate::{MailSource, Sink, Source};

/// A component that passed [`crate::Host::load_hosted`].
pub enum Hosted {
    /// A `source`: `sync` from a cursor.
    Source(Source),
    /// A `mailbox`: `pull` of an ask from a cursor.
    Mailbox(MailSource),
    /// A `sink`: `render` of an object.
    Sink(Sink),
}

impl Hosted {
    /// The world it was loaded in.
    #[must_use]
    pub fn world(&self) -> World {
        match self {
            Hosted::Source(_) => World::Source,
            Hosted::Mailbox(_) => World::Mailbox,
            Hosted::Sink(_) => World::Sink,
        }
    }

    /// The version of the contract it is linked at.
    #[must_use]
    pub fn contract(&self) -> &'static str {
        match self {
            Hosted::Source(source) => source.contract(),
            Hosted::Mailbox(mail) => mail.contract(),
            Hosted::Sink(sink) => sink.contract(),
        }
    }
}
