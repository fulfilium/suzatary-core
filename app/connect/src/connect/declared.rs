//! The tables of the instance file connections are read from.

use std::collections::BTreeMap;

use super::{AccountKind, Channel, Connection, Fragment, Key, Params, Table, Template, TemplateId};
use suzatary_base::drive_path::DrivePath;
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_health::health::{Label, Refused};
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Roster, Sync, slug_of};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::folders::Folders;
use suzatary_services::plugin::{Manifest, Release};

/// The parsed instance tables that connections are read from; the file's editor must agree with
/// this value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// `[[mail.accounts]]`, a roster by construction.
    pub accounts: Vec<MailAccount>,
    /// `[[plugins]]`, each name once.
    pub plugins: Vec<Manifest>,
    /// `[secretary] drive_allow`.
    pub drive: Vec<DrivePath>,
    /// `[notify] channels`.
    pub channels: Vec<Channel>,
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
        connections.extend(
            (self.accounts.iter().filter_map(AccountKind::connection))
                .map(|(kind, params)| made(kind.template().template(), params)),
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
            self.accounts
                .iter()
                .filter_map(|account| self.plugin_connection(account))
                .map(|(template, params)| made(template, params)),
        );
        connections.push(made(TemplateId::Model.template(), Params::Nothing));
        connections.extend(
            self.channels
                .iter()
                .map(|channel| made(channel.template().template(), Params::Nothing)),
        );
        connections
            .into_iter()
            .flatten()
            .map(|connection| (connection.key(), connection))
            .collect()
    }

    /// The account a plugin reads, as the template its bundle's setup declares: the option the
    /// table was written for is the one whose table equals the one held.
    fn plugin_connection(&self, account: &MailAccount) -> Option<(Template, Params)> {
        let Sync::Plugin(by) = &account.sync else {
            return None;
        };
        let plugin = PluginName::parse(&by.plugin).ok()?;
        let held = self.manifest(&plugin)?;
        let template = super::template(&self.release, &TemplateId::Bundle(plugin)).ok()?;
        let Table::Plugin(fragment, setup) = &template.table else {
            return None;
        };
        let origins: Vec<Origin> = held.origins().cloned().collect();
        let written = Fragment {
            plugin: fragment.plugin.clone(),
            origins,
        };
        let choice = setup.choice.options.iter().find(|option| {
            written
                .account_table(&self.release, setup, option)
                .and_then(|table| Manifest::from_table(table).map_err(Refused::from))
                .is_ok_and(|manifest| manifest == *held)
        })?;
        let params = Params::Plugin {
            email: account.email.address().clone(),
            choice: choice.clone(),
        };
        Some((template, params))
    }

    fn links(&self, plugin: &PluginName) -> Vec<Label> {
        let Some(manifest) = self.manifest(plugin) else {
            return Vec::new();
        };
        manifest
            .credentials()
            .filter_map(|name| Label::of_suffix(name.label()).ok())
            .collect()
    }

    fn manifest(&self, plugin: &PluginName) -> Option<&Manifest> {
        self.plugins
            .iter()
            .find(|manifest| manifest.name() == plugin)
    }

    /// A connection that [moves](Connection::moves) the one under its key changes only that
    /// account's sync, so its folder and its mail stay where they are. A plugin's first table is
    /// pinned to the bundle the release ships.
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
            Some(held) if connection.moves(held) => {
                for account in &mut next.accounts {
                    if account.email.as_str() == key.name {
                        account.sync = Sync::Google;
                    }
                }
                return Ok(next);
            }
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
                if self.manifest(&fragment.plugin).is_some() {
                    return Err(Refused::Unwritten {
                        template: connection.id().as_str().to_owned(),
                        why: "the instance file already declares a table of that plugin",
                    });
                }
                let table = fragment.account_table(&self.release, setup, choice)?;
                next.plugins.push(Manifest::from_table(table)?);
                let email = AccountEmail::folded(email);
                next.accounts.push(MailAccount {
                    subdir: slug_of(email.as_str()),
                    email,
                    sync: Sync::Plugin(ByPlugin {
                        plugin: fragment.plugin.to_string(),
                        inbox_folders: Folders::inbox(),
                        kept_folders: Vec::new(),
                    }),
                });
                Roster::new(next.accounts.clone())
                    .map_err(|refused| Refused::Roster(refused.to_string()))?;
            }
            (Table::Account(kind), params) => {
                next.accounts.push(kind.account(params)?);
                Roster::new(next.accounts.clone())
                    .map_err(|refused| Refused::Roster(refused.to_string()))?;
            }
            (Table::Folder, Params::Folder(folder)) => next.drive.push(folder.clone()),
            (Table::Channel(channel), _) => next.channels.push(*channel),
            (table, _) => return Err(unwritten(connection, table)),
        }
        Ok(next)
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
            Table::Account(_) => next
                .accounts
                .retain(|account| account.email.as_str() != key.name),
            Table::Plugin(fragment, _) => {
                next.accounts
                    .retain(|account| account.email.as_str() != key.name);
                next.plugins.retain(|held| *held.name() != fragment.plugin);
            }
            Table::Folder => next.drive.retain(|folder| folder.to_string() != key.name),
            Table::Channel(channel) => next.channels.retain(|held| held != channel),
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
            Table::Link(_)
            | Table::Account(_)
            | Table::Plugin(..)
            | Table::Folder
            | Table::Channel(_) => "its parameters are not of the shape its table reads",
        },
    }
}
