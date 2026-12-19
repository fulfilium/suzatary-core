//! What runs a declared `[[plugins]]` table, and so which register says how it fares.

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::PluginName;
use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::account_email::AccountEmail;

/// The world a component implements, by the function it exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum World {
    /// Exports `sync`.
    Source,
    /// Exports `pull`.
    Mailbox,
    /// Exports `render`.
    Sink,
    /// Exports `ask`.
    Lookup,
}

/// What runs a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// A mail account's reader: `suzatary sync` runs it, and its health is the account's.
    Reader(AccountEmail),
    /// A source: the `plugin sync` timer runs it.
    Source,
    /// A sink: a delivery runs it, and each delivery records its outcome.
    Sink,
    /// A lookup: a reader's question runs it, and each answer records its outcome.
    Asked,
    /// A mailbox that no account reads, so nothing runs it.
    Unread,
}

impl Role {
    /// The reader role of `table`, when an account names it.
    #[must_use]
    pub fn reading(table: &PluginName, accounts: &[MailAccount]) -> Option<Self> {
        accounts.iter().find_map(|account| {
            let by = account.plugin()?;
            (by.plugin == table.as_str()).then(|| Self::Reader(account.email.clone()))
        })
    }

    /// The role of a table no account reads, from the world its bundle exports.
    #[must_use]
    pub const fn in_world(world: World) -> Self {
        match world {
            World::Source => Self::Source,
            World::Sink => Self::Sink,
            World::Lookup => Self::Asked,
            World::Mailbox => Self::Unread,
        }
    }

    /// The register of `table`'s health: its account's for a reader, its own for the rest.
    #[must_use]
    pub fn key(&self, table: &PluginName) -> SourceKey {
        match self {
            Self::Reader(account) => SourceKey::Mail(account.clone()),
            Self::Source | Self::Sink | Self::Asked | Self::Unread => {
                SourceKey::Plugin(table.clone())
            }
        }
    }

    /// What runs the table, as a sentence says it.
    #[must_use]
    pub const fn runner(&self) -> &'static str {
        match self {
            Self::Reader(_) => "a mail account's reader, which `suzatary sync` runs",
            Self::Source => "a source, which `plugin sync` runs",
            Self::Sink => "a sink, which a delivery runs",
            Self::Asked => "a lookup, which a reader's question runs",
            Self::Unread => "a mailbox no account reads, so nothing runs it",
        }
    }
}
