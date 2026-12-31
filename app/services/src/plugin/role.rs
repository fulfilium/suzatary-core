//! What runs a declared `[[plugins]]` table, and so which register says how it fares.

use std::collections::BTreeSet;

use super::{Allowed, Manifest, Release};
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, PluginName};
use suzatary_mail::mail::account::Roster;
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
    /// A mailbox that no account reads, so nothing runs it.
    Unread,
}

impl Role {
    /// What runs `table`: the account that names it, else the world of the bundle it pins. A
    /// table whose bundle `release` does not hold is a source's, since the `plugin sync` timer
    /// tries to load it and records why it could not.
    #[must_use]
    pub fn of(table: &Manifest, accounts: &Roster, release: &Release) -> Self {
        Self::reading(table.name(), accounts).unwrap_or_else(|| {
            release
                .world(table.pin())
                .map_or(Self::Source, Self::in_world)
        })
    }

    /// The reader role of `table`, when an account names it.
    #[must_use]
    pub fn reading(table: &PluginName, accounts: &Roster) -> Option<Self> {
        accounts.accounts().iter().find_map(|account| {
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
            World::Mailbox => Self::Unread,
        }
    }

    /// The register of `table`'s health in the use this role makes of it: its account's syncs, its
    /// runs or its deliveries. `None` for a table that nothing runs.
    #[must_use]
    pub fn key(&self, table: &PluginName) -> Option<SourceKey> {
        match self {
            Self::Reader(account) => Some(SourceKey::Mail(account.clone())),
            Self::Source => Some(SourceKey::Plugin(table.clone())),
            Self::Sink => Some(SourceKey::Delivery(table.clone())),
            Self::Unread => None,
        }
    }

    /// The register of what `plugin` does with `credential`: a source's fetches of its link, and
    /// the table's own register in every other role.
    #[must_use]
    pub fn key_of(&self, plugin: &Allowed, credential: &CredentialName) -> Option<SourceKey> {
        match self {
            Self::Source => Some(plugin.link(credential)),
            Self::Reader(_) | Self::Sink | Self::Unread => self.key(plugin.name()),
        }
    }

    /// Every register `table` may have been recorded under where its bundle is not in hand to say
    /// its use.
    #[must_use]
    pub fn any_key(table: &Allowed) -> BTreeSet<SourceKey> {
        [Self::Source, Self::Sink]
            .into_iter()
            .flat_map(|role| role.keys(table))
            .collect()
    }

    /// Every register a table in this role writes.
    #[must_use]
    pub fn keys(&self, plugin: &Allowed) -> BTreeSet<SourceKey> {
        let links = (plugin.credentials()).filter_map(|credential| self.key_of(plugin, credential));
        self.key(plugin.name()).into_iter().chain(links).collect()
    }

    /// What runs the table, as a sentence says it.
    #[must_use]
    pub const fn runner(&self) -> &'static str {
        match self {
            Self::Reader(_) => "a mail account's reader, which `suzatary sync` runs",
            Self::Source => "a source, which `plugin sync` runs",
            Self::Sink => "a sink, which a delivery runs",
            Self::Unread => "a mailbox no account reads, so nothing runs it",
        }
    }
}
