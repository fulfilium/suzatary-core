//! A template: how one kind of connection is made, as data.

use std::borrow::Cow;

use super::{Check, Group, Params, SecretName, Shape, StepShape};
use crate::settings::{Page, Words};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_health::health::Refused;
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Proton, Sync, slug_of};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::folders::Folders;
use suzatary_mail::mail::kept::Kept;
use suzatary_services::plugin::{Account, Entry, How, Manifest, Reaches, Release, Setup, Steps};

/// How one kind of connection is made; every value that grants access is here or parsed by its
/// constructor. The catalog's are constants, a bundle's are its setup's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub id: TemplateId,
    pub group: Group,
    pub title: Cow<'static, str>,
    pub table: Table,
    pub steps: Cow<'static, [StepShape]>,
    pub check: Check,
}

impl Template {
    /// The template the bundle `plugin` declares by `setup`: a link per label, asked for in its
    /// card's field, or a plugin account, whose steps are the sign-in to each grant.
    #[must_use]
    pub(crate) fn of_setup(plugin: &PluginName, setup: &Setup) -> Self {
        let fragment = Fragment {
            plugin: plugin.clone(),
            origins: setup.origins().to_vec(),
            reaches: setup.reaches(),
        };
        let (table, steps) = match setup.steps() {
            Steps::Link(asked) => (
                Table::Link(fragment),
                vec![StepShape::Secret {
                    name: SecretName::Link,
                    help: Words {
                        label: Cow::Owned(asked.label().to_owned()),
                        text: Cow::Owned(asked.text().to_owned()),
                        page: Page::Unknown,
                    },
                }],
            ),
            Steps::Account(account) => (
                Table::Plugin(fragment, account.clone()),
                account
                    .consents
                    .iter()
                    .flat_map(|consent| match &consent.how {
                        How::DeviceCode(slot) => vec![StepShape::Consent(*slot)],
                        How::AuthCode { client, names } => vec![
                            StepShape::Client {
                                help: Words {
                                    label: Cow::Owned(client.label().to_owned()),
                                    text: Cow::Owned(client.text().to_owned()),
                                    page: Page::Unknown,
                                },
                                names: names.clone(),
                            },
                            StepShape::Grant,
                        ],
                    })
                    .collect(),
            ),
        };
        let check = match &table {
            Table::Plugin(_, account) => match account.entry {
                Entry::Mail { .. } => Check::MailSynced,
                Entry::Alone => Check::Synced,
            },
            Table::Always
            | Table::Model
            | Table::Link(_)
            | Table::Proton
            | Table::Folder
            | Table::Sender => Check::Synced,
        };
        Self {
            id: TemplateId::Bundle(plugin.clone()),
            group: setup.group(),
            title: Cow::Owned(setup.title().to_owned()),
            table,
            steps: Cow::Owned(steps),
            check,
        }
    }

    /// The template of the bundle `plugin` where its setup is not in hand, as in the browser:
    /// the same link, in the plugins' group and named by the plugin's name.
    #[must_use]
    pub(crate) fn unshipped(plugin: &PluginName) -> Self {
        Self {
            id: TemplateId::Bundle(plugin.clone()),
            group: Group::Plugins,
            title: Cow::Owned(format!("a link of “{plugin}”")),
            table: Table::Link(Fragment {
                plugin: plugin.clone(),
                origins: Vec::new(),
                reaches: Reaches::Owner,
            }),
            steps: Cow::Owned(vec![StepShape::Secret {
                name: SecretName::Link,
                help: Words {
                    label: Cow::Owned(crate::settings::key_of(plugin.as_str())),
                    text: Cow::Borrowed(""),
                    page: Page::Unknown,
                },
            }]),
            check: Check::Synced,
        }
    }

    #[must_use]
    pub const fn shape(&self) -> Shape {
        self.table.shape()
    }

    /// The title of a conversation that connects it.
    #[must_use]
    pub fn called(&self) -> String {
        called(&self.title)
    }

    /// Whether the plugin this template sets up can send to people besides the owner.
    fn reaches_others(&self) -> bool {
        match &self.table {
            Table::Link(fragment) | Table::Plugin(fragment, _) => {
                fragment.reaches == Reaches::Others
            }
            Table::Always | Table::Model | Table::Proton | Table::Folder | Table::Sender => false,
        }
    }

    /// The setup conversation's first line.
    #[must_use]
    pub fn opening(&self) -> String {
        let steps = self.steps.iter().enumerate().map(|(at, step)| {
            let when = if at == 0 { "First," } else { "Then" };
            format!("{when} {}.", step.sentence())
        });
        std::iter::once(format!("Connect {}.", self.title))
            .chain(self.reaches_others().then(|| REACHES_OTHERS.to_owned()))
            .chain(steps)
            .chain([format!("To begin, {}.", self.shape().asked())])
            .chain((!self.steps.is_empty()).then(|| {
                "Each step after it stands on its line in Settings and in the Inbox.".to_owned()
            }))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// What the setup conversation says first about a plugin that reaches others.
const REACHES_OTHERS: &str =
    "It sends to people besides you, so what it sends leaves your control once it is sent.";

/// The title of a conversation that connects the template titled `title`.
#[must_use]
pub fn called(title: &str) -> String {
    let what = title.split(" (").next().unwrap_or(title);
    format!("Connect {what}")
}

/// The table of the instance file a template writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Table {
    /// None: every deployment has exactly one data repository.
    Always,
    /// None: every deployment runs its model.
    Model,
    /// A `url` credential its label names on the fragment's plugin.
    Link(Fragment),
    /// A Proton Mail `[[mail.accounts]]` entry, read by mbsync from the Bridge.
    Proton,
    /// A bundle's table with the grants its account setup declares, and what says whose sign-in
    /// it holds: a `[[mail.accounts]]` entry that names it, or its own `account`.
    Plugin(Fragment, Account),
    /// A folder in `[secretary] drive_allow`.
    Folder,
    /// `[notify] fcm_sender`, the Firebase project the Android portal registers with.
    Sender,
}

impl Table {
    #[must_use]
    pub const fn shape(&self) -> Shape {
        match self {
            Table::Always | Table::Model => Shape::Nothing,
            Table::Link(_) => Shape::Label,
            Table::Plugin(_, account) if account.choice.is_some() => Shape::Plugin,
            Table::Proton | Table::Plugin(..) => Shape::Address,
            Table::Folder => Shape::Folder,
            Table::Sender => Shape::Sender,
        }
    }
}

/// The roster entry of the Proton Mail account at the address `params` holds, with its defaults.
pub fn proton_account(params: &Params) -> Result<MailAccount, Refused> {
    let Params::Address(email) = params else {
        return Err(Refused::Params {
            template: "a mail account".to_owned(),
            wanted: Table::Proton.shape().wanted(),
        });
    };
    let email = AccountEmail::folded(email);
    Ok(MailAccount {
        subdir: slug_of(email.as_str()),
        sync: Sync::Proton(Proton {
            channel: "proton".to_owned(),
            smtp_user: email.as_str().to_owned(),
            send_addresses: vec![email.as_str().to_owned()],
            inbox_folders: Folders::inbox(),
        }),
        email,
    })
}

/// The parameters of the Proton connection `account` is, or `None` for an account a plugin reads,
/// whose connection is its plugin's table.
#[must_use]
pub(crate) fn proton_connection(account: &MailAccount) -> Option<Params> {
    match &account.sync {
        Sync::Proton(_) => Some(Params::Address(account.email.address().clone())),
        Sync::Plugin(_) => None,
    }
}

/// The manifest a bundle's template declares for its plugin, whose bundle the release ships
/// under the plugin's own name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The bundle, by the release's name for it: the name of its first table, and the namespace
    /// its setup spells its grants in.
    pub plugin: PluginName,
    /// The origins it may reach before any grant.
    pub origins: Vec<Origin>,
    /// Whom the plugin's requests can reach: a sink that says others sends to people besides the
    /// owner.
    pub reaches: Reaches,
}

impl Fragment {
    /// The `[[plugins]]` table named `table` that `account` declares for the option `choice` and
    /// the sign-in of `email`, pinned to the bundle `release` ships.
    ///
    /// # Errors
    /// [`Refused::Param`] for a text that is no option of the choice, and [`Refused::NoBundle`]
    /// when the release ships none.
    pub fn account_table(
        &self,
        release: &Release,
        account: &Account,
        (table, choice): (&PluginName, Option<&str>),
        email: &EmailAddress,
    ) -> Result<toml::Table, Refused> {
        let pin = release
            .pin(&self.plugin)
            .ok_or_else(|| Refused::NoBundle(self.plugin.to_string()))?;
        let mut written = account
            .table(table, (pin, &self.origins), choice)
            .ok_or_else(|| Refused::Param {
                param: "choice",
                said: account.choice.as_ref().map_or_else(
                    || "the bundle has no choice".to_owned(),
                    |held| format!("{choice:?} is none of {}", held.options.join(", ")),
                ),
            })?;
        if account.entry == Entry::Alone {
            let holder = AccountEmail::folded(email).to_string();
            written.insert("account".to_owned(), toml::Value::String(holder));
        }
        Ok(written)
    }

    /// [`Fragment::account_table`], read as the instance file reads a `[[plugins]]` table.
    ///
    /// # Errors
    /// The refusals of the table, and of the file's reading of it.
    pub(crate) fn account_manifest(
        &self,
        release: &Release,
        account: &Account,
        named: (&PluginName, Option<&str>),
        email: &EmailAddress,
    ) -> Result<Manifest, Refused> {
        Ok(Manifest::from_table(
            self.account_table(release, account, named, email)?,
        )?)
    }

    /// The roster entry of the account `email`, which the table `table` reads, keeping the
    /// `kept` folders.
    #[must_use]
    pub fn account_entry(table: &PluginName, email: &EmailAddress, kept: &[Kept]) -> MailAccount {
        let email = AccountEmail::folded(email);
        MailAccount {
            subdir: slug_of(email.as_str()),
            email,
            sync: Sync::Plugin(ByPlugin {
                plugin: table.to_string(),
                inbox_folders: Folders::inbox(),
                kept_folders: kept.to_vec(),
            }),
        }
    }

    /// The plugin's first table, pinned to the bundle `release` ships.
    ///
    /// # Errors
    /// [`Refused::NoBundle`] when the release ships none, and the refusal the file's table would
    /// get.
    pub fn manifest(&self, release: &Release) -> Result<Manifest, Refused> {
        let pin = release
            .pin(&self.plugin)
            .ok_or_else(|| Refused::NoBundle(self.plugin.to_string()))?;
        let origins: Vec<String> = self.origins.iter().map(ToString::to_string).collect();
        let origins: Vec<&str> = origins.iter().map(String::as_str).collect();
        Ok(Manifest::declare(
            self.plugin.as_str(),
            pin.clone(),
            &origins,
        )?)
    }
}

/// A template's name, as a stored act or line spells it: a catalog template's, or the name of the
/// bundle whose setup it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TemplateId {
    GitRemote,
    DriveCli,
    Proton,
    Model,
    FcmSender,
    Bundle(PluginName),
}

impl TemplateId {
    /// Every catalog template, in [`super::CATALOG`]'s order.
    pub const CATALOG: [TemplateId; 5] = [
        TemplateId::GitRemote,
        TemplateId::DriveCli,
        TemplateId::Proton,
        TemplateId::Model,
        TemplateId::FcmSender,
    ];

    /// The name a stored act spells.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            TemplateId::GitRemote => "git-remote",
            TemplateId::DriveCli => "drive-cli",
            TemplateId::Proton => "bridge",
            TemplateId::Model => "model",
            TemplateId::FcmSender => "fcm-sender",
            TemplateId::Bundle(name) => name.as_str(),
        }
    }

    /// A catalog template's name, else a bundle's by the plugin it names; whether the release
    /// ships that bundle is [`super::template`]'s question.
    pub fn parse(text: &str) -> Result<Self, Refused> {
        Self::CATALOG
            .into_iter()
            .find(|id| id.as_str() == text)
            .map_or_else(
                || {
                    PluginName::parse(text)
                        .map(TemplateId::Bundle)
                        .map_err(|_| Refused::Template(text.to_owned()))
                },
                Ok,
            )
    }

    /// The template where no release is in hand: the catalog's, or a bundle's
    /// unshipped.
    #[must_use]
    pub fn template(&self) -> Template {
        super::catalog::of(self)
    }
}

impl Literal for TemplateId {
    fn to_value(&self) -> Value {
        Value::str(self.as_str())
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        Self::parse(&String::from_value(value)?)
            .map_err(|refused| ProdromeError::invalid(refused.to_string()))
    }
}
