//! The tables of the instance file connections are read from.

use std::collections::{BTreeMap, BTreeSet};

use super::{Connection, Key, Params, Table, Template, TemplateId};
use suzatary_base::drive_path::DrivePath;
use suzatary_base::sender::Sender;
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_health::health::{Label, Refused, SourceKey};
use suzatary_mail::mail::account::{MailAccount, Roster, Sync};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_services::plugin::{Account, Manifest, Release, Role};

/// The parsed instance tables that connections are read from; the file's editor must agree with
/// this value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// `[[mail.accounts]]`.
    pub accounts: Roster,
    /// `[[plugins]]`, each name once.
    pub plugins: Vec<Manifest>,
    /// `[secretary] drive_allow`.
    pub drive: Vec<DrivePath>,
    /// `[notify] fcm_sender`.
    pub sender: Option<Sender>,
    /// The bundles the box's release ships: which `[[plugins]]` tables are a template's links,
    /// and what a plugin's first table is pinned to.
    pub release: Release,
}

#[cfg(any(test, feature = "nothing"))]
pub use suzatary_services::plugin::ICS_BUNDLE;

#[cfg(any(test, feature = "nothing"))]
impl Declared {
    /// Test support: tables that hold nothing, read under a release that ships the calendar.
    #[must_use]
    pub fn shipping_the_calendar() -> Self {
        Self {
            release: Release::default().shipping(ICS_BUNDLE),
            ..Self::default()
        }
    }
}

impl Declared {
    /// The connection these tables hold under `connection`'s key. A bundle's connection read
    /// without the release, as a stored act reads, is keyed by the release's words first.
    #[must_use]
    pub fn holding(&self, connection: &Connection) -> Option<Connection> {
        let key = connection.clone().shipped(&self.release).ok()?.key();
        self.connections().remove(&key)
    }

    /// Every register these tables are read from or delivered through, each in the use the tables
    /// make of it now. A device is declared by its trusted key and no table.
    #[must_use]
    pub fn sources(&self) -> BTreeSet<SourceKey> {
        let accounts = self.accounts.accounts().iter();
        let tables = self.plugins.iter().flat_map(|manifest| {
            Role::of(manifest, &self.accounts, &self.release).keys(manifest.allowed())
        });
        accounts
            .map(|account| SourceKey::Mail(account.email.clone()))
            .chain(tables)
            .chain((!self.drive.is_empty()).then_some(SourceKey::Drive))
            .collect()
    }

    /// Every register a clean-up keeps: those of [`Self::sources`], and each register of a table
    /// whose bundle is not in hand, since what cannot be read now may be a sink whose deliveries
    /// are the only record of it.
    #[must_use]
    pub fn held(&self) -> BTreeSet<SourceKey> {
        let unread = (self.plugins.iter())
            .filter(|table| self.release.world(table.pin()).is_none())
            .flat_map(|table| Role::any_key(table.allowed()));
        self.sources().into_iter().chain(unread).collect()
    }

    /// Every connection these tables hold, plus the data repository, which every deployment has.
    #[must_use]
    pub fn connections(&self) -> BTreeMap<Key, Connection> {
        let made = |template: Template, params: Params| Connection::new(template, params).ok();
        let mut connections = vec![made(TemplateId::GitRemote.template(), Params::Nothing)];
        connections.extend(self.drive.iter().map(|folder| {
            made(
                TemplateId::DriveCli.template(),
                Params::Folder(folder.clone()),
            )
        }));
        connections.extend(self.sender.iter().map(|sender| {
            made(
                TemplateId::FcmSender.template(),
                Params::Sender(sender.clone()),
            )
        }));
        connections.extend(
            (self
                .accounts
                .accounts()
                .iter()
                .filter_map(super::proton_connection))
            .map(|params| made(TemplateId::Proton.template(), params)),
        );
        for manifest in &self.plugins {
            let bundle = TemplateId::Bundle(manifest.name().clone());
            if let Ok(template) = super::template(&self.release, &bundle) {
                connections.extend(
                    self.links(manifest.name())
                        .into_iter()
                        .map(|label| made(template.clone(), Params::Label(label))),
                );
            }
        }
        connections.extend(
            (self.accounts.accounts().iter())
                .filter_map(|account| self.plugin_connection(account))
                .map(|(template, params)| made(template, params)),
        );
        connections.push(made(TemplateId::Model.template(), Params::Nothing));
        connections
            .into_iter()
            .flatten()
            .map(|connection| (connection.key(), connection))
            .collect()
    }

    /// The account a plugin reads, as the template its table's bundle's setup declares: the
    /// option the table was written for is the one whose table equals the one held.
    fn plugin_connection(&self, account: &MailAccount) -> Option<(Template, Params)> {
        let Sync::Plugin(by) = &account.sync else {
            return None;
        };
        let table = PluginName::parse(&by.plugin).ok()?;
        let held = self.manifest(&table)?;
        let bundle = TemplateId::Bundle(held.pin().from.bundle().clone());
        let template = super::template(&self.release, &bundle).ok()?;
        let Table::Plugin(fragment, setup) = &template.table else {
            return None;
        };
        // The option is read from the grants' flows alone, so a repin or an edit of another
        // field does not hide the account.
        let matches = |option: Option<&str>| {
            fragment
                .account_manifest(&self.release, setup, (&table, option))
                .is_ok_and(|written| {
                    written.allowed().grants().all(|grant| {
                        held.allowed()
                            .granted(grant.name().as_str())
                            .is_some_and(|kept| kept.flow() == grant.flow())
                    })
                })
        };
        let email = account.email.address().clone();
        let params = match &setup.choice {
            Some(choice) => Params::Plugin {
                email,
                choice: choice
                    .options
                    .iter()
                    .find(|option| matches(Some(option)))?
                    .clone(),
            },
            None if matches(None) => Params::Address(email),
            None => return None,
        };
        Some((template, params))
    }

    fn links(&self, plugin: &PluginName) -> Vec<Label> {
        let Some(manifest) = self.manifest(plugin) else {
            return Vec::new();
        };
        manifest
            .allowed()
            .credentials()
            .filter_map(|name| Label::of_suffix(name.label()).ok())
            .collect()
    }

    /// The table named `plugin`, with what runs it.
    pub(super) fn running(&self, plugin: &PluginName) -> Option<(&Manifest, Role)> {
        let table = self.manifest(plugin)?;
        Some((table, Role::of(table, &self.accounts, &self.release)))
    }

    fn manifest(&self, plugin: &PluginName) -> Option<&Manifest> {
        self.plugins
            .iter()
            .find(|manifest| manifest.name() == plugin)
    }

    /// The name of the table that reads the account `email`, if a plugin reads it.
    #[must_use]
    pub fn table_of(&self, email: &str) -> Option<&str> {
        let by = self.accounts.named(email)?.plugin()?;
        Some(by.plugin.as_str())
    }

    /// The name of a new table of `bundle`: the bundle's own, else the bundle's followed by the
    /// least number from 2 that no table holds. `None` only when no such name fits a plugin name.
    #[must_use]
    pub fn new_table(&self, bundle: &PluginName) -> Option<PluginName> {
        let numbered = (2..=self.plugins.len() + 1)
            .filter_map(|n| PluginName::parse(&format!("{bundle}{n}")).ok());
        std::iter::once(bundle.clone())
            .chain(numbered)
            .find(|name| self.manifest(name).is_none())
    }

    /// A plugin's first table is pinned to the bundle the release ships.
    ///
    /// # Errors
    /// [`Refused::Template`] for a bundle the release offers no setup of, [`Refused::Duplicate`]
    /// for a key already held, [`Refused::NoBundle`] for a plugin the release ships no bundle of,
    /// and the refusal the file would get for the table it would
    /// leave.
    pub fn with(&self, connection: &Connection) -> Result<Self, Refused> {
        let connection = &connection.clone().shipped(&self.release)?;
        let key = connection.key();
        let mut next = self.clone();
        match self.connections().get(&key) {
            None => {}
            Some(_) => return Err(Refused::Duplicate(connection.called())),
        }
        match (&connection.template().table, connection.params()) {
            (Table::Link(fragment), Params::Label(_)) => {
                let name = link_name(connection)?;
                match next
                    .plugins
                    .iter_mut()
                    .find(|held| *held.name() == fragment.plugin)
                {
                    Some(held) => *held = held.with_link(&name)?,
                    None => next
                        .plugins
                        .push(fragment.manifest(&self.release)?.with_link(&name)?),
                }
            }
            (Table::Plugin(fragment, setup), Params::Plugin { email, choice }) => {
                next.add_plugin_account(connection, (fragment, setup), (email, Some(choice)))?;
            }
            (Table::Plugin(fragment, setup), Params::Address(email)) => {
                next.add_plugin_account(connection, (fragment, setup), (email, None))?;
            }
            (Table::Proton, params) => {
                next.add_account(super::proton_account(params)?)?;
            }
            (Table::Folder, Params::Folder(folder)) => next.drive.push(folder.clone()),
            (Table::Sender, Params::Sender(sender)) => next.sender = Some(sender.clone()),
            (table, _) => return Err(unwritten(connection, table)),
        }
        Ok(next)
    }

    /// Adds the table of a plugin account and the roster entry that names it.
    fn add_plugin_account(
        &mut self,
        connection: &Connection,
        (fragment, setup): (&super::Fragment, &Account),
        (email, choice): (&EmailAddress, Option<&str>),
    ) -> Result<(), Refused> {
        let table = self
            .new_table(&fragment.plugin)
            .ok_or_else(|| Refused::Unwritten {
                template: connection.id().as_str().to_owned(),
                why: "no name is left for another table of that plugin",
            })?;
        self.plugins
            .push(fragment.account_manifest(&self.release, setup, (&table, choice))?);
        self.add_account(super::Fragment::account_entry(
            &table,
            email,
            setup.kept_for(choice),
        ))
    }

    fn add_account(&mut self, account: MailAccount) -> Result<(), Refused> {
        self.accounts = (self.accounts.clone().with(account))
            .map_err(|refused| Refused::Roster(refused.to_string()))?;
        Ok(())
    }

    /// A plugin's manifest stays when its last link goes, because a template's table cannot be
    /// told from one the person wrote.
    pub fn without(&self, connection: &Connection) -> Result<Self, Refused> {
        let connection = &connection.clone().shipped(&self.release)?;
        let key = connection.key();
        if !self.connections().contains_key(&key) {
            return Err(Refused::Absent(connection.called()));
        }
        let mut next = self.clone();
        match &connection.template().table {
            Table::Link(fragment) => {
                let name = link_name(connection)?;
                for held in &mut next.plugins {
                    if *held.name() == fragment.plugin {
                        *held = held.without_credential(&name);
                    }
                }
            }
            Table::Proton => next.accounts = next.accounts.without(&key.name),
            Table::Plugin(..) => {
                let read_by = self.table_of(&key.name);
                next.accounts = next.accounts.without(&key.name);
                next.plugins
                    .retain(|held| Some(held.name().as_str()) != read_by);
            }
            Table::Folder => next.drive.retain(|folder| folder.to_string() != key.name),
            Table::Sender => next.sender = None,
            table @ (Table::Always | Table::Model) => {
                return Err(unwritten(connection, table));
            }
        }
        Ok(next)
    }

    pub fn with_origin(&self, plugin: &PluginName, origin: &Origin) -> Result<Self, Refused> {
        let held = self
            .manifest(plugin)
            .ok_or_else(|| Refused::NoPlugin(plugin.to_string()))?;
        let widened = held.with_origin(origin.clone());
        let mut next = self.clone();
        for manifest in &mut next.plugins {
            if manifest.name() == plugin {
                *manifest = widened.clone();
            }
        }
        Ok(next)
    }
}

fn link_name(connection: &Connection) -> Result<String, Refused> {
    connection
        .secrets()
        .into_iter()
        .next()
        .ok_or_else(|| Refused::Params {
            template: connection.id().as_str().to_owned(),
            wanted: connection.template().shape().wanted(),
        })
}

fn unwritten(connection: &Connection, table: &Table) -> Refused {
    Refused::Unwritten {
        template: connection.id().as_str().to_owned(),
        why: match table {
            Table::Always => "every deployment has exactly one data repository",
            Table::Model => "every deployment runs its model, and its sign-in is its own card",
            Table::Link(_) | Table::Proton | Table::Plugin(..) | Table::Folder | Table::Sender => {
                "its parameters are not of the shape its table reads"
            }
        },
    }
}
