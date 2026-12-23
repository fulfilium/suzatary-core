//! Which service keeps an account's calendars.

use suzatary_mail::mail::account::Sync;
use suzatary_services::plugin::Manifest;

/// A service the box reads calendars from and writes events to. Each writes its occurrences into
/// the one calendar store, as its own actor and under its own calendar names.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Google,
    Microsoft,
}

impl Provider {
    pub const ALL: [Self; 2] = [Provider::Google, Provider::Microsoft];

    /// The actor its occurrences are written as, which names their calendars
    /// (`PLUGIN_<ACTOR>_…`).
    #[must_use]
    pub const fn actor(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::Microsoft => "microsoft",
        }
    }

    /// What the owner calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Provider::Google => "Google",
            Provider::Microsoft => "Microsoft",
        }
    }

    /// The one word it is spelt by in a stored act and in `propose_act`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        self.actor()
    }

    /// The provider spelt `word`.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.word() == word)
    }

    /// The directory name of the bundle that reads this provider's calendars.
    #[must_use]
    pub(crate) const fn calendar_bundle(self) -> &'static str {
        match self {
            Provider::Google => "googlecalendar",
            Provider::Microsoft => "graphcalendar",
        }
    }

    /// The directory names of the plugin bundles that serve this provider.
    #[must_use]
    pub const fn bundles(self) -> [&'static str; 2] {
        [
            self.calendar_bundle(),
            match self {
                Provider::Google => "gmail",
                Provider::Microsoft => "microsoftmail",
            },
        ]
    }

    /// The directory name of the bundle whose sink inserts an event into this provider's calendar.
    #[must_use]
    pub const fn insert_bundle(self) -> &'static str {
        match self {
            Provider::Google => "googlecalendarinsert",
            Provider::Microsoft => "graphcalendarinsert",
        }
    }

    /// The table of this provider's calendar bundle that reads the calendars of `sync`'s account.
    /// See `table_of`.
    #[must_use]
    pub fn calendar_table<'t>(self, sync: &Sync, tables: &'t [Manifest]) -> Option<&'t Manifest> {
        Self::table_of(self.calendar_bundle(), sync, tables)
    }

    /// The table of this provider's insert bundle that inserts into the calendar of `sync`'s
    /// account. See `table_of`.
    #[must_use]
    pub fn insert_table<'t>(self, sync: &Sync, tables: &'t [Manifest]) -> Option<&'t Manifest> {
        Self::table_of(self.insert_bundle(), sync, tables)
    }

    /// The table of `bundle` that serves the account of `sync`: one that names a grant the
    /// account's own mail table declares, as the bundle's README spells it. The grant is the key,
    /// so an account whose calendar is on Google and whose mail is on another provider is found
    /// through the mail table's Google grant. `None` for an account no plugin reads, or that no
    /// table of `bundle` serves.
    fn table_of<'t>(bundle: &str, sync: &Sync, tables: &'t [Manifest]) -> Option<&'t Manifest> {
        let Sync::Plugin(by) = sync else {
            return None;
        };
        let mail = tables
            .iter()
            .find(|table| table.name().as_str() == by.plugin)?;
        tables.iter().find(|table| {
            table.pin().from.bundle().as_str() == bundle
                && (table.allowed().grants())
                    .any(|grant| mail.allowed().granted(grant.name().as_str()).is_some())
        })
    }

    /// The provider whose calendars `table` reads: the one whose `calendar_bundle` the table runs.
    /// `None` for a mail table, which keeps no calendar of its own.
    #[must_use]
    pub fn reading(table: &Manifest) -> Option<Self> {
        Self::of_table(table)
            .filter(|provider| table.pin().from.bundle().as_str() == provider.calendar_bundle())
    }

    /// The provider whose calendars a plugin table keeps: the one whose `bundles` list the table's
    /// bundle directory name, whatever the table is named. A bundle in no list has no provider.
    #[must_use]
    pub(crate) fn of_table(table: &Manifest) -> Option<Self> {
        let bundle = table.pin().from.bundle().as_str();
        Self::ALL
            .into_iter()
            .find(|provider| provider.bundles().contains(&bundle))
    }

    /// Whether the account's calendars are Microsoft's: it signs in to Microsoft over IMAP, or the
    /// table of `tables` that reads it runs a bundle that `Provider::bundles` lists for Microsoft.
    #[must_use]
    pub fn is_microsoft(sync: &Sync, tables: &[Manifest]) -> bool {
        match sync {
            Sync::Plugin(by) => (tables.iter())
                .find(|table| table.name().as_str() == by.plugin)
                .and_then(Self::of_table)
                .is_some_and(|provider| provider == Provider::Microsoft),
            Sync::Proton(_) => false,
        }
    }

    /// The provider an event for an account goes to when its proposal names none: where the
    /// account's mail is. A plugin table that names no provider is Google, as a Gmail account is.
    #[must_use]
    pub fn home(sync: &Sync, tables: &[Manifest]) -> Self {
        if Self::is_microsoft(sync, tables) {
            Provider::Microsoft
        } else {
            Provider::Google
        }
    }
}
